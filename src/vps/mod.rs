// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe`.
#![forbid(unsafe_code)]
//! VPS record CRUD and persistence (XDG + atomic TOML + flock).
//!
//! No `.env` at runtime. Schema v3 English wire (dual-read PT legacy).

/// Active-VPS marker beside `config.toml` (sibling `active` file).
pub mod active;
/// `--config-dir` value to configuration directory (one rule for every module).
mod config_dir;
/// Config path/save/permissions (SRP extract — G-UNSAFE-10).
mod config_io;
/// Config load with the registry re-keyed by record name.
mod config_load;
/// VPS CRUD dispatcher (SRP extract — G-COMP-06).
mod crud;
/// Local doctor + optional SSH probe (SRP extract — G-COMP-02).
mod doctor;
/// `vps edit` / `vps rename` under a single config lock (SRP extract).
pub mod edit;
/// Remote exec / sudo / su (SRP extract — G-COMP-05).
mod exec_ops;
/// SSH health-check fan-out (SRP extract — G-COMP-04).
mod health;
/// Inventory import/export (SRP extract — G-COMP-03).
mod import_export;
/// Replacement of the primary key (`secrets init --force`).
mod key_rotation;
pub mod model;
/// Files of the profile that no export or download may replace.
mod profile_files;
/// Secrets primary-key commands (SRP extract — G-COMP-07).
mod secrets_cmd;
/// Multi-host selection resolution (SRP extract — G-COMP-01).
pub mod selection;

pub use active::{
    active_path, clear_active_if_name, read_active_at, read_active_vps, write_active_vps,
};
pub use config_dir::config_dir_for_override;
pub(crate) use config_io::validate_key_path_exists;
pub use config_io::{
    default_config_path, resolve_config_path, save, winning_layer, write_atomic, ConfigFile,
    ConfigLayer,
};
pub use config_load::load;
pub use crud::run_vps_command;
pub use exec_ops::{
    run_exec, run_exec_with_client, run_su_exec, run_sudo_exec, run_sudo_exec_with_client,
    ExecOptions, HostExecResult,
};
pub use health::{run_health_check, HealthCheckRequest, HostHealthResult};
pub use import_export::parse_import_payload;
pub(crate) use profile_files::refuse_profile_destination;
pub use secrets_cmd::run_secrets_command;
pub use selection::{dedupe_host_names, resolve_host_jobs, HostSelection};

use crate::cli::OutputFormat;
use crate::errors::{SshCliError, SshCliResult};
use crate::ssh::client::ConnectionConfig;
use crate::ssh::known_hosts::KnownHosts;
use anyhow::Result;
use model::{effective_limit, VpsRecord};
use secrecy::SecretString;
use std::path::{Path, PathBuf};

/// Effective JSON choice from the local flag and the global format (IO-001/002).
#[must_use]
pub fn use_json(json_local: bool, format: OutputFormat) -> bool {
    json_local || format == OutputFormat::Json
}

/// Hard cap for secret payloads on stdin (agent hardening / `DoS` guard).
///
/// Passwords and key passphrases must not be multi-megabyte streams.
pub const MAX_SECRET_STDIN_BYTES: u64 = 64 * 1024;

const _: () = assert!(MAX_SECRET_STDIN_BYTES >= 1024);
const _: () = assert!(MAX_SECRET_STDIN_BYTES <= 1024 * 1024);

/// Reads a password line from stdin (no extra echo).
///
/// G-IO-06: rejects payloads larger than [`MAX_SECRET_STDIN_BYTES`] with
/// `EX_DATAERR` semantics via [`SshCliError::InvalidArgument`].
///
/// G-SECDEV-01: returns [`SecretString`] immediately (rules: never keep
/// credentials in bare `String` after the trust boundary). The read buffer is
/// [`zeroize::Zeroizing`] so leftover CR/LF bytes are scrubbed on drop.
///
/// C2: the `--no-input` refusal lives *here*, not in the callers. Guarding
/// `read_stdin_if` alone covered only the exec/scp/tunnel override path — `vps add`
/// and `vps edit` call this function directly, so `--no-input` silently did nothing
/// on the two commands most likely to be scripted unattended.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when `--no-input` is in effect, when the payload
/// exceeds [`MAX_SECRET_STDIN_BYTES`] or when it is empty;
/// [`SshCliError::Cancelled`] when a signal arrives first.
pub fn read_secret_stdin() -> SshCliResult<SecretString> {
    if crate::cli::is_no_input() {
        return Err(SshCliError::InvalidArgument(
            "--no-input forbids reading secrets from stdin; pass the value via flag \
             or drop --no-input"
                .to_string(),
        ));
    }
    let buf = read_or_cancel("stdin_reader", read_stdin_capped)??;
    if buf.len() as u64 > MAX_SECRET_STDIN_BYTES {
        return Err(SshCliError::InvalidArgument(format!(
            "stdin secret exceeds max size of {MAX_SECRET_STDIN_BYTES} bytes"
        )));
    }
    let trimmed = buf.trim_end_matches(['\r', '\n']);
    if trimmed.is_empty() {
        return Err(SshCliError::InvalidArgument(
            "the secret read from stdin is empty".to_string(),
        ));
    }
    Ok(SecretString::from(trimmed.to_owned()))
}

