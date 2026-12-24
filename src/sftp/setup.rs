// SPDX-License-Identifier: MIT OR Apache-2.0
//! SFTP option plumbing and session bootstrap (A7 split).
#![forbid(unsafe_code)]
#![allow(unused_imports)]

use super::*;

#[derive(Debug, Default, Clone)]
/// Per-invocation SFTP options resolved at the CLI boundary.
pub struct SftpOptions {
    /// SSH password (resolved).
    pub password: Option<secrecy::SecretString>,
    /// Private key path.
    pub key: Option<String>,
    /// Key passphrase (resolved).
    pub key_passphrase: Option<secrecy::SecretString>,
    /// Total connect+op timeout ms.
    pub timeout: Option<crate::domain::TimeoutMs>,
    /// Replace divergent host key.
    pub replace_host_key: bool,
    /// Emit JSON success envelopes.
    pub json: bool,
    /// Use ssh-agent (CLI/XDG only).
    pub use_agent: bool,
    /// Agent socket / named pipe path.
    pub agent_socket: Option<String>,
    /// Recursive tree transfer.
    pub recursive: bool,
}

/// Connects to a registered host with the CLI overrides applied (incl. agent — G-SFTP-18).
pub(crate) async fn connect_record(
    mut record: crate::vps::model::VpsRecord,
    opts: &SftpOptions,
    config: &Path,
) -> SshCliResult<SshClient> {
    vps::apply_overrides(
        &mut record,
        vps::AuthOverrides {
            password: opts.password.clone(),
            timeout: opts.timeout,
            key_path: opts.key.clone(),
            key_passphrase: opts.key_passphrase.clone(),
            use_agent: opts.use_agent,
            agent_socket: opts.agent_socket.clone(),
            ..Default::default()
        },
    );
    let cfg = vps::build_connection_config(&record, Some(config), opts.replace_host_key);
    SshClient::connect(cfg).await
}

pub(crate) async fn connect_client(
    vps_key: &str,
    config_override: Option<&std::path::Path>,
    opts: &SftpOptions,
) -> anyhow::Result<SshClient> {
    let record = vps::find_by_name(config_override, vps_key)?
        .ok_or_else(|| SshCliError::VpsNotFound(vps_key.to_owned()))?;
    // Explicit Target Designation: one choke point for every SFTP subcommand. The
    // lookup has just succeeded and the socket is not open yet, so a refused or timed
    // out connection still reports which host it was aimed at.
    let _ = publish_target(vps_key);
    let path = vps::resolve_config_path(config_override)?;
    Ok(connect_record(record, opts, &path).await?)
}
