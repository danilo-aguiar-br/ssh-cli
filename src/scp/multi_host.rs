// SPDX-License-Identifier: MIT OR Apache-2.0
// G-COMP: multi-host SCP fan-out (extracted from scp/batch for line budget).
#![forbid(unsafe_code)]
//! Multi-host SCP paths using bounded concurrency.

use super::batch::{
    cancelled_host_scp, ensure_distinct_downloads, finish_scp_batch, finish_scp_nested_batch,
    multi_file_download_on_session, multi_file_upload_on_session, validate_remote_sources,
    validate_upload,
};
use super::{apply_scp_options, connect_host, HostScpResult, ScpOptions};
use crate::concurrency::map_bounded_with;
use crate::errors::{SshCliError, SshCliResult};
use crate::ssh::client::SshClientTrait;
use crate::ssh::sftp_path::host_path_component;
use crate::vps;
use crate::vps::model::VpsRecord;
use std::path::{Path, PathBuf};

pub(crate) async fn run_scp_multi_host_multi_file_upload(
    selection: &vps::HostSelection,
    sources: Vec<PathBuf>,
    remote_dir: &Path,
    config_override: Option<PathBuf>,
    opts: ScpOptions,
) -> anyhow::Result<()> {
    validate_upload(&sources, remote_dir).await?;
    let path = vps::resolve_config_path(config_override.as_deref())?;
    let file = vps::load(&path)?;
    let jobs = vps::resolve_host_jobs(selection, &file)?;
    // B4: keep the requested host order so never-admitted hosts still get a row.
    let names: Vec<String> = jobs.iter().map(|(n, _)| n.clone()).collect();
    let limit = crate::concurrency::effective_limit();
    let remote_dir = remote_dir.to_path_buf();
    let path_c = path.clone();
    let replace = opts.replace_host_key;
    let sources_c = sources.clone();
    let json = opts.json;
    // G-MEM-SCP: share options across host tasks (Arc clone, not ScpOptions clone).
    let opts_arc = std::sync::Arc::new(opts);

    tracing::info!(
        hosts = jobs.len(),
        files = sources.len(),
        max_concurrency = limit,
        "multi-host multi-file scp upload (session reuse per host)"
    );

    let work = move |(name, mut record): (String, VpsRecord)| {
        let opts = opts_arc.clone();
        let path_c = path_c.clone();
        let remote_dir = remote_dir.clone();
        let sources = sources_c.clone();
        async move {
            // G5/G17: one cancelled row per source so nested batch cardinality is honest.
            if crate::signals::should_stop() {
                return sources
                    .iter()
                    .map(|local| {
                        cancelled_host_scp(
                            format!("{name}:{}", local.display()),
                            Some(local.display().to_string()),
                        )
                    })
                    .collect();
            }
            apply_scp_options(&mut record, opts.as_ref());
            match connect_host(&record, &path_c, replace).await {
                Ok(client) => {
                    let out = multi_file_upload_on_session(
                        client.as_ref(),
                        &sources,
                        &remote_dir,
                        Some(&name),
                    )
                    .await;
                    let _ = client.disconnect().await;
                    out
                }
                Err(e) => vec![HostScpResult::failed(name, None, &e)],
            }
        }
    };
    let results = map_bounded_with(jobs, limit, work, |rows| rows.iter().any(|h| !h.ok)).await;

    finish_scp_nested_batch("upload", results, &names, limit, json)
}

/// Checks the final names of one host and creates its folder, before the first file.
async fn prepare_host_downloads(
    client: &dyn SshClientTrait,
    remotes: &[PathBuf],
    host_subdir: &Path,
) -> SshCliResult<()> {
    ensure_distinct_downloads(remotes, client.is_windows_server())?;
    tokio::fs::create_dir_all(host_subdir).await?;
    Ok(())
}

/// G-PAR-48: multi-host × multi-file download — local paths host-suffixed under dest dir.
pub(crate) async fn run_scp_multi_host_multi_file_download(
    selection: &vps::HostSelection,
    remotes: Vec<PathBuf>,
    local_dir: &Path,
    config_override: Option<PathBuf>,
    opts: ScpOptions,
) -> anyhow::Result<()> {
    validate_remote_sources(&remotes)?;
    let dest_meta = tokio::fs::metadata(local_dir).await;
    match dest_meta {
        Ok(m) if m.is_file() => {
            return Err(SshCliError::InvalidArgument(
                "multi-file download destination must be a directory (not an existing file)".into(),
            )
            .into());
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            tokio::fs::create_dir_all(local_dir)
                .await
                .map_err(SshCliError::Io)?;
        }
        Err(e) => return Err(SshCliError::Io(e).into()),
    }

    let path = vps::resolve_config_path(config_override.as_deref())?;
    let file = vps::load(&path)?;
    let jobs = vps::resolve_host_jobs(selection, &file)?;
    // B4: keep the requested host order so never-admitted hosts still get a row.
    let names: Vec<String> = jobs.iter().map(|(n, _)| n.clone()).collect();
    let limit = crate::concurrency::effective_limit();
    let local_dir = local_dir.to_path_buf();
    let path_c = path.clone();
    let replace = opts.replace_host_key;
    let remotes_c = remotes.clone();
    let json = opts.json;
    let opts_arc = std::sync::Arc::new(opts);

    tracing::info!(
        hosts = jobs.len(),
        files = remotes.len(),
        max_concurrency = limit,
        "multi-host multi-file scp download (session reuse per host)"
    );

    let work = move |(name, mut record): (String, VpsRecord)| {
        let opts = opts_arc.clone();
        let path_c = path_c.clone();
        let remotes = remotes_c.clone();
        // Avoid collisions across hosts: dest/host/basename
        let host_subdir = local_dir.join(host_path_component(&name));
        async move {
            if crate::signals::should_stop() {
                return remotes
                    .iter()
                    .map(|remote| cancelled_host_scp(format!("{name}:{}", remote.display()), None))
                    .collect();
            }
            apply_scp_options(&mut record, opts.as_ref());
            match connect_host(&record, &path_c, replace).await {
                Ok(client) => {
                    let ready =
                        prepare_host_downloads(client.as_ref(), &remotes, &host_subdir).await;
                    let out = match ready {
                        Ok(()) => {
                            multi_file_download_on_session(
                                client.as_ref(),
                                &remotes,
                                &host_subdir,
                                Some(&name),
                            )
                            .await
                        }
                        Err(e) => vec![HostScpResult::failed(name, None, &e)],
                    };
                    let _ = client.disconnect().await;
                    out
                }
                Err(e) => vec![HostScpResult::failed(name, None, &e)],
            }
        }
    };
    let results = map_bounded_with(jobs, limit, work, |rows| rows.iter().any(|h| !h.ok)).await;

    finish_scp_nested_batch("download", results, &names, limit, json)
}