/// Runs a read that can block without end, as on a FIFO nobody writes to.
///
/// It runs on its own thread: Ctrl+C and SIGTERM only raise a flag here, and a blocked
/// read never looks at it. A thread left behind ends with the process.
///
/// # Errors
/// [`SshCliError::Cancelled`] when a signal arrives first, and an error when the thread
/// does not start or panics. The result of `read` itself comes back untouched.
fn read_or_cancel<T: Send + 'static>(
    name: &'static str,
    read: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> SshCliResult<std::io::Result<T>> {
    use std::sync::mpsc::{sync_channel, RecvTimeoutError};

    let (sender, receiver) = sync_channel(1);
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            // The receiver is gone after a signal, and then nobody needs the answer.
            let _ = sender.send(read());
        })?;
    let poll = std::time::Duration::from_millis(crate::constants::FAN_OUT_SIGNAL_POLL_INTERVAL_MS);
    loop {
        if crate::signals::should_stop() {
            return Err(SshCliError::Cancelled);
        }
        match receiver.recv_timeout(poll) {
            Ok(result) => return Ok(result),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(SshCliError::software(name)),
        }
    }
}

/// Reads stdin up to one byte past the cap, so the caller can tell that it was exceeded.
fn read_stdin_capped() -> std::io::Result<zeroize::Zeroizing<String>> {
    use std::io::Read;
    let mut buf = zeroize::Zeroizing::new(String::new());
    std::io::stdin()
        .take(MAX_SECRET_STDIN_BYTES + 1)
        .read_to_string(&mut buf)?;
    Ok(buf)
}

/// Refuses more than one `--*-stdin` flag: the first read would take all the input.
///
/// Call it before the first [`read_secret_stdin`] with one entry per flag.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when two or more flags are set.
pub fn ensure_single_stdin_secret(flags: &[bool]) -> SshCliResult<()> {
    if flags.iter().filter(|set| **set).count() > 1 {
        return Err(SshCliError::InvalidArgument(
            "only one --*-stdin per one-shot invocation (stdin is drained once); \
             use vps edit for the remaining secrets"
                .into(),
        ));
    }
    Ok(())
}

/// Per-invocation credential overrides applied on top of a stored `VpsRecord`.
///
/// # Why a struct (B3)
///
/// This cluster travelled as eight positional parameters through `exec`, `scp`,
/// `sftp`, `tunnel` and `health-check`. Six of the eight are
/// `Option<SecretString>` / `Option<String>` / `bool`, so transposing password
/// with sudo-password — or key path with agent socket — compiled cleanly and
/// only surfaced as an authentication failure against a real host. Naming the
/// fields makes that class of mistake a compile error.
///
/// G-SECDEV-02: secret overrides arrive already wrapped in [`SecretString`]
/// (zeroize-on-drop); never re-accept a bare password `String` past the CLI
/// boundary.
#[derive(Debug, Default, Clone)]
pub(crate) struct AuthOverrides {
    /// SSH password override.
    pub password: Option<SecretString>,
    /// `sudo` password override.
    pub sudo_password: Option<SecretString>,
    /// `su -` password override.
    pub su_password: Option<SecretString>,
    /// Connection timeout override (already refined at the CLI boundary).
    pub timeout: Option<crate::domain::TimeoutMs>,
    /// Private key path override.
    pub key_path: Option<String>,
    /// Key passphrase override.
    pub key_passphrase: Option<SecretString>,
    /// Force ssh-agent authentication.
    pub use_agent: bool,
    /// Explicit agent socket (implies [`Self::use_agent`]).
    pub agent_socket: Option<String>,
}

/// Applies runtime overrides onto a cloned `VpsRecord`.
///
/// A method asked for on the command line replaces the stored ones. Kept as a fallback, a
/// stored password would answer for a refused `--key`, and the caller would believe that
/// the key works. Two methods asked for together are both kept. A passphrase alone still
/// unlocks the stored key.
pub(crate) fn apply_overrides(vps: &mut VpsRecord, overrides: AuthOverrides) {
    use crate::domain::KeyPath;
    let AuthOverrides {
        password,
        sudo_password,
        su_password,
        timeout,
        key_path,
        key_passphrase,
        use_agent,
        agent_socket,
    } = overrides;
    let use_agent = use_agent || agent_socket.is_some();
    if password.is_some() || key_path.is_some() || use_agent {
        if password.is_none() {
            vps.password = SecretString::from(String::new());
        }
        // The stored passphrase belongs to the stored key, not to another one.
        let same_key =
            key_path.as_deref().map(Path::new) == vps.key_path.as_ref().map(KeyPath::as_path);
        if !same_key {
            vps.key_path = None;
            vps.key_passphrase = None;
        }
        if !use_agent {
            vps.use_agent = false;
            vps.agent_socket = None;
        }
    }
    if let Some(pwd) = password {
        vps.password = pwd;
    }
    if let Some(spwd) = sudo_password {
        vps.sudo_password = Some(spwd);
    }
    if let Some(sp) = su_password {
        vps.su_password = Some(sp);
    }
    // G-TYPE-18: timeout already refined at the CLI / options boundary.
    if let Some(t) = timeout {
        vps.timeout_ms = t;
    }
    if let Some(k) = key_path {
        if let Ok(kp) = KeyPath::try_new(k) {
            vps.key_path = Some(kp);
        }
    }
    if let Some(kp) = key_passphrase {
        vps.key_passphrase = Some(kp);
    }
    if use_agent {
        vps.use_agent = true;
    }
    if let Some(sock) = agent_socket {
        vps.agent_socket = Some(sock);
    }
}

