// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe` permitted (crate root allows only OS FFI / test env).
#![forbid(unsafe_code)]
//! Real SSH client over `russh`.
//!
//! One-shot connection: TCP + handshake + auth (password and/or key) + exec with
//! timeout and output truncation. The command text reaches the server exactly as
//! given. A timeout or a stop signal aborts it over the same connection, and the
//! client reports when the server did not confirm that it ended.
//! Host keys: TOFU in the XDG `known_hosts` (see [`super::known_hosts`]).
//!
//! # Workload classification (resource economy)
//!
//! - **Class:** I/O-bound (SSH/TCP + disk SCP). Not CPU-bound.
//! - **Runtime:** Tokio multi-thread (see `main.rs`) for russh crypto/IO + tunnel
//!   accept fan-out — not a substitute for CPU parallelism.
//! - **No Rayon / no process pool:** one-shot single session; coordination cost
//!   exceeds any local CPU fan-out on the agent path.
//! - **Capture RAM:** stdout/stderr bounded by `max_chars×4` bytes (UTF-8 worst
//!   case) and hard-capped at `EXEC_CAPTURE_HARD_MAX_BYTES` per stream.
//! - **SCP:** stream in 32 KiB chunks to/from disk (no full-file heap load);
//!   disk I/O uses `tokio::fs` so the async worker is not blocked on syscalls.
//! - **Latency:** RTT-bound; decode path reuses the capture `Vec` via
//!   `take_utf8_capped` when remote bytes are valid UTF-8.

use crate::errors::SshCliError;
use tokio::io::{AsyncRead, AsyncWrite};

use super::packing::{Elevation, PackedCommand};

// G-COMP-R: ConnectionConfig lives in `connection` (SRP).
pub use super::connection::ConnectionConfig;

/// Output of a remote SSH command execution.
#[derive(Debug, Clone)]
pub struct ExecutionOutput {
    /// Captured stdout, truncated to `max_chars` codepoints when longer.
    pub stdout: String,
    /// Captured stderr, truncated to `max_chars` codepoints when longer.
    pub stderr: String,
    /// Remote exit code; 128 plus the signal number when a signal ended the command.
    /// `None` when the server closed the channel without reporting either, and in
    /// the partial output of a command that did not finish.
    pub exit_code: Option<i32>,
    /// `true` when `stdout` was truncated.
    pub truncated_stdout: bool,
    /// `true` when `stderr` was truncated.
    pub truncated_stderr: bool,
    /// Total execution duration in milliseconds.
    pub duration_ms: u64,
    /// Exact bytes behind `stdout`, present only when some of them were not
    /// valid UTF-8 and the text therefore lost information.
    pub stdout_raw: Option<Vec<u8>>,
    /// Exact bytes behind `stderr`, under the same rule as `stdout_raw`.
    pub stderr_raw: Option<Vec<u8>>,
}

/// Result of an SCP file transfer operation.
#[derive(Debug, Clone)]
pub struct TransferResult {
    /// Number of bytes transferred.
    pub bytes_transferred: u64,
    /// Total duration in milliseconds.
    pub duration_ms: u64,
    /// Whether the remote modification time was applied to the local file.
    ///
    /// G-SCP-R01: the product documented mtime preservation as a *guarantee* while the
    /// implementation discarded the failure at two nesting levels. Destination
    /// filesystems that cannot represent the operation — FAT32, exFAT, some bind
    /// mounts, WSL interop paths — silently produced a file with the wrong timestamp,
    /// and a build pipeline deciding whether to recompile by mtime comparison took the
    /// wrong branch with the symptom appearing far from the cause. Reporting the
    /// outcome resolves the contradiction without failing transfers that are otherwise
    /// complete and correct.
    ///
    /// Always `true` for uploads and whenever the remote sent no timestamps: there was
    /// nothing to preserve, so nothing was lost.
    pub mtime_preserved: bool,
    /// Whether the parent directory was successfully fsynced after the atomic rename.
    ///
    /// G-SCP-R02: the rename is atomic, but until the *directory* entry is flushed a
    /// crash can leave the file missing even though the CLI already reported exit 0.
    /// The fsync was best-effort by design and invisible by accident; an agent had no
    /// way to know whether the success it received was durable.
    pub durable: bool,
    /// Entries of a recursive copy that were left out: links, FIFOs and devices.
    ///
    /// Always 0 for a single file.
    pub skipped: u64,
}

impl Default for TransferResult {
    /// Defaults describe "nothing was attempted, so nothing failed".
    ///
    /// The booleans default to `true` because every non-SCP-download path either has
    /// no local file to stamp or no rename to flush. Defaulting them to `false` would
    /// have reported spurious durability loss on uploads.
    fn default() -> Self {
        Self {
            bytes_transferred: 0,
            duration_ms: 0,
            mtime_preserved: true,
            durable: true,
            skipped: 0,
        }
    }
}

