// SPDX-License-Identifier: MIT OR Apache-2.0
//! Option and result types shared by every exec path (A7 split).
#![forbid(unsafe_code)]
#![allow(unused_imports)]
use super::*;

/// Common remote execution options.
///
/// G-SECDEV-02: password fields are [`SecretString`] so zeroize-on-drop applies
/// through multi-host clone/fan-out (secrecy 0.10 `SecretString: Clone`).
///
/// G-TYPE-18/19: `timeout` is [`crate::domain::TimeoutMs`]; `steps` are
/// [`crate::domain::RemoteCommand`].
#[derive(Debug, Default, Clone)]
pub struct ExecOptions {
    /// Override password.
    pub password: Option<SecretString>,
    /// Override sudo.
    pub sudo_password: Option<SecretString>,
    /// Override su.
    pub su_password: Option<SecretString>,
    /// Override timeout (refined at CLI boundary).
    pub timeout: Option<crate::domain::TimeoutMs>,
    /// Override key path.
    pub key: Option<String>,
    /// Override key passphrase.
    pub key_passphrase: Option<SecretString>,
    /// Use ssh-agent (G-SSH-04).
    pub use_agent: bool,
    /// Agent socket path (CLI/XDG).
    pub agent_socket: Option<String>,
    /// Optional shell description comment.
    pub description: Option<String>,
    /// replace host key.
    pub replace_host_key: bool,
    /// disable sudo global.
    pub disable_sudo: bool,
    /// Extra commands on the same SSH session after the primary (G-O3 / G-TYPE-19).
    pub steps: Vec<crate::domain::RemoteCommand>,
    /// How the target host was designated, echoed into the execution envelope.
    ///
    /// GAP-SSH-EXEC-ENVELOPE-002: the host is decided while parsing argv and the
    /// execution output only knows what happened, not where. Carrying the provenance
    /// alongside the credentials is what lets the single-host envelope name its own
    /// target without a second SSH round-trip.
    pub target_source: crate::json_wire::TargetSource,
}

impl ExecOptions {
    /// Moves the credential half of the options into an [`AuthOverrides`].
    ///
    /// B3: every exec entry point used to spell the same eight positional
    /// arguments into `apply_overrides`. Naming them once here removes four
    /// copies of that list and the transposition risk that came with it.
    pub(crate) fn take_auth_overrides(&mut self) -> crate::vps::AuthOverrides {
        crate::vps::AuthOverrides {
            password: self.password.take(),
            sudo_password: self.sudo_password.take(),
            su_password: self.su_password.take(),
            timeout: self.timeout,
            key_path: self.key.take(),
            key_passphrase: self.key_passphrase.take(),
            use_agent: self.use_agent,
            agent_socket: self.agent_socket.take(),
        }
    }
}

/// Kind of remote elevation for multi-host exec fan-out.
#[derive(Clone, Copy)]
pub(crate) enum ExecKind {
    Plain,
    Sudo,
    Su,
}

/// Per-host result for multi-host exec JSON/text.
#[derive(Debug, Clone)]
pub struct HostExecResult {
    /// VPS name.
    pub name: String,
    /// Whether the remote command succeeded (exit 0).
    pub ok: bool,
    /// Remote exit code when available.
    pub exit_code: Option<i32>,
    /// Captured stdout.
    pub stdout: String,
    /// Captured stderr or local error text.
    pub stderr: String,
    /// Wall duration in milliseconds.
    pub duration_ms: u64,
    /// Error summary when `ok` is false.
    pub error: Option<String>,
    /// Code and repeatability of the failure; `None` when `ok`.
    pub verdict: Option<crate::errors::HostVerdict>,
    /// Whether some stdout is missing: over `max_output_chars`, or cut by the deadline.
    pub truncated_stdout: bool,
    /// Whether some stderr is missing, under the same rule.
    pub truncated_stderr: bool,
    /// Exact stdout bytes, only when decoding them as UTF-8 lost information.
    pub stdout_raw: Option<Vec<u8>>,
    /// Exact stderr bytes, only when decoding them as UTF-8 lost information.
    pub stderr_raw: Option<Vec<u8>>,
    /// The abort was not confirmed, so the remote process may still be alive.
    pub remote_process_may_be_running: bool,
}

impl HostExecResult {
    /// Result of a host that failed before producing any output.
    pub(crate) fn failed(name: String, err: &SshCliError) -> Self {
        let reason = crate::i18n::host_error_text(err);
        Self {
            name,
            ok: false,
            exit_code: None,
            stdout: String::new(),
            stderr: reason.clone(),
            duration_ms: 0,
            error: Some(reason),
            verdict: Some(HostVerdict::of(err)),
            truncated_stdout: false,
            truncated_stderr: false,
            stdout_raw: None,
            stderr_raw: None,
            remote_process_may_be_running: false,
        }
    }

    /// Result of a host the fan-out never started.
    ///
    /// A signal outranks `--fail-fast`: whoever sent it does not want a repetition.
    pub(crate) fn not_attempted(name: String) -> Self {
        let (reason, verdict) = if crate::signals::should_stop() {
            (
                "not attempted (fan-out stopped before admission)",
                HostVerdict::CANCELLED,
            )
        } else {
            (
                "not attempted (fail-fast stopped admission)",
                HostVerdict::NOT_ATTEMPTED,
            )
        };
        let reason = crate::i18n::host_phrase(reason, crate::i18n::Message::HostNotAttempted);
        Self {
            stderr: reason.clone(),
            error: Some(reason),
            verdict: Some(verdict),
            ..Self::failed(name, &SshCliError::Cancelled)
        }
    }
}

/// Opens the session of one registered host.
pub(crate) async fn connect_vps(
    vps: &VpsRecord,
    config: &Path,
    replace_host_key: bool,
) -> SshCliResult<Box<dyn SshClientTrait>> {
    let cfg = build_connection_config(vps, Some(config), replace_host_key);
    let client: Box<dyn SshClientTrait> = <SshClient as SshClientTrait>::connect(cfg).await?;
    Ok(client)
}

/// Exit 127 on step zero means the remaining steps must not run.
///
/// Scoped to index zero on purpose: it is the fingerprint of a host name promoted
/// to a command, so nothing proves the session is aimed where the caller believes.
/// A later 127 is an ordinary missing binary and does not stop the batch.
pub(crate) fn is_step_zero_not_found(index: usize, exit_code: Option<i32>) -> bool {
    index == 0 && exit_code == Some(127)
}

/// Refuses `sudo-exec` and `su-exec` when the server is OpenSSH for Windows.
///
/// Call it after connecting and before any command, so the elevation password
/// never leaves this machine. The caller disconnects.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when the server is Windows.
pub(crate) fn refuse_elevation_on_windows(client: &dyn SshClientTrait) -> SshCliResult<()> {
    if client.is_windows_server() {
        return Err(SshCliError::InvalidArgument(
            "sudo-exec and su-exec are not available on a Windows server; \
             use `exec` with an administrator account instead"
                .into(),
        ));
    }
    Ok(())
}

pub(crate) fn cancelled_err() -> anyhow::Error {
    SshCliError::Cancelled.into()
}

pub(crate) fn expect_single(selection: HostSelection) -> Result<String> {
    match selection {
        HostSelection::Single(name) => Ok(name.into_inner()),
        _ => Err(SshCliError::InvalidArgument(
            "internal: expected single-host selection for non-batch exec".into(),
        )
        .into()),
    }
}
