// Implementation body for `client_real` (included).

// SPDX-License-Identifier: MIT OR Apache-2.0
// G-ERR-12: real russh client implementation (split from monolith client.rs).
    use super::{
        take_utf8_capped, TunnelChannel, SshClientTrait, ConnectionConfig, ExecutionOutput,
        TransferResult,
    };
    use crate::errors::{SshCliError, SshCliResult};
    use crate::ssh::packing::{Elevation, PackedCommand};
    use crate::ssh::password_gate::PasswordGate;
    use crate::ssh::remote_abort::{abort_command, AbortOutcome, ExecChannel};
    use crate::ssh::remote_platform::ServerKind;
    use async_trait::async_trait;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, OnceLock};
    use std::time::{Duration, Instant};

    // Handler lives in `client_handler` (G-SSH-01/06/09/14).
    pub use crate::ssh::client_handler::ClientHandler;

    /// Active SSH client with an authenticated session.
    pub struct SshClient {
        /// Authenticated SSH session for low-level operations.
        pub session: russh::client::Handle<ClientHandler>,
        cfg: ConnectionConfig,
        /// Inbound `forwarded-tcpip` channels (G-TUN-R01).
        ///
        /// `tokio::sync::Mutex` rather than `std::sync::Mutex`: the guard is held
        /// across an `await` in `accept_forwarded_channel`, which the std guard
        /// cannot be (it is not `Send`). Contention is nil — a reverse forward has
        /// exactly one consumer.
        forwarded: tokio::sync::Mutex<crate::ssh::client_handler::ForwardedSource>,
        /// Address of the reverse tunnel, shared with the handler, which refuses every
        /// inbound channel while it is empty.
        reverse_bind: Arc<OnceLock<String>>,
        /// Whether the server ever gave this connection a session channel.
        had_channel: AtomicBool,
        /// Server family announced during the handshake.
        server_kind: ServerKind,
        /// Whether the last command failed without proof that it ended.
        remote_may_still_run: bool,
        /// Whether the last command had been sent, and not refused, when the call failed.
        command_started: bool,
        /// Privileges of the commands of this session, needed to end them.
        elevation: Elevation,
        /// What the last command printed before it failed.
        partial: Option<ExecutionOutput>,
    }

    impl std::fmt::Debug for SshClient {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("SshClient")
                .field("host", &self.cfg.host)
                .field("port", &self.cfg.port)
                .field("user", &self.cfg.username)
                .field("timeout_ms", &self.cfg.timeout_ms)
                .finish()
        }
    }

    impl SshClient {
        /// Wall-clock timeout (ms) from connection config (CLI/XDG) — G-SFTP-R05.
        #[must_use]
        pub fn timeout_ms(&self) -> u64 {
            self.cfg.timeout_ms.get()
        }

        /// Whether the server identified itself as OpenSSH for Windows.
        #[must_use]
        pub fn is_windows_server(&self) -> bool {
            self.server_kind == ServerKind::WindowsOpenSsh
        }

        /// Whether the last command failed without proof that it ended on the server.
        ///
        /// Reset at the start of every [`Self::run_command`].
        #[must_use]
        pub fn remote_may_still_run(&self) -> bool {
            self.remote_may_still_run
        }

        /// Whether the last command failed after the server got it and did not refuse it,
        /// so that repeating it may run it twice.
        ///
        /// Reset at the start of every [`Self::run_command`].
        #[must_use]
        pub fn command_started(&self) -> bool {
            self.command_started
        }

        /// Sets the privileges used to end a command that does not finish.
        ///
        /// Any password in it goes only to the standard input of a remote channel.
        pub fn set_abort_elevation(&mut self, elevation: Elevation) {
            self.elevation = elevation;
        }

        /// Takes what the last command printed before it failed.
        ///
        /// Reset at the start of every [`Self::run_command`]; `None` when that
        /// command succeeded or printed nothing.
        pub fn take_partial_output(&mut self) -> Option<ExecutionOutput> {
            self.partial.take()
        }
    }

    /// Same 32 bits, read as signed. Windows failure codes such as `0xC0000005`
    /// use the top bit, and Windows tools show them as negative numbers too.
    fn map_exit_status(exit_status: u32) -> i32 {
        exit_status.cast_signed()
    }

    /// Exit code for a command that a signal ended, as shells report it: 128 plus
    /// the signal number. Without it, a command killed for lack of memory would
    /// look like a success. A signal with no portable number gives 255, like `ssh`.
    fn map_exit_signal(signal: &russh::Sig) -> i32 {
        use russh::Sig;

        match signal {
            Sig::HUP => 129,
            Sig::INT => 130,
            Sig::QUIT => 131,
            Sig::ILL => 132,
            Sig::ABRT => 134,
            Sig::FPE => 136,
            Sig::KILL => 137,
            Sig::SEGV => 139,
            Sig::PIPE => 141,
            Sig::ALRM => 142,
            Sig::TERM => 143,
            Sig::USR1 | Sig::Custom(_) => 255,
        }
    }

    fn process_exec_message(
        msg: russh::ChannelMsg,
        stdout_bytes: &mut Vec<u8>,
        stderr_bytes: &mut Vec<u8>,
        exit_code: &mut Option<i32>,
        byte_cap: usize,
        truncated_stdout: &mut bool,
        truncated_stderr: &mut bool,
    ) -> bool {
        use russh::ChannelMsg;

        match msg {
            ChannelMsg::Data { data } => {
                // Resource: bound RAM to byte_cap (max_chars×4, hard 16 MiB) before UTF-8 truncate.
                super::append_capped(stdout_bytes, data.as_ref(), byte_cap, truncated_stdout);
            }
            ChannelMsg::ExtendedData { data, ext } => {
                // ext == 1 → SSH_EXTENDED_DATA_STDERR (RFC 4254 §5.2).
                if ext == 1 {
                    super::append_capped(stderr_bytes, data.as_ref(), byte_cap, truncated_stderr);
                } else {
                    tracing::debug!(ext, "extended data ignored");
                }
            }
            ChannelMsg::ExitStatus { exit_status } => {
                // Unix servers send 0..=255; Windows servers use all 32 bits.
                *exit_code = Some(map_exit_status(exit_status));
                // Do NOT return true: wait for Eof/Close after ExitStatus.
            }
            ChannelMsg::ExitSignal {
                signal_name,
                core_dumped,
                error_message,
                ..
            } => {
                tracing::warn!(
                    ?signal_name,
                    core_dumped,
                    %error_message,
                    "remote process terminated by signal"
                );
                // Servers send either a status or a signal; a status already seen stays.
                exit_code.get_or_insert(map_exit_signal(&signal_name));
            }
            ChannelMsg::Eof => {
                tracing::debug!("EOF on SSH channel");
            }
            ChannelMsg::Close => {
                tracing::debug!("SSH channel closed by server");
                return true;
            }
            _ => {}
        }

        false
    }

    /// Output of one remote command while it is being read.
    struct ExecCapture {
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        exit_code: Option<i32>,
        byte_cap: usize,
        truncated_stdout: bool,
        truncated_stderr: bool,
        /// The server said that no more output will come (end of file or close).
        output_ended: bool,
        /// The server refused to run the command, so there is nothing to wait for.
        refused: bool,
        /// The sudo/su password goes on the channel stdin, never on the remote command
        /// line (SEC-001), and only after a sign of the server.
        gate: PasswordGate,
    }

    impl ExecCapture {
        fn new(max_chars: usize, gate: PasswordGate) -> Self {
            // Resource: pre-size for typical capture; hard-capped by max_chars×4 / 16 MiB.
            let byte_cap = super::exec_capture_byte_cap(max_chars);
            let initial = byte_cap.min(8 * 1024);
            Self {
                stdout: Vec::with_capacity(initial),
                stderr: Vec::with_capacity(initial),
                exit_code: None,
                byte_cap,
                truncated_stdout: false,
                truncated_stderr: false,
                output_ended: false,
                refused: false,
                gate,
            }
        }

        /// Stores one channel message; `true` when nothing more is to come.
        fn absorb(&mut self, msg: russh::ChannelMsg) -> bool {
            // `exec` is the only request on this channel that asks for an answer.
            if matches!(msg, russh::ChannelMsg::Failure) {
                self.refused = true;
                return true;
            }
            self.output_ended |=
                matches!(msg, russh::ChannelMsg::Eof | russh::ChannelMsg::Close);
            let msg = self.gate.clean(msg);
            self.store(msg)
        }

        /// Files one message under its stream; `true` when the channel closed.
        fn store(&mut self, msg: russh::ChannelMsg) -> bool {
            process_exec_message(
                msg,
                &mut self.stdout,
                &mut self.stderr,
                &mut self.exit_code,
                self.byte_cap,
                &mut self.truncated_stdout,
                &mut self.truncated_stderr,
            )
        }

        fn into_output(mut self, max_chars: usize, elapsed: Duration) -> ExecutionOutput {
            // The exit status can arrive before the last output does. When the deadline
            // or a lost session cuts the wait there, the text must not pass as whole.
            self.truncated_stdout |= !self.output_ended;
            self.truncated_stderr |= !self.output_ended;
            // Latency: reuse capture Vec as String on valid UTF-8 (no double-copy).
            let (stdout, cut_stdout, stdout_raw) =
                take_utf8_capped(self.stdout, max_chars, self.truncated_stdout);
            let (stderr, cut_stderr, stderr_raw) =
                take_utf8_capped(self.stderr, max_chars, self.truncated_stderr);
            ExecutionOutput {
                stdout,
                stderr,
                exit_code: self.exit_code,
                truncated_stdout: cut_stdout || self.truncated_stdout,
                truncated_stderr: cut_stderr || self.truncated_stderr,
                duration_ms: u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
                stdout_raw,
                stderr_raw,
            }
        }

        /// Output of a command that did not finish; `None` when it printed nothing.
        fn into_partial(self, max_chars: usize, elapsed: Duration) -> Option<ExecutionOutput> {
            if self.stdout.is_empty() && self.stderr.is_empty() {
                return None;
            }
            Some(ExecutionOutput {
                exit_code: None,
                ..self.into_output(max_chars, elapsed)
            })
        }
    }

    /// One remote command. Lives outside the deadline, so that whatever arrived
    /// and the channel itself are still there after the deadline expires.
    struct ExecRun {
        /// Set once the command was sent; `None` means there is nothing to abort.
        channel: Option<ExecChannel>,
        capture: ExecCapture,
    }

    /// Why the capture loop stopped.
    enum ExecEnd {
        Completed,
        Cancelled,
        SessionLost,
    }

    impl ExecRun {
        /// Sends the command as given and reads its output until it ends.
        async fn drive(
            &mut self,
            client: &SshClient,
            command: &str,
        ) -> SshCliResult<ExecEnd> {
            // Nothing else listens to the stop signal before the command is sent.
            let opened =
                crate::net::under_timeout(client.timeout_ms(), client.open_session()).await?;
            opened
                .exec(true, command)
                .await
                .map_err(|e| SshCliError::channel_msg(format!("exec: {e}")))?;
            let channel = self.channel.insert(opened);
            capture_until_end(channel, &mut self.capture).await
        }

        /// Takes in the messages that already arrived, without waiting for more.
        ///
        /// Returns `true` when they show that the command had already ended, or that
        /// it never ran.
        async fn drain_arrived(&mut self) -> bool {
            let Some(channel) = self.channel.as_mut() else {
                return false;
            };
            // Start from a fresh poll: Tokio makes ready receivers look empty once
            // a task has read too much without yielding.
            tokio::task::yield_now().await;
            // Bounded, because a command that floods its output never runs dry.
            for _ in 0..crate::constants::SSH_CHANNEL_BUFFER_SIZE {
                let arrived = tokio::select! {
                    biased;
                    msg = channel.wait() => msg,
                    () = std::future::ready(()) => None,
                };
                let Some(msg) = arrived else { break };
                if self.capture.absorb(msg) {
                    return true;
                }
            }
            self.capture.exit_code.is_some()
        }
    }

    /// Reads the channel until the command ends, checking for a stop signal on a
    /// timer so that a silent command does not hide it (G-OS-03 / G-SHUT). Sends the
    /// input of the command as soon as it may go.
    async fn capture_until_end(
        channel: &mut ExecChannel,
        capture: &mut ExecCapture,
    ) -> SshCliResult<ExecEnd> {
        let mut signal_poll = tokio::time::interval(Duration::from_millis(
            crate::constants::FAN_OUT_SIGNAL_POLL_INTERVAL_MS,
        ));
        loop {
            capture
                .gate
                .send_when_open(channel)
                .await
                .map_err(|e| SshCliError::channel_msg(format!("stdin channel: {e}")))?;
            // `Channel::wait` is cancel safe: no message is lost when the timer wins.
            tokio::select! {
                msg = channel.wait() => match msg {
                    Some(msg) => {
                        if capture.absorb(msg) {
                            return Ok(ExecEnd::Completed);
                        }
                    }
                    None if capture.exit_code.is_some() => return Ok(ExecEnd::Completed),
                    None => return Ok(ExecEnd::SessionLost),
                },
                _ = signal_poll.tick() => {
                    if crate::signals::should_stop() {
                        return Ok(ExecEnd::Cancelled);
                    }
                }
            }
        }
    }

    // SCP helpers of the fragment `client_real_scp.rs` (G-COMP-06a).
    use crate::ssh::scp_channel::{
        scp_end_finished, scp_end_unfinished, scp_read_data, scp_read_until_newline,
        scp_wait_status, ScpChannel, SCP_END_GRACE,
    };
    use crate::ssh::scp_wire::{
        apply_local_mode, apply_local_times, format_scp_t_line,
        format_scp_upload_header_with_mode, interpret_scp_status, local_permissions,
        parse_scp_header, parse_scp_t_line, remote_scp_command, scp_file_name,
        scp_mode_from_metadata, system_time_secs, SCP_OK,
    };
    use crate::ssh::sftp_session::elapsed_ms;

    impl SshClient {
        /// Opens a channel for a command or a transfer.
        ///
        /// OpenSSH frees the slot of a finished session a moment after its close, and refuses
        /// a new one until then. Nothing ran for a refused channel, so asking again is safe.
        /// The caller bounds the wait and listens to the stop signal.
        ///
        /// # Errors
        /// [`SshCliError::RemoteRefused`] when the server gives this connection no session at
        /// all, and [`SshCliError::ChannelFailed`] when the slot stays busy or the connection
        /// is lost.
        async fn open_session(&self) -> SshCliResult<russh::Channel<russh::client::Msg>> {
            use russh::{ChannelOpenFailure as Refusal, Error};

            let give_up = Instant::now() + SCP_END_GRACE;
            let mut pause =
                Duration::from_millis(crate::constants::FAN_OUT_SIGNAL_POLL_INTERVAL_MS);
            loop {
                let refusal = match self.session.channel_open_session().await {
                    Ok(channel) => {
                        self.had_channel.store(true, Ordering::Relaxed);
                        return Ok(channel);
                    }
                    Err(Error::ChannelOpenFailure(refusal)) => refusal,
                    Err(e) => return Err(SshCliError::channel_msg(format!("open session: {e}"))),
                };
                let busy = refusal == Refusal::ConnectFailed;
                if busy && Instant::now() + pause < give_up {
                    tokio::time::sleep(pause).await;
                    pause *= 2;
                    continue;
                }
                let text = format!("open session: {}", Error::ChannelOpenFailure(refusal));
                // Without any channel before, no session of ours can be holding the slot.
                return Err(if self.had_channel.load(Ordering::Relaxed) {
                    SshCliError::channel_msg(text)
                } else {
                    SshCliError::RemoteRefused(format!(
                        "{text}; it may be MaxSessions on the server"
                    ))
                });
            }
        }

        /// Connects and authenticates. The full flow (TCP + handshake + auth) honors
        /// the configuration `timeout_ms`.
        ///
        /// # Errors
        /// - [`SshCliError::InvalidArgument`] if the configuration is invalid.
        /// - [`SshCliError::SshTimeout`] if the total timeout is exceeded.
        /// - [`SshCliError::ConnectionFailed`] on TCP/handshake failures.
        /// - [`SshCliError::HostKeyChanged`] when TOFU rejects a divergent host key.
        /// - [`SshCliError::AuthenticationFailed`] if the server rejects password/key/agent
        ///   (try `--key`, `--use-agent`, `--password-stdin`, or `--key-passphrase-stdin`).
        pub async fn connect(cfg: ConnectionConfig) -> SshCliResult<Self> {
            let auth = crate::ssh::client_connect::connect_authenticated(cfg).await?;
            Ok(Self {
                session: auth.session,
                cfg: auth.cfg,
                forwarded: tokio::sync::Mutex::new(auth.forwarded),
                reverse_bind: auth.reverse_bind,
                had_channel: AtomicBool::new(false),
                server_kind: auth.server_kind,
                remote_may_still_run: false,
                command_started: false,
                elevation: Elevation::None,
                partial: None,
            })
        }

        /// Runs a remote command, sent exactly as given, and captures stdout/stderr.
        ///
        /// A command that does not finish is aborted before the error returns, which
        /// adds at most three [`crate::constants::REMOTE_ABORT_GRACE_MS`] waits. See
        /// [`Self::remote_may_still_run`] for whether its end was confirmed,
        /// [`Self::command_started`] for whether repeating it may run it twice, and
        /// [`Self::take_partial_output`] for what it had already printed.
        ///
        /// # Errors
        /// Returns an error when the channel cannot be opened, the command cannot be sent, the
        /// connection is lost before the command ends, a stop signal arrives, or the configured
        /// timeout elapses. [`SshCliError::RemoteRefused`] means that the command never ran.
        pub async fn run_command(
            &mut self,
            command: &str,
            max_chars: usize,
            stdin_data: Option<Vec<u8>>,
        ) -> SshCliResult<ExecutionOutput> {
            let gate = PasswordGate::new(stdin_data, None);
            self.run_with_gate(command, max_chars, gate).await
        }

        /// Like [`Self::run_command`], but the password waits for the mark in `packed`.
        ///
        /// # Errors
        /// Those of [`Self::run_command`], and [`SshCliError::RemoteRefused`] also when the
        /// server ended without showing the mark. Then the command may have run.
        pub async fn run_packed(
            &mut self,
            mut packed: PackedCommand,
            max_chars: usize,
        ) -> SshCliResult<ExecutionOutput> {
            let gate = PasswordGate::new(packed.take_stdin(), packed.take_mark());
            self.run_with_gate(&packed.command, max_chars, gate).await
        }

        async fn run_with_gate(
            &mut self,
            command: &str,
            max_chars: usize,
            gate: PasswordGate,
        ) -> SshCliResult<ExecutionOutput> {
            let start = Instant::now();
            let timeout_ms = self.cfg.timeout_ms.get();
            self.remote_may_still_run = false;
            self.command_started = false;
            self.partial = None;

            let mut run = ExecRun {
                channel: None,
                capture: ExecCapture::new(max_chars, gate),
            };
            let outcome =
                tokio::time::timeout(Duration::from_millis(timeout_ms), run.drive(self, command))
                    .await;

            let mut failure = match outcome {
                Ok(Ok(ExecEnd::Completed)) => None,
                Ok(Ok(ExecEnd::Cancelled)) => Some(SshCliError::Cancelled),
                Ok(Ok(ExecEnd::SessionLost)) => Some(SshCliError::channel_msg(
                    "session lost before the remote command reported its end",
                )),
                Ok(Err(err)) => Some(err),
                Err(_) => Some(SshCliError::SshTimeout(timeout_ms)),
            };
            // The end of the command may have arrived together with the failure.
            let ended = failure.is_some() && run.drain_arrived().await;
            let rest = run.capture.gate.rest();
            run.capture.store(rest);
            let opened = !run.capture.gate.is_shut();
            if run.capture.refused {
                failure = Some(SshCliError::RemoteRefused(
                    "the server did not accept the command request".into(),
                ));
            } else if ended && matches!(failure, Some(SshCliError::SshTimeout(_))) {
                failure = None;
            }
            let elapsed = start.elapsed();
            let Some(err) = failure else {
                if opened {
                    return Ok(run.capture.into_output(max_chars, elapsed));
                }
                self.command_started = true;
                self.partial = run.capture.into_partial(max_chars, elapsed);
                return Err(SshCliError::RemoteRefused(
                    "it did not confirm the start of the command, so the password was not sent; \
                     the command may still have run"
                        .into(),
                ));
            };

            if run.capture.refused {
                tracing::debug!("nothing to abort: the server did not run the command");
            } else if let Some(channel) = run.channel.as_mut() {
                // Even a confirmed end leaves behind what the command did before it.
                self.command_started = true;
                if !opened {
                    // An error, because a warning is hidden unless `-v` is given.
                    tracing::error!(
                        host = %self.cfg.host,
                        "no sign that the server started the command; the password was not sent"
                    );
                } else if run.capture.gate.has_input() {
                    // The mark came too late, and `sudo` or `su` would wait for a password
                    // that does not go any more. A stuck session must not hold this.
                    let limit =
                        Duration::from_millis(crate::constants::FAN_OUT_SIGNAL_POLL_INTERVAL_MS);
                    let _ = tokio::time::timeout(limit, channel.eof()).await;
                }
                if !ended {
                    let end = abort_command(
                        &self.session,
                        channel,
                        self.server_kind,
                        &self.elevation,
                        opened,
                    )
                    .await;
                    self.remote_may_still_run = end == AbortOutcome::Unconfirmed;
                    tracing::debug!(
                        confirmed = !self.remote_may_still_run,
                        "remote command aborted"
                    );
                }
            }
            self.partial = run.capture.into_partial(max_chars, elapsed);
            Err(err)
        }
    }