/// Hard upper bound (bytes) retained **per stream** while capturing remote exec output.
///
/// Resource rule: even with `max_chars` unlimited (`usize::MAX`), never grow
/// unbounded from remote flood. Post-decode codepoint truncation still applies.
pub(crate) const EXEC_CAPTURE_HARD_MAX_BYTES: usize = 16 * 1024 * 1024;

/// Bytes retained per stream while capturing remote output.
///
/// Uses UTF-8 worst-case 4 bytes/codepoint (+4 slack for a trailing incomplete
/// sequence), then clamps to `EXEC_CAPTURE_HARD_MAX_BYTES`.
#[must_use]
pub(crate) fn exec_capture_byte_cap(max_chars: usize) -> usize {
    if max_chars == 0 {
        return 0;
    }
    max_chars
        .saturating_mul(4)
        .saturating_add(4)
        .min(EXEC_CAPTURE_HARD_MAX_BYTES)
}

/// Appends `data` into `buf` without exceeding `cap`; sets `truncated` if any byte is dropped.
pub(crate) fn append_capped(buf: &mut Vec<u8>, data: &[u8], cap: usize, truncated: &mut bool) {
    if data.is_empty() {
        return;
    }
    if cap == 0 || buf.len() >= cap {
        *truncated = true;
        return;
    }
    let room = cap - buf.len();
    if data.len() <= room {
        buf.extend_from_slice(data);
    } else {
        buf.extend_from_slice(&data[..room]);
        *truncated = true;
    }
}

// G-TYPE-14: UTF-8 truncation lives in `session_io` (re-exported for callers).
pub(crate) use super::session_io::take_utf8_capped;
pub use super::session_io::truncate_utf8;

// =========================================================================
// SshClientTrait enables real or mock SSH clients in tests.
// =========================================================================

use async_trait::async_trait;
use std::path::Path;

/// Bidirectional stream used for SSH tunnel (direct-tcpip).
pub trait TunnelChannel: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T> TunnelChannel for T where T: AsyncRead + AsyncWrite + Unpin + Send {}

