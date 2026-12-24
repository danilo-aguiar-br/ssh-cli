// SPDX-License-Identifier: MIT OR Apache-2.0
//! American English translation table.
//!
//! # Why this is a separate file (C3)
//!
//! The table is data, not logic: one exhaustive `match` arm per `Message`.
//! Keeping it beside the enum declaration and the resolution helpers pushed
//! `src/i18n.rs` past the component budget, and every new message grew the
//! same file three times over (variant, EN arm, pt-BR arm).
//!
//! The exhaustiveness guarantee is unchanged: this `match` still has to cover
//! every variant, so a new message cannot ship without an English rendering.

#![forbid(unsafe_code)]

use super::Message;

/// American English translations.
pub(super) fn en(msg: &Message) -> String {
    match msg {
        Message::VpsRegistryEmpty => "No VPS registered.".to_string(),
        Message::VpsAdded { name } => format!("VPS '{name}' added successfully."),
        Message::VpsAddedWithNewKey { name, key_file } => {
            format!("VPS '{name}' added successfully; primary-key auto-created at {key_file}")
        }
        Message::VpsRemoved { name } => format!("VPS '{name}' removed successfully."),
        Message::VpsDuplicate { name } => format!("VPS '{name}' is already registered."),
        Message::VpsNotFound { name } => format!("VPS '{name}' not found."),
        Message::VpsActiveSelected { name } => format!("Active VPS: '{name}'."),
        Message::ErrorConfig { detail } => format!("Configuration error: {detail}"),
        Message::ErrorSshConnection { detail } => format!("SSH connection error: {detail}"),
        Message::ErrorAuthentication { detail } => format!("SSH authentication failed: {detail}"),
        Message::ErrorCommandFailed { detail } => format!("Command execution failed: {detail}"),
        Message::ErrorHostKeyChanged { detail } => format!("Remote host key changed: {detail}"),
        Message::ErrorTimeout { detail } => format!("Operation timed out: {detail}"),
        Message::ErrorCancelled => "Operation cancelled by signal".to_string(),
        Message::ErrorUploadUnfinished { detail } => {
            format!("{detail}; the file on the server may already have changed")
        }
        Message::ErrorFileNotFound { path } => format!("File not found: {path}"),
        Message::ErrorUnavailable { service } => format!("Service unavailable: {service}"),
        Message::ErrorKeyringUnavailable { key_file } => format!(
            "Primary-key unavailable: the OS keyring did not answer. Unlock or start it, or use \
             the key in {key_file} without --use-keyring; if that file is missing, restore it"
        ),
        Message::ErrorSoftware { op } => format!("Internal failure in {op}; retrying will not help"),
        Message::ErrorRemoteRefused { detail } => {
            format!("The server refused the operation: {detail}")
        }
        Message::ErrorExitStatusMissing => {
            "The remote command ended without an exit status.".to_string()
        }
        Message::ErrorIo { detail } => format!("I/O error: {detail}"),
        Message::ErrorTls { detail } => format!("TLS error: {detail}"),
        Message::ErrorCrypto { op } => format!("Crypto operation failed: {op}"),
        Message::ErrorChannel { detail } => format!("SSH channel failed: {detail}"),
        Message::ErrorSudoDisabled => {
            "sudo and su are disabled for this host (disable_sudo).".to_string()
        }
        Message::ErrorSuPasswordMissing => {
            "su password not configured; use `vps edit --su-password-stdin`.".to_string()
        }
        Message::ErrorCommandTooLong { max, len } => {
            format!("Command too long: {len} characters; the limit is {max} (max_command_chars)")
        }
        Message::ErrorPartialFailure { detail } => format!("Partial failure: {detail}"),
        Message::ErrorInvalidArgument { detail } => format!("Invalid argument: {detail}"),
        Message::ErrorNoActiveVps => {
            // Deliberately surface-agnostic: `health-check --use-active` reaches this
            // variant too, and that surface takes no command, so the older
            // `<VPS> <COMMAND>` wording taught an argv it rejects.
            "no active VPS; run `connect <NAME>` first, or name the target on the command line"
                .to_string()
        }
        Message::ErrorUnexpected { detail } => format!("Unexpected error: {detail}"),
        Message::WarningPrefix => "warning".to_string(),
        Message::PasswordOnArgvWarning => {
            "a password-like value was passed on the command line (visible in process lists); \
             prefer --*-stdin"
                .to_string()
        }
        Message::TimeoutLooksLikeSeconds { timeout } => format!(
            "--timeout {timeout} is only {timeout}ms (< 1s); did you mean seconds? \
             Use e.g. --timeout 5000 for 5s"
        ),
        Message::WorkMayBeDone => {
            "part of the work may have taken effect; check it before repeating the command"
                .to_string()
        }
        Message::RemoteMayStillRun => {
            "the remote command may still be running; check the server before repeating it"
                .to_string()
        }
        Message::HostNotAttempted => "not attempted: the run stopped before this host".to_string(),
        Message::HostStepsNotRun => "; remaining steps not run".to_string(),
        Message::OutputNotUtf8 => {
            "the output had bytes that are not valid UTF-8 and were replaced; \
             use --json to get the original bytes"
                .to_string()
        }
        Message::VpsEdited { name } => format!("VPS '{name}' edited."),
        Message::VpsRenamed { from, to } => format!("VPS '{from}' renamed to '{to}'."),
        Message::ExportCompleted { path } => format!("exported to {path}"),
        Message::ImportCompleted => "import completed".to_string(),
        Message::PrimaryKeyReady { source, key_file } => {
            format!("primary-key ready (source={source}; key_file={key_file})")
        }
        Message::ReencryptCompleted { hosts } => {
            format!("re-encrypt completed for {hosts} host(s)")
        }
        Message::TunnelPressCtrlC => "Press Ctrl+C to terminate.".to_string(),
        Message::HealthCheckOk { name } => format!("Health check passed for '{name}'."),
        Message::ScpUploadCompleted { bytes, ms } => {
            format!("Upload completed: {bytes} bytes in {ms}ms")
        }
        Message::ScpDownloadCompleted { bytes, ms } => {
            format!("Download completed: {bytes} bytes in {ms}ms")
        }
        Message::SftpUploadCompleted { bytes, ms } => {
            format!("SFTP upload completed: {bytes} bytes in {ms}ms")
        }
        Message::SftpDownloadCompleted { bytes, ms } => {
            format!("SFTP download completed: {bytes} bytes in {ms}ms")
        }
        Message::TransferSkipped { count } => {
            format!("Skipped entries (links, FIFOs and devices): {count}")
        }
        Message::SftpFsOpDone { op, path, ms } => {
            format!("sftp {op} ok: {path} ({ms}ms)")
        }
        Message::SftpFsOpDoneTo { op, path, to, ms } => {
            format!("sftp {op} ok: {path} -> {to} ({ms}ms)")
        }
        Message::LocalePreferenceSaved { lang, path } => {
            format!("language preference saved: {lang} ({path})")
        }
        Message::LocalePreferenceCleared => "language preference cleared.".to_string(),
        Message::LocaleStatusTitle => "Locale status:".to_string(),
        Message::TunnelLocalListening {
            bind,
            port,
            remote_host,
            remote_port,
            vps,
            timeout_ms,
        } => format!(
            "SSH tunnel: {bind}:{port} -> {remote_host}:{remote_port} via {vps} (timeout {timeout_ms}ms)"
        ),
        Message::TunnelSocks5Listening {
            bind,
            port,
            vps,
            timeout_ms,
        } => format!("SOCKS5 proxy: {bind}:{port} via {vps} (timeout {timeout_ms}ms)"),
        Message::TunnelStreamLocalListening {
            bind,
            port,
            socket_path,
            vps,
            timeout_ms,
        } => format!(
            "SSH tunnel: {bind}:{port} -> unix:{socket_path} via {vps} (timeout {timeout_ms}ms)"
        ),
        Message::TunnelReverseListening {
            remote_bind,
            remote_port,
            local_host,
            local_port,
            vps,
            timeout_ms,
        } => format!(
            "Reverse tunnel: {remote_bind}:{remote_port} (remote) -> {local_host}:{local_port} \
             via {vps} (timeout {timeout_ms}ms)"
        ),
    }
}
