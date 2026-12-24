// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe` permitted (crate root allows only OS FFI / test env).
#![forbid(unsafe_code)]
//! File transfer via SCP over SSH (one-shot).
//!
//! Wrapper around [`SshClient`] `upload` and `download` methods.
//! Regular files only (no `-r` / no SFTP subsystem).
//!
//! # Workload classification
//!
//! **I/O-bound** (network + disk). Multi-host `--all` / `--hosts` uses
//! [`crate::concurrency::map_bounded_with`] via [`crate::vps::resolve_host_jobs`]
//! (one permit = one SSH **session**).
//!
//! **Multi-file (G-PAR-47):** one host, N files → **one** `connect`, serial
//! transfers on that session (auth RTT once; `&mut` client cannot safely fan-out
//! channels without redesign). Parallelism useful at **host** granularity.
//!
//! **Multi-host × multi-file (G-PAR-48):** outer `map_bounded` per host; inner
//! multi-file session reuse. Batch JSON even when `--hosts` has one name (G-PAR-36).

use crate::cli::ScpAction;
use crate::errors::{HostVerdict, SshCliError};
use crate::i18n::{self, Message};
use crate::output;
use crate::ssh::client::{SshClient, SshClientTrait, TransferResult};
use crate::ssh::scp_wire::scp_file_name;
use crate::ssh::sftp_path::remote_str;
use crate::vps;
use std::path::{Path, PathBuf};

mod batch;
mod multi_host;

use batch::{run_scp_multi_file_download, run_scp_multi_file_upload};
use multi_host::{
    run_scp_all_download, run_scp_all_upload, run_scp_multi_host_multi_file_download,
    run_scp_multi_host_multi_file_upload,
};

/// Runtime overrides for the `scp` subcommand (parity with exec).
///
/// G-SECDEV-02: secrets are [`secrecy::SecretString`] from the CLI boundary.
/// G-TYPE-18: `timeout` is refined [`crate::domain::TimeoutMs`].
#[derive(Debug, Default, Clone)]
pub struct ScpOptions {
    /// SSH password (already resolved from flag or stdin).
    pub password: Option<secrecy::SecretString>,
    /// Private key path.
    pub key: Option<String>,
    /// Key passphrase (already resolved).
    pub key_passphrase: Option<secrecy::SecretString>,
    /// Total connect+transfer timeout in ms (refined at CLI boundary).
    pub timeout: Option<crate::domain::TimeoutMs>,
    /// Replace divergent host key (global `--replace-host-key`).
    pub replace_host_key: bool,
    /// Emit success JSON (local flag or global format).
    pub json: bool,
    /// Use ssh-agent (G-SFTP-17 / G-SSH-04 parity). CLI/XDG only.
    pub use_agent: bool,
    /// Agent socket (Unix) or named pipe (Windows).
    pub agent_socket: Option<String>,
}

/// Per-host SCP outcome for multi-host batch output.
#[derive(Debug, Clone)]
pub struct HostScpResult {
    /// VPS name.
    pub name: String,
    /// Whether transfer succeeded.
    pub ok: bool,
    /// Bytes transferred when ok.
    pub bytes: Option<u64>,
    /// Duration ms when measured.
    pub duration_ms: Option<u64>,
    /// Effective local path (download may be host-suffixed).
    pub local: Option<String>,
    /// Error detail.
    pub error: Option<String>,
    /// Code and repeatability of the failure; `None` when `ok`.
    pub verdict: Option<crate::errors::HostVerdict>,
}

impl HostScpResult {
    /// Row of one transfer, from what the client returned.
    pub(crate) fn from_transfer(
        name: String,
        local: &Path,
        result: Result<TransferResult, SshCliError>,
    ) -> Self {
        let local = Some(local.display().to_string());
        match result {
            Ok(t) => Self {
                name,
                ok: true,
                bytes: Some(t.bytes_transferred),
                duration_ms: Some(t.duration_ms),
                local,
                error: None,
                verdict: None,
            },
            Err(e) => Self::failed(name, local, &e),
        }
    }

    /// Row of a host or file that failed: the only place that fills `error` and `verdict`.
    pub(crate) fn failed(name: String, local: Option<String>, err: &SshCliError) -> Self {
        Self {
            name,
            ok: false,
            bytes: None,
            duration_ms: None,
            local,
            error: Some(i18n::host_error_text(err)),
            verdict: Some(HostVerdict::of(err)),
        }
    }
}

