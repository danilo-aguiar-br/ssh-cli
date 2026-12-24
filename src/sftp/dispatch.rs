// SPDX-License-Identifier: MIT OR Apache-2.0
//! SFTP subcommand dispatch (A7 split).
#![forbid(unsafe_code)]
#![allow(unused_imports)]

use super::*;

/// `--recursive` copies one folder, so a plan with a list of files refuses it on one
/// host and in a fleet alike.
fn refuse_recursive_files(
    plan: &crate::cli::ScpPathPlan,
    recursive: bool,
    direction: &str,
) -> Result<(), SshCliError> {
    if recursive && !matches!(plan, crate::cli::ScpPathPlan::Single { .. }) {
        return Err(SshCliError::InvalidArgument(format!(
            "sftp multi-file {direction} does not combine with --recursive"
        )));
    }
    Ok(())
}

/// Runs the `sftp` subcommand.
///
/// # Errors
/// Returns an error when the operation is cancelled, the target cannot be resolved, the
/// connection or authentication fails, an argument is invalid, or an SFTP operation fails.
pub async fn run_sftp(
    action: SftpAction,
    config_override: Option<PathBuf>,
    opts: SftpOptions,
) -> anyhow::Result<()> {
    if crate::signals::should_stop() {
        return Err(SshCliError::Cancelled.into());
    }

    match action {
        SftpAction::Upload {
            all,
            hosts,
            src,
            dest,
            target,
            recursive,
            ..
        } => {
            let mut opts = opts;
            opts.recursive = recursive;
            let plan = crate::cli::parse_scp_target(
                all,
                hosts,
                crate::cli::TransferSlots::new(src, dest),
                target,
            )
            .map_err(SshCliError::InvalidArgument)?;
            refuse_recursive_files(&plan, recursive, "upload")?;
            match plan {
                crate::cli::ScpPathPlan::Single {
                    selection,
                    path_a: local,
                    path_b: remote,
                } => {
                    let remote = remote_str(&remote)?;
                    if selection.is_batch() {
                        return batch::run_sftp_all_upload(
                            &selection,
                            &local,
                            &remote,
                            config_override,
                            opts,
                        )
                        .await;
                    }
                    let vps::HostSelection::Single(vps_name) = selection else {
                        return Err(SshCliError::InvalidArgument(
                            "internal: expected single-host sftp upload".into(),
                        )
                        .into());
                    };
                    let client =
                        connect_client(vps_name.as_str(), config_override.as_deref(), &opts)
                            .await?;
                    let echo = designated_target(vps_name.as_str());
                    let result = if opts.recursive {
                        client.sftp_upload_tree(&local, &remote).await
                    } else {
                        client.sftp_upload(&local, &remote).await
                    };
                    let _ = client.disconnect().await;
                    emit_transfer(
                        "upload",
                        &echo,
                        &local.display().to_string(),
                        &remote,
                        result?,
                        opts.json,
                        opts.recursive,
                    )?;
                }
                crate::cli::ScpPathPlan::MultiFile {
                    vps,
                    sources,
                    dest_dir,
                } => {
                    let dest = remote_str(&dest_dir)?;
                    let files = batch::upload_plan(&sources, &dest)?;
                    let client =
                        connect_client(vps.as_str(), config_override.as_deref(), &opts).await?;
                    let echo = designated_target(vps.as_str());
                    let local_label = sources
                        .first()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default();
                    let result = batch::upload_files(&client, &files).await;
                    let _ = client.disconnect().await;
                    emit_transfer(
                        "upload",
                        &echo,
                        &local_label,
                        &dest,
                        result?,
                        opts.json,
                        false,
                    )?;
                }
                crate::cli::ScpPathPlan::MultiHostMultiFile {
                    selection,
                    sources,
                    dest_dir,
                } => {
                    return batch::run_sftp_multi_host_multi_file_upload(
                        &selection,
                        sources,
                        &remote_str(&dest_dir)?,
                        config_override,
                        opts,
                    )
                    .await;
                }
            }
        }
        SftpAction::Download {
            all,
            hosts,
            src,
            dest,
            target,
            recursive,
            ..
        } => {
            let mut opts = opts;
            opts.recursive = recursive;
            let plan = crate::cli::parse_scp_target(
                all,
                hosts,
                crate::cli::TransferSlots::new(src, dest),
                target,
            )
            .map_err(SshCliError::InvalidArgument)?;
            refuse_recursive_files(&plan, recursive, "download")?;
            match plan {
                crate::cli::ScpPathPlan::Single {
                    selection,
                    path_a: remote,
                    path_b: local,
                } => {
                    let remote = remote_str(&remote)?;
                    if selection.is_batch() {
                        return batch::run_sftp_all_download(
                            &selection,
                            &remote,
                            &local,
                            config_override,
                            opts,
                        )
                        .await;
                    }
                    let vps::HostSelection::Single(vps_name) = selection else {
                        return Err(SshCliError::InvalidArgument(
                            "internal: expected single-host sftp download".into(),
                        )
                        .into());
                    };
                    let client =
                        connect_client(vps_name.as_str(), config_override.as_deref(), &opts)
                            .await?;
                    let echo = designated_target(vps_name.as_str());
                    let result = if opts.recursive {
                        client.sftp_download_tree(&remote, &local).await
                    } else {
                        client.sftp_download(&remote, &local).await
                    };
                    let _ = client.disconnect().await;
                    emit_transfer(
                        "download",
                        &echo,
                        &local.display().to_string(),
                        &remote,
                        result?,
                        opts.json,
                        opts.recursive,
                    )?;
                }
                crate::cli::ScpPathPlan::MultiFile {
                    vps,
                    sources: remotes,
                    dest_dir: local_dir,
                } => {
                    let client =
                        connect_client(vps.as_str(), config_override.as_deref(), &opts).await?;
                    let echo = designated_target(vps.as_str());
                    let local_label = local_dir.display().to_string();
                    let remote_label = remotes
                        .first()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default();
                    let result = batch::download_files(&client, &remotes, &local_dir).await;
                    let _ = client.disconnect().await;
                    emit_transfer(
                        "download",
                        &echo,
                        &local_label,
                        &remote_label,
                        result?,
                        opts.json,
                        false,
                    )?;
                }
                crate::cli::ScpPathPlan::MultiHostMultiFile {
                    selection,
                    sources: remotes,
                    dest_dir: local_dir,
                } => {
                    return batch::run_sftp_multi_host_multi_file_download(
                        &selection,
                        remotes,
                        &local_dir,
                        config_override,
                        opts,
                    )
                    .await;
                }
            }
        }
        SftpAction::Ls {
            vps_name,
            remote,
            json: json_local,
            ..
        } => {
            let json = opts.json || json_local;
            let client = connect_client(&vps_name, config_override.as_deref(), &opts).await?;
            let timeout_ms = client.timeout_ms();
            let entries = sftp_session::under_timeout(timeout_ms, async {
                let sftp = client.open_sftp().await?;
                let entries = sftp_session::list_dir(&sftp, &remote).await;
                sftp_session::close_sftp(&sftp).await;
                entries
            })
            .await;
            let _ = client.disconnect().await;
            emit_list(&vps_name, &remote, &entries?, json)?;
        }
        SftpAction::Mkdir {
            vps_name,
            remote,
            json: json_local,
            ..
        } => {
            let json = opts.json || json_local;
            let start = Instant::now();
            let client = connect_client(&vps_name, config_override.as_deref(), &opts).await?;
            change_remote(&client, async |sftp| {
                sftp_session::mkdir(sftp, &remote).await
            })
            .await?;
            emit_fs_op(
                "mkdir",
                &vps_name,
                &remote,
                None,
                u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
                json,
            )?;
        }
        SftpAction::Rmdir {
            vps_name,
            remote,
            json: json_local,
            ..
        } => {
            let json = opts.json || json_local;
            // C2: emitted before the SSH handshake. Confirming the directory exists
            // would cost a full connect + auth, and a preview that opens an
            // authenticated session is no longer side-effect free — it shows up in
            // the server's auth log exactly like a real run.
            if crate::cli::dry_run_stop(
                "sftp-rmdir",
                &[
                    ("vps", serde_json::json!(vps_name)),
                    ("remote", serde_json::json!(remote)),
                ],
            )? {
                return Ok(());
            }
            let start = Instant::now();
            let client = connect_client(&vps_name, config_override.as_deref(), &opts).await?;
            change_remote(&client, async |sftp| {
                sftp_session::rmdir(sftp, &remote).await
            })
            .await?;
            emit_fs_op(
                "rmdir",
                &vps_name,
                &remote,
                None,
                u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
                json,
            )?;
        }
        SftpAction::Rm {
            vps_name,
            remote,
            json: json_local,
            ..
        } => {
            let json = opts.json || json_local;
            // C2: see `sftp rmdir` — the preview stays offline on purpose.
            if crate::cli::dry_run_stop(
                "sftp-rm",
                &[
                    ("vps", serde_json::json!(vps_name)),
                    ("remote", serde_json::json!(remote)),
                ],
            )? {
                return Ok(());
            }
            let start = Instant::now();
            let client = connect_client(&vps_name, config_override.as_deref(), &opts).await?;
            change_remote(&client, async |sftp| sftp_session::rm(sftp, &remote).await).await?;
            emit_fs_op(
                "rm",
                &vps_name,
                &remote,
                None,
                u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
                json,
            )?;
        }
        SftpAction::Stat {
            vps_name,
            remote,
            json: json_local,
            ..
        } => {
            let json = opts.json || json_local;
            let client = connect_client(&vps_name, config_override.as_deref(), &opts).await?;
            let timeout_ms = client.timeout_ms();
            let st = sftp_session::under_timeout(timeout_ms, async {
                let sftp = client.open_sftp().await?;
                let st = sftp_session::stat(&sftp, &remote).await;
                sftp_session::close_sftp(&sftp).await;
                st
            })
            .await;
            let _ = client.disconnect().await;
            emit_stat(&vps_name, &st?, json)?;
        }
        SftpAction::Rename {
            vps_name,
            from,
            to,
            json: json_local,
            ..
        } => {
            let json = opts.json || json_local;
            let start = Instant::now();
            let client = connect_client(&vps_name, config_override.as_deref(), &opts).await?;
            change_remote(&client, async |sftp| {
                sftp_session::rename(sftp, &from, &to).await
            })
            .await?;
            emit_fs_op(
                "rename",
                &vps_name,
                &from,
                Some(to.as_str()),
                u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
                json,
            )?;
        }
    }
    Ok(())
}

/// Runs one verb that changes the server, in an SFTP session of its own, and disconnects.
///
/// Opening the session changes nothing there, so it has its own deadline and may be
/// repeated. Once the verb is sent, an end without an answer means that it may have taken
/// effect.
async fn change_remote(
    client: &SshClient,
    verb: impl AsyncFnOnce(&sftp_session::Sftp<'_>) -> SshCliResult<()>,
) -> SshCliResult<()> {
    let timeout_ms = client.timeout_ms();
    let result = match sftp_session::under_timeout(timeout_ms, client.open_sftp()).await {
        Ok(sftp) => {
            let done = sftp_session::under_timeout(timeout_ms, verb(&sftp)).await;
            // A success counts too: printing its result may still fail.
            if matches!(
                done,
                Ok(()) | Err(SshCliError::SshTimeout(_) | SshCliError::ChannelFailed { .. })
            ) {
                crate::json_wire::set_remote_work_done();
            }
            sftp_session::close_sftp(&sftp).await;
            done
        }
        Err(e) => Err(e),
    };
    let _ = client.disconnect().await;
    result
}