/// SSH client trait allowing a real (russh) or mock implementation for tests.
///
/// Abstracts SSH connection operations so unit tests can run without a real network.
// `async_trait` expands each method into a `fn` returning a pinned boxed
// `Future` and marks it `#[must_use]`; clippy 1.99 reads that expansion as a
// doubled attribute on a type that is already `must_use`. The attribute is not
// ours to remove — it lives in the macro — so the lint is silenced at the trait.
#[allow(clippy::double_must_use)]
#[async_trait]
pub trait SshClientTrait: Send + Sync + 'static {
    /// Connects to an SSH server and authenticates with the provided credentials.
    async fn connect(cfg: ConnectionConfig) -> Result<Box<Self>, SshCliError>
    where
        Self: Sized;

    /// Runs a remote command, sent exactly as given, and returns the captured output.
    ///
    /// `stdin_data`, if present, is written to the channel after `exec` and before the
    /// read loop (GAP-SSH-SEC-001: sudo/su password stays off the remote argv).
    async fn run_command(
        &mut self,
        cmd: &str,
        max_chars: usize,
        stdin_data: Option<Vec<u8>>,
    ) -> Result<ExecutionOutput, SshCliError>;

    /// Runs a packed command, whose password waits for its mark.
    ///
    /// Defaulted for mock and stub clients, which have no server that could print it.
    async fn run_packed(
        &mut self,
        mut packed: PackedCommand,
        max_chars: usize,
    ) -> Result<ExecutionOutput, SshCliError> {
        let stdin = packed.take_stdin();
        self.run_command(&packed.command, max_chars, stdin).await
    }

    /// Uploads a local file to the remote server via SCP.
    async fn upload(&self, local: &Path, remote: &Path) -> Result<TransferResult, SshCliError>;

    /// Uploads a local file via SCP into a remote folder, under its own name.
    ///
    /// Defaulted for mock and stub clients, which have no server that could tell a folder
    /// from a file.
    async fn upload_into(
        &self,
        local: &Path,
        remote_dir: &Path,
    ) -> Result<TransferResult, SshCliError> {
        self.upload(local, remote_dir).await
    }

    /// Downloads a remote file to the local filesystem via SCP.
    async fn download(&self, remote: &Path, local: &Path) -> Result<TransferResult, SshCliError>;

    /// Opens a `direct-tcpip` channel for tunnel forwarding.
    async fn open_tunnel_channel(
        &self,
        remote_host: &str,
        remote_port: u16,
        origin_addr: &str,
        origin_port: u16,
    ) -> Result<Box<dyn TunnelChannel>, SshCliError>;

    /// Opens a `direct-streamlocal@openssh.com` channel to a remote Unix socket.
    ///
    /// Defaulted to "unsupported" rather than made mandatory: mock and stub clients
    /// genuinely cannot forward a Unix socket, and forcing every one of them to
    /// hand-write the same refusal only adds places for the refusal to drift.
    ///
    /// # Errors
    /// [`SshCliError::ChannelFailed`] — always, for clients without streamlocal.
    async fn open_streamlocal_channel(
        &self,
        _socket_path: &str,
    ) -> Result<Box<dyn TunnelChannel>, SshCliError> {
        Err(SshCliError::channel_msg(
            "streamlocal forwarding is not available on this client",
        ))
    }

    /// Requests a server-side listener, returning the port the server bound.
    ///
    /// # Errors
    /// [`SshCliError::ChannelFailed`] — always, for clients without reverse forwarding.
    async fn request_remote_forward(&self, _address: &str, _port: u16) -> Result<u16, SshCliError> {
        Err(SshCliError::channel_msg(
            "reverse forwarding is not available on this client",
        ))
    }

    /// Cancels a server-side listener previously requested.
    ///
    /// # Errors
    /// [`SshCliError::ChannelFailed`] — always, for clients without reverse forwarding.
    async fn cancel_remote_forward(&self, _address: &str, _port: u16) -> Result<(), SshCliError> {
        Err(SshCliError::channel_msg(
            "reverse forwarding is not available on this client",
        ))
    }

    /// Waits for the next channel opened by the server on an active reverse forward.
    ///
    /// `None` means no further channels can arrive, which ends the accept loop.
    async fn accept_forwarded_channel(&self) -> Option<Box<dyn TunnelChannel>> {
        None
    }

    /// Whether the server identified itself as OpenSSH for Windows.
    fn is_windows_server(&self) -> bool {
        false
    }

    /// Whether the last command failed without proof that it ended on the server.
    fn remote_may_still_run(&self) -> bool {
        false
    }

    /// Whether the last command failed after the server got it and did not refuse it.
    ///
    /// Its effects may be in place, so the caller must not offer to repeat it.
    fn command_started(&self) -> bool {
        false
    }

    /// Whether the connection to the server is gone.
    fn is_closed(&self) -> bool {
        false
    }

    /// Tells the client how the next commands get their privileges, so that it can
    /// end them with the same ones. Call it before the first command.
    fn set_abort_elevation(&mut self, _elevation: Elevation) {}

    /// Takes what the last command printed before it failed.
    ///
    /// `None` when it succeeded, printed nothing, or was already asked for.
    fn take_partial_output(&mut self) -> Option<ExecutionOutput> {
        None
    }

    /// Cleanly closes the SSH connection.
    async fn disconnect(&self) -> Result<(), SshCliError>;
}

#[cfg(test)]
/// SSH client mocks used in unit tests.
pub mod mocks {
    use super::*;
    use mockall::mock;

    mock! {
        pub SshClient {}

    #[async_trait]
    impl crate::ssh::client::SshClientTrait for SshClient {
            async fn connect(cfg: ConnectionConfig) -> Result<Box<Self>, SshCliError>;
            async fn run_command(&mut self, cmd: &str, max_chars: usize, stdin_data: Option<Vec<u8>>) -> Result<ExecutionOutput, SshCliError>;
            async fn upload(&self, local: &Path, remote: &Path) -> Result<TransferResult, SshCliError>;
            async fn download(&self, remote: &Path, local: &Path) -> Result<TransferResult, SshCliError>;
            async fn open_tunnel_channel(
                &self,
                remote_host: &str,
                remote_port: u16,
                origin_addr: &str,
                origin_port: u16,
            ) -> Result<Box<dyn TunnelChannel>, SshCliError>;
            async fn disconnect(&self) -> Result<(), SshCliError>;
        }
    }
}

// =========================================================================
// REAL SSH implementation (`ssh-real` feature).
// =========================================================================

#[cfg(feature = "ssh-real")]
#[path = "client_real.rs"]
mod real;

/// Real SSH client backed by `russh` (default feature `ssh-real`).
#[cfg(feature = "ssh-real")]
#[cfg_attr(docsrs, doc(cfg(feature = "ssh-real")))]
pub use real::{ClientHandler, SshClient};

#[cfg(not(feature = "ssh-real"))]
#[path = "client_stub.rs"]
mod stub;

/// Stub client when `ssh-real` is disabled.
#[cfg(not(feature = "ssh-real"))]
#[cfg_attr(docsrs, doc(cfg(not(feature = "ssh-real"))))]
pub use stub::SshClient;

// =========================================================================
// Unit tests (no network, no feature gate).
// =========================================================================

#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;