/// Opens the session of one registered host.
async fn connect_host(
    record: &vps::model::VpsRecord,
    config: &Path,
    replace_host_key: bool,
) -> Result<Box<dyn SshClientTrait>, SshCliError> {
    let cfg = vps::build_connection_config(record, Some(config), replace_host_key);
    let client: Box<dyn SshClientTrait> = <SshClient as SshClientTrait>::connect(cfg).await?;
    Ok(client)
}

/// Runs the SCP subcommand (upload/download), single host, multi-file, or multi-host.
///
/// # Errors
/// Returns an error when the operation is cancelled, the target cannot be resolved, the
/// connection or authentication fails, an argument is invalid, or a transfer fails.
pub async fn run_scp(
    action: ScpAction,
    config_override: Option<PathBuf>,
    opts: ScpOptions,
) -> anyhow::Result<()> {
    if crate::signals::should_stop() {
        return Err(SshCliError::Cancelled.into());
    }

    match action {
        ScpAction::Upload {
            all,
            hosts,
            src,
            dest,
            target,
            ..
        } => {
            let plan = crate::cli::parse_scp_target(
                all,
                hosts,
                crate::cli::TransferSlots::new(src, dest),
                target,
            )
            .map_err(SshCliError::InvalidArgument)?;
            match plan {
                crate::cli::ScpPathPlan::MultiFile {
                    vps,
                    sources,
                    dest_dir,
                } => {
                    return run_scp_multi_file_upload(
                        &vps,
                        sources,
                        &dest_dir,
                        config_override,
                        opts,
                    )
                    .await;
                }
                crate::cli::ScpPathPlan::MultiHostMultiFile {
                    selection,
                    sources,
                    dest_dir,
                } => {
                    return run_scp_multi_host_multi_file_upload(
                        &selection,
                        sources,
                        &dest_dir,
                        config_override,
                        opts,
                    )
                    .await;
                }
                crate::cli::ScpPathPlan::Single {
                    selection,
                    path_a: local,
                    path_b: remote,
                } => {
                    // GAP-SSH-SCP-001 / SCP-019: check both paths before connecting.
                    remote_str(&remote)?;
                    if local.is_dir() {
                        return Err(SshCliError::InvalidArgument(
                            crate::constants::SCP_UPLOAD_FILE_ONLY_MSG.to_string(),
                        )
                        .into());
                    }
                    if !local.is_file() {
                        return Err(SshCliError::FileNotFound(local.display().to_string()).into());
                    }
                    scp_file_name(&local, false)?;

                    if selection.is_batch() {
                        return run_scp_all_upload(
                            &selection,
                            &local,
                            &remote,
                            config_override,
                            opts,
                        )
                        .await;
                    }
                    let vps::HostSelection::Single(vps_name) = selection else {
                        // G-SEC-08: fail closed instead of panic on invariant slip.
                        return Err(SshCliError::InvalidArgument(
                            "internal: expected single-host selection for non-batch SCP".into(),
                        )
                        .into());
                    };
                    let vps_key = vps_name.as_str();

                    let mut record = vps::find_by_name(config_override.as_deref(), vps_key)?
                        .ok_or_else(|| SshCliError::VpsNotFound(vps_key.to_owned()))?;
                    // Explicit Target Designation: publish only after the lookup
                    // succeeded, so a `VpsNotFound` envelope never claims a host that
                    // was never resolved. Same seam and same reason as `exec`.
                    let target = crate::json_wire::ExecTarget::new(
                        vps_key,
                        crate::json_wire::TargetSource::Argv,
                    );
                    crate::json_wire::set_resolved_target(&target);

                    apply_scp_options(&mut record, &opts);

                    let path = crate::vps::resolve_config_path(config_override.as_deref())?;
                    let client = connect_host(&record, &path, opts.replace_host_key).await?;
                    run_scp_upload_with_client(&target, &local, &remote, client, opts.json).await?;
                }
            }
        }
        ScpAction::Download {
            all,
            hosts,
            src,
            dest,
            target,
            ..
        } => {
            let plan = crate::cli::parse_scp_target(
                all,
                hosts,
                crate::cli::TransferSlots::new(src, dest),
                target,
            )
            .map_err(SshCliError::InvalidArgument)?;
            match plan {
                crate::cli::ScpPathPlan::MultiFile {
                    vps,
                    sources: remotes,
                    dest_dir: local_dir,
                } => {
                    return run_scp_multi_file_download(
                        &vps,
                        remotes,
                        &local_dir,
                        config_override,
                        opts,
                    )
                    .await;
                }
                crate::cli::ScpPathPlan::MultiHostMultiFile {
                    selection,
                    sources: remotes,
                    dest_dir: local_dir,
                } => {
                    return run_scp_multi_host_multi_file_download(
                        &selection,
                        remotes,
                        &local_dir,
                        config_override,
                        opts,
                    )
                    .await;
                }
                crate::cli::ScpPathPlan::Single {
                    selection,
                    path_a: remote,
                    path_b: local,
                } => {
                    remote_str(&remote)?;
                    if selection.is_batch() {
                        return run_scp_all_download(
                            &selection,
                            &remote,
                            &local,
                            config_override,
                            opts,
                        )
                        .await;
                    }
                    if local.is_dir() {
                        return Err(SshCliError::InvalidArgument(
                            crate::constants::SCP_DOWNLOAD_LOCAL_NOT_DIRECTORY_MSG.to_string(),
                        )
                        .into());
                    }
                    let vps::HostSelection::Single(vps_name) = selection else {
                        // G-SEC-08: fail closed instead of panic on invariant slip.
                        return Err(SshCliError::InvalidArgument(
                            "internal: expected single-host selection for non-batch SCP".into(),
                        )
                        .into());
                    };
                    let vps_key = vps_name.as_str();

                    let mut record = vps::find_by_name(config_override.as_deref(), vps_key)?
                        .ok_or_else(|| SshCliError::VpsNotFound(vps_key.to_owned()))?;
                    // Explicit Target Designation: publish only after the lookup
                    // succeeded, so a `VpsNotFound` envelope never claims a host that
                    // was never resolved. Same seam and same reason as `exec`.
                    let target = crate::json_wire::ExecTarget::new(
                        vps_key,
                        crate::json_wire::TargetSource::Argv,
                    );
                    crate::json_wire::set_resolved_target(&target);

                    apply_scp_options(&mut record, &opts);

                    let path = crate::vps::resolve_config_path(config_override.as_deref())?;
                    let client = connect_host(&record, &path, opts.replace_host_key).await?;
                    run_scp_download_with_client(&target, &remote, &local, client, opts.json)
                        .await?;
                }
            }
        }
    }
    Ok(())
}