pub(crate) fn validate_command_length(command: &str, max_command_chars: usize) -> SshCliResult<()> {
    let lim = effective_limit(max_command_chars);
    let len = command.chars().count();
    if len > lim {
        return Err(SshCliError::CommandTooLong {
            max: max_command_chars,
            len,
        });
    }
    if command.trim().is_empty() {
        return Err(SshCliError::InvalidArgument("empty command".to_string()));
    }
    // G-PROC-03: reject NUL in remote shell payloads. C-string / argv truncation
    // and opaque binary injection must not reach `channel.exec` / `sh -c` packing.
    // (CR/LF are allowed — multi-line remote scripts are intentional.)
    if command.as_bytes().contains(&0) {
        return Err(SshCliError::InvalidArgument(
            "command contains null byte".to_string(),
        ));
    }
    Ok(())
}

/// Sets the active VPS by writing its name to `<config_dir>/active` (sibling file).
///
/// Workload: **local marker file**. Sequential justified: single write; no host fan-out.
///
/// # Errors
/// Returns `SshCliError::InvalidArgument` when `name` is not a valid host name, and an error
/// when the configuration cannot be loaded or the marker cannot be written.
pub async fn run_connect(
    name: &str,
    config_override: Option<PathBuf>,
    format: OutputFormat,
) -> Result<()> {
    // Same rule as `exec`: a name with control or bidi characters never becomes a target.
    // `vps rename` still repairs such a host, because it does not select it.
    let name = crate::domain::VpsName::from_stored(name)
        .map_err(|e| SshCliError::InvalidArgument(e.to_string()))?;
    let name = name.as_str();
    let path = resolve_config_path(config_override.as_deref())?;
    let file = load(&path)?;
    if !file.hosts.contains_key(name) {
        return Err(SshCliError::VpsNotFound(name.to_string()).into());
    }

    write_active_vps(&path, name)?;
    crate::output::emit_success(
        "vps-connected",
        serde_json::json!({ "name": name }),
        &crate::i18n::t(crate::i18n::Message::VpsActiveSelected {
            name: name.to_string(),
        }),
        format == OutputFormat::Json,
    )?;
    Ok(())
}

/// Looks up a VPS record by name.
///
/// Borrows the config override; returns an owned [`VpsRecord`] (cloned from the
/// on-disk map) so the caller can mutate without holding the file open.
///
/// # Errors
/// Returns an error when the configuration path cannot be resolved or the file cannot be
/// loaded.
pub fn find_by_name(config_override: Option<&Path>, name: &str) -> SshCliResult<Option<VpsRecord>> {
    let path = resolve_config_path(config_override)?;
    let file = load(&path)?;
    Ok(file.hosts.get(name).cloned())
}

/// Builds `ConnectionConfig` from a `VpsRecord`.
pub fn build_connection_config(
    vps: &VpsRecord,
    config_toml: Option<&Path>,
    replace_host_key: bool,
) -> ConnectionConfig {
    let known_hosts_path = config_toml.map(KnownHosts::path_beside_config);
    let tls = if vps.tls {
        let sni = vps
            .tls_sni
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| vps.host.as_str());
        let client_cert = vps
            .tls_client_cert
            .as_ref()
            .map(|p| std::path::PathBuf::from(p.as_str()));
        let client_key = vps
            .tls_client_key
            .as_ref()
            .map(|p| std::path::PathBuf::from(p.as_str()));
        // Passed on as stored: the TLS dialer refuses what is not valid. Dropping the
        // options here would connect without TLS to a host that asks for it.
        Some(crate::tls::TlsConnectOptions {
            sni: sni.trim().to_owned(),
            client_cert,
            client_key,
            root_ca: vps.tls_ca.as_ref().map(std::path::PathBuf::from),
        })
    } else {
        None
    };
    ConnectionConfig {
        host: vps.host.clone(),
        port: vps.port,
        username: vps.username.clone(),
        password: vps.password.clone(),
        key_path: vps.key_path.clone(),
        key_passphrase: vps.key_passphrase.clone(),
        timeout_ms: vps.timeout_ms,
        known_hosts_path,
        replace_host_key,
        tls,
        use_agent: vps.use_agent,
        agent_socket: vps.agent_socket.as_ref().map(std::path::PathBuf::from),
    }
}

// Exec family: see `exec_ops` module (G-COMP-05 + G-DRY-01).

// Health-check: see `health` module (G-COMP-04).

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