pub(crate) async fn run_scp_all_upload(
    selection: &vps::HostSelection,
    local: &Path,
    remote: &Path,
    config_override: Option<PathBuf>,
    opts: ScpOptions,
) -> anyhow::Result<()> {
    let path = vps::resolve_config_path(config_override.as_deref())?;
    let file = vps::load(&path)?;
    let jobs = vps::resolve_host_jobs(selection, &file)?;
    // B4: keep the requested host order so never-admitted hosts still get a row.
    let names: Vec<String> = jobs.iter().map(|(n, _)| n.clone()).collect();
    let limit = crate::concurrency::effective_limit();
    let local_owned = local.to_path_buf();
    let remote_owned = remote.to_path_buf();
    let path_c = path.clone();
    let replace = opts.replace_host_key;

    tracing::info!(
        hosts = jobs.len(),
        max_concurrency = limit,
        "multi-host scp upload fan-out"
    );

    let json = opts.json;
    let opts_arc = std::sync::Arc::new(opts);
    let work = move |(name, mut record): (String, VpsRecord)| {
        let opts = opts_arc.clone();
        let local_owned = local_owned.clone();
        let remote_owned = remote_owned.clone();
        let path_c = path_c.clone();
        async move {
            if crate::signals::should_stop() {
                return cancelled_host_scp(name, Some(local_owned.display().to_string()));
            }
            apply_scp_options(&mut record, opts.as_ref());
            let result = match connect_host(&record, &path_c, replace).await {
                Ok(client) => {
                    let result = client.upload(&local_owned, &remote_owned).await;
                    let _ = client.disconnect().await;
                    result
                }
                Err(e) => Err(e),
            };
            HostScpResult::from_transfer(name, &local_owned, result)
        }
    };
    let results = map_bounded_with(jobs, limit, work, |h| !h.ok).await;

    finish_scp_batch("upload", results, &names, limit, json)
}

pub(crate) async fn run_scp_all_download(
    selection: &vps::HostSelection,
    remote: &Path,
    local_prefix: &Path,
    config_override: Option<PathBuf>,
    opts: ScpOptions,
) -> anyhow::Result<()> {
    let path = vps::resolve_config_path(config_override.as_deref())?;
    let file = vps::load(&path)?;
    let jobs = vps::resolve_host_jobs(selection, &file)?;
    // B4: keep the requested host order so never-admitted hosts still get a row.
    let names: Vec<String> = jobs.iter().map(|(n, _)| n.clone()).collect();
    let limit = crate::concurrency::effective_limit();
    let remote_owned = remote.to_path_buf();
    let local_prefix = local_prefix.to_path_buf();
    let path_c = path.clone();
    let replace = opts.replace_host_key;
    let json = opts.json;
    let opts_arc = std::sync::Arc::new(opts);

    tracing::info!(
        hosts = jobs.len(),
        max_concurrency = limit,
        "multi-host scp download fan-out"
    );

    let work = move |(name, mut record): (String, VpsRecord)| {
        let opts = opts_arc.clone();
        let remote_owned = remote_owned.clone();
        let mut local_path = local_prefix.clone().into_os_string();
        local_path.push(".");
        local_path.push(host_path_component(&name));
        let local_path = PathBuf::from(local_path);
        let path_c = path_c.clone();
        async move {
            if crate::signals::should_stop() {
                return cancelled_host_scp(name, Some(local_path.display().to_string()));
            }
            apply_scp_options(&mut record, opts.as_ref());
            let result = match connect_host(&record, &path_c, replace).await {
                Ok(client) => {
                    let result = client.download(&remote_owned, &local_path).await;
                    let _ = client.disconnect().await;
                    result
                }
                Err(e) => Err(e),
            };
            HostScpResult::from_transfer(name, &local_path, result)
        }
    };
    let results = map_bounded_with(jobs, limit, work, |h| !h.ok).await;

    finish_scp_batch("download", results, &names, limit, json)
}