/// Applies the command-line credentials to one host, under the same rules as `exec`.
pub(crate) fn apply_scp_options(record: &mut crate::vps::model::VpsRecord, opts: &ScpOptions) {
    // G-MEM-SCP: borrow opts (often behind Arc) and clone secrets into the record.
    // Prefer Arc fan-out over cloning ScpOptions per host.
    vps::apply_overrides(
        record,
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
}

/// Testable SCP upload that accepts the client as a parameter.
///
/// # Errors
/// Returns the transfer error of the client, or an error when the result cannot be written.
pub async fn run_scp_upload_with_client(
    target: &crate::json_wire::ExecTarget,
    local: &std::path::Path,
    remote: &std::path::Path,
    client: Box<dyn SshClientTrait>,
    json: bool,
) -> anyhow::Result<()> {
    let result = client.upload(local, remote).await;
    let _ = client.disconnect().await;
    let result = result?;
    if json {
        output::print_transfer_json(
            "upload",
            target,
            &local.display().to_string(),
            &remote.display().to_string(),
            &result,
        )?;
    } else {
        output::try_print_success(&i18n::t(Message::ScpUploadCompleted {
            bytes: result.bytes_transferred,
            ms: result.duration_ms,
        }))?;
    }
    Ok(())
}

/// Testable SCP download that accepts the client as a parameter.
///
/// # Errors
/// Returns the transfer error of the client, or an error when the result cannot be written.
pub async fn run_scp_download_with_client(
    target: &crate::json_wire::ExecTarget,
    remote: &std::path::Path,
    local: &std::path::Path,
    client: Box<dyn SshClientTrait>,
    json: bool,
) -> anyhow::Result<()> {
    let result = client.download(remote, local).await;
    let _ = client.disconnect().await;
    let result = result?;
    if json {
        output::print_transfer_json(
            "download",
            target,
            &local.display().to_string(),
            &remote.display().to_string(),
            &result,
        )?;
    } else {
        output::try_print_success(&i18n::t(Message::ScpDownloadCompleted {
            bytes: result.bytes_transferred,
            ms: result.duration_ms,
        }))?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
