// SPDX-License-Identifier: MIT OR Apache-2.0
//! Multi-file and multi-host SCP batch paths (G-COMP-06c).
//!
//! Workload: **I/O-bound**. Multi-host uses [`crate::concurrency::map_bounded_with`]
//! (one permit = one SSH session). Multi-file on one host reuses one session
//! (G-PAR-47). Secrets stay in [`super::ScpOptions`] as [`secrecy::SecretString`].
#![forbid(unsafe_code)]

use super::{apply_scp_options, connect_host, HostScpResult, ScpOptions};
use crate::errors::{HostVerdict, SshCliError, SshCliResult};
use crate::output;
use crate::ssh::client::SshClientTrait;
use crate::ssh::remote_platform::remote_basename;
use crate::ssh::scp_wire::scp_file_name;
use crate::ssh::sftp_path::{ensure_distinct_names, local_download_path, remote_str};
use crate::vps;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::task::Poll;

/// Name used when a path has no final component.
const FALLBACK_FILE_NAME: &str = "file";

/// Drives every future to completion concurrently, preserving input order.
///
/// B8: the previous window used `tokio::join!` on the first two entries and ran
/// the rest serially, so `--scp-file-concurrency 8` behaved like `2`. The futures
/// borrow the shared session (`&dyn SshClientTrait`), so `JoinSet` — which needs
/// `'static` — is not available; polling them in place is.
async fn join_window<T>(mut futures: Vec<Pin<Box<dyn Future<Output = T> + Send + '_>>>) -> Vec<T> {
    let mut slots: Vec<Option<T>> = (0..futures.len()).map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut all_ready = true;
        for (slot, fut) in slots.iter_mut().zip(futures.iter_mut()) {
            if slot.is_some() {
                continue;
            }
            match fut.as_mut().poll(cx) {
                Poll::Ready(value) => *slot = Some(value),
                Poll::Pending => all_ready = false,
            }
        }
        if all_ready {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    // Every slot was filled before `poll_fn` resolved.
    slots.into_iter().flatten().collect()
}

/// Refuses remote paths that would reach the server with another name, before connecting.
pub(crate) fn validate_remote_sources(remotes: &[PathBuf]) -> SshCliResult<()> {
    remotes
        .iter()
        .try_for_each(|remote| remote_str(remote).map(drop))
}

/// Refuses downloads that would replace one another in the local folder.
///
/// The names follow the rules of the server, so call it once connected.
pub(crate) fn ensure_distinct_downloads(remotes: &[PathBuf], windows: bool) -> SshCliResult<()> {
    ensure_distinct_names(remotes.iter().filter_map(|remote| {
        // A Windows path without a file name is refused later, with its own message.
        remote_basename(remote, windows)
            .or_else(|| (!windows).then(|| FALLBACK_FILE_NAME.to_owned()))
    }))
}

/// Checks, before connecting, that every source is a regular file, that no two share a
/// final name, and that the names and the remote folder can be sent as they are.
pub(crate) async fn validate_upload(sources: &[PathBuf], remote_dir: &Path) -> anyhow::Result<()> {
    remote_str(remote_dir)?;
    for local in sources {
        let meta = tokio::fs::metadata(local).await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                SshCliError::FileNotFound(local.display().to_string())
            } else {
                SshCliError::Io(e)
            }
        })?;
        if meta.is_dir() {
            return Err(SshCliError::InvalidArgument(
                crate::constants::SCP_UPLOAD_FILE_ONLY_MSG.to_string(),
            )
            .into());
        }
        if !meta.is_file() {
            return Err(SshCliError::FileNotFound(local.display().to_string()).into());
        }
    }
    let names: Vec<&str> = sources
        .iter()
        .map(|local| scp_file_name(local, false))
        .collect::<SshCliResult<_>>()?;
    ensure_distinct_names(names)?;
    Ok(())
}

/// G-PAR-37 + G-PAR-47: single-host multi-file upload — **one** SSH session, serial transfers.
pub(crate) async fn run_scp_multi_file_upload(
    vps_name: &str,
    sources: Vec<PathBuf>,
    remote_dir: &Path,
    config_override: Option<PathBuf>,
    opts: ScpOptions,
) -> anyhow::Result<()> {
    validate_upload(&sources, remote_dir).await?;
    let mut record = vps::find_by_name(config_override.as_deref(), vps_name)?
        .ok_or_else(|| SshCliError::VpsNotFound(vps_name.to_string()))?;
    apply_scp_options(&mut record, &opts);
    let path = vps::resolve_config_path(config_override.as_deref())?;
    let replace = opts.replace_host_key;
    let json = opts.json;
    let limit = crate::concurrency::effective_limit();

    tracing::info!(
        files = sources.len(),
        vps = %vps_name,
        session_reuse = true,
        "multi-file scp upload (one session)"
    );

    let client = connect_host(&record, &path, replace).await?;
    // G-PAR-47 / G-O4: session reuse; optional parallel channels via scp_file_concurrency.
    let host_results =
        multi_file_upload_on_session(client.as_ref(), &sources, remote_dir, None).await;
    let _ = client.disconnect().await;
    finish_scp_results("upload", host_results, limit, json)
}

/// Multi-file upload on one session (G-PAR-47 serial default; G-O4 parallel windows).
///
/// `name_prefix`: when `Some(host)`, result `name` is `host:path` (multi-host batch).
pub(crate) async fn multi_file_upload_on_session(
    client: &dyn SshClientTrait,
    sources: &[PathBuf],
    remote_dir: &Path,
    name_prefix: Option<&str>,
) -> Vec<HostScpResult> {
    let window = crate::concurrency::scp_file_concurrency().max(1);
    if window > 1 && sources.len() > 1 {
        tracing::debug!(
            window,
            files = sources.len(),
            "scp multi-file parallel window"
        );
    }
    let mut host_results = Vec::with_capacity(sources.len());
    // Process in windows of `window` concurrent uploads (same session, &self channels).
    let mut i = 0;
    while i < sources.len() {
        // G5: never return a short vector — fill cancelled remainder so
        // `results.len() == sources.len()` always holds.
        if crate::signals::should_stop() {
            push_cancelled_upload_remainder(&mut host_results, &sources[i..], name_prefix);
            break;
        }
        let end = (i + window).min(sources.len());
        let slice = &sources[i..end];
        if slice.is_empty() {
            break;
        }
        if slice.len() == 1 {
            host_results.push(upload_one(client, &slice[0], remote_dir, name_prefix).await);
        } else {
            // B8: the whole window runs concurrently, honouring the requested value.
            let futures = slice
                .iter()
                .map(|local| {
                    Box::pin(upload_one(client, local, remote_dir, name_prefix))
                        as Pin<Box<dyn Future<Output = HostScpResult> + Send>>
                })
                .collect();
            host_results.extend(join_window(futures).await);
        }
        i = end;
    }
    debug_assert_eq!(host_results.len(), sources.len());
    host_results
}

/// G5/G17: explicit cancelled rows for every unprocessed source (cardinal equality).
fn push_cancelled_upload_remainder(
    out: &mut Vec<HostScpResult>,
    remaining: &[PathBuf],
    name_prefix: Option<&str>,
) {
    for local in remaining {
        let label = match name_prefix {
            Some(h) => format!("{h}:{}", local.display()),
            None => local.display().to_string(),
        };
        out.push(cancelled_host_scp(label, Some(local.display().to_string())));
    }
}

/// Shared cancelled batch row (G5/G17 — machine-readable cancel, not a short vec).
pub(crate) fn cancelled_host_scp(name: String, local: Option<String>) -> HostScpResult {
    HostScpResult::failed(name, local, &SshCliError::Cancelled)
}

async fn upload_one(
    client: &dyn SshClientTrait,
    local: &Path,
    remote_dir: &Path,
    name_prefix: Option<&str>,
) -> HostScpResult {
    let label = match name_prefix {
        Some(h) => format!("{h}:{}", local.display()),
        None => local.display().to_string(),
    };
    if crate::signals::should_stop() {
        return cancelled_host_scp(label, Some(local.display().to_string()));
    }
    HostScpResult::from_transfer(label, local, client.upload_into(local, remote_dir).await)
}

/// G-PAR-37 + G-PAR-47: single-host multi-file download — **one** SSH session.
pub(crate) async fn run_scp_multi_file_download(
    vps_name: &str,
    remotes: Vec<PathBuf>,
    local_dir: &Path,
    config_override: Option<PathBuf>,
    opts: ScpOptions,
) -> anyhow::Result<()> {
    validate_remote_sources(&remotes)?;
    // Destination must be a directory (or non-existent path we treat as dir name).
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

    let mut record = vps::find_by_name(config_override.as_deref(), vps_name)?
        .ok_or_else(|| SshCliError::VpsNotFound(vps_name.to_string()))?;
    apply_scp_options(&mut record, &opts);
    let path = vps::resolve_config_path(config_override.as_deref())?;
    let replace = opts.replace_host_key;
    let json = opts.json;
    let limit = crate::concurrency::effective_limit();

    tracing::info!(
        files = remotes.len(),
        vps = %vps_name,
        session_reuse = true,
        "multi-file scp download (one session)"
    );

    let client = connect_host(&record, &path, replace).await?;
    if let Err(e) = ensure_distinct_downloads(&remotes, client.is_windows_server()) {
        let _ = client.disconnect().await;
        return Err(e.into());
    }
    let host_results =
        multi_file_download_on_session(client.as_ref(), &remotes, local_dir, None).await;
    let _ = client.disconnect().await;
    finish_scp_results("download", host_results, limit, json)
}

/// Downloads one file into `local_dir`, under its remote name.
async fn download_one(
    client: &dyn SshClientTrait,
    remote: &Path,
    local_dir: &Path,
    label: String,
) -> HostScpResult {
    let windows = client.is_windows_server();
    match local_download_path(local_dir, remote, windows, FALLBACK_FILE_NAME) {
        Ok(local) => {
            HostScpResult::from_transfer(label, &local, client.download(remote, &local).await)
        }
        Err(e) => HostScpResult::failed(label, None, &e),
    }
}

/// Serial multi-file download on an already-open session (G-PAR-47 testable).
pub(crate) async fn multi_file_download_on_session(
    client: &dyn SshClientTrait,
    remotes: &[PathBuf],
    local_dir: &Path,
    name_prefix: Option<&str>,
) -> Vec<HostScpResult> {
    let mut host_results = Vec::with_capacity(remotes.len());
    for (idx, remote) in remotes.iter().enumerate() {
        let label = match name_prefix {
            Some(h) => format!("{h}:{}", remote.display()),
            None => remote.display().to_string(),
        };
        // G5/G17: fill every remaining remote as cancelled; never shorten the vec.
        if crate::signals::should_stop() {
            host_results.push(cancelled_host_scp(label, None));
            for remote in &remotes[idx + 1..] {
                let lab = match name_prefix {
                    Some(h) => format!("{h}:{}", remote.display()),
                    None => remote.display().to_string(),
                };
                host_results.push(cancelled_host_scp(lab, None));
            }
            break;
        }
        host_results.push(download_one(client, remote, local_dir, label).await);
    }
    debug_assert_eq!(host_results.len(), remotes.len());
    host_results
}

/// B4: row of a host the fan-out never admitted (`--fail-fast` or a signal).
///
/// A signal outranks `--fail-fast`: whoever sent it does not want a repetition.
fn not_attempted_host_scp(name: String) -> HostScpResult {
    let verdict = if crate::signals::should_stop() {
        HostVerdict::CANCELLED
    } else {
        HostVerdict::NOT_ATTEMPTED
    };
    HostScpResult {
        error: Some(crate::i18n::host_phrase(
            "not attempted (fan-out admission stopped)",
            crate::i18n::Message::HostNotAttempted,
        )),
        verdict: Some(verdict),
        ..cancelled_host_scp(name, None)
    }
}

/// Batch op labels for [`crate::errors::finish_batch`] (needs `&'static str`).
fn scp_op(direction: &str, upload: &'static str, download: &'static str) -> &'static str {
    if direction == "upload" {
        upload
    } else {
        download
    }
}

pub(crate) fn finish_scp_results(
    direction: &'static str,
    host_results: Vec<HostScpResult>,
    limit: usize,
    json: bool,
) -> anyhow::Result<()> {
    let failures = host_results.iter().filter(|h| !h.ok).count();
    let total = host_results.len();
    output::print_scp_batch(
        direction,
        &host_results,
        limit,
        json,
        // Single host, many files: the caller typed the name.
        crate::json_wire::TargetSource::Argv,
    )?;
    crate::errors::finish_batch(
        failures,
        total,
        scp_op(
            direction,
            "multi-file scp upload",
            "multi-file scp download",
        ),
    )?;
    Ok(())
}

/// Places fan-out outcomes back on their requested host slot, in `names` order.
///
/// B4: the fan-out returns nothing for indices it never admitted, so the caller
/// must reconstruct them from the requested host list; `missing` builds the row.
/// `cancelled` builds the row of a task that a second signal aborted.
fn slot_by_host<R>(
    results: Vec<crate::concurrency::IndexedResult<R>>,
    names: &[String],
    cancelled: impl Fn(String) -> R,
    missing: impl Fn(String) -> R,
) -> Vec<R> {
    let mut slots: Vec<Option<R>> = (0..names.len()).map(|_| None).collect();
    // Out-of-range indices cannot happen, but appending beats dropping a real row.
    let mut surplus: Vec<R> = Vec::new();

    for r in results {
        let row = match r.outcome {
            Ok(value) => value,
            Err(e) if e.is_panic() => std::panic::resume_unwind(e.into_panic()),
            Err(_) => cancelled(
                names
                    .get(r.index)
                    .cloned()
                    .unwrap_or_else(|| format!("task-{}", r.index)),
            ),
        };
        match slots.get_mut(r.index) {
            Some(slot) => *slot = Some(row),
            None => surplus.push(row),
        }
    }

    let mut out = Vec::with_capacity(slots.len().saturating_add(surplus.len()));
    for (i, slot) in slots.into_iter().enumerate() {
        out.push(match slot {
            Some(row) => row,
            None => missing(names[i].clone()),
        });
    }
    out.extend(surplus);
    out
}

/// Flattens the fan-out of one `Vec<HostScpResult>` per host (G-PAR-48).
pub(crate) fn finish_scp_nested_batch(
    direction: &'static str,
    results: Vec<crate::concurrency::IndexedResult<Vec<HostScpResult>>>,
    names: &[String],
    limit: usize,
    json: bool,
) -> anyhow::Result<()> {
    let per_host = slot_by_host(
        results,
        names,
        |name| vec![cancelled_host_scp(name, None)],
        |name| vec![not_attempted_host_scp(name)],
    );
    let host_results: Vec<HostScpResult> = per_host.into_iter().flatten().collect();
    let failures = host_results.iter().filter(|h| !h.ok).count();
    let total = host_results.len();
    output::print_scp_batch(
        direction,
        &host_results,
        limit,
        json,
        crate::json_wire::TargetSource::Selector,
    )?;
    crate::errors::finish_batch(
        failures,
        total,
        scp_op(
            direction,
            "multi-host multi-file scp upload",
            "multi-host multi-file scp download",
        ),
    )?;
    Ok(())
}

pub(crate) fn finish_scp_batch(
    direction: &'static str,
    results: Vec<crate::concurrency::IndexedResult<HostScpResult>>,
    names: &[String],
    limit: usize,
    json: bool,
) -> anyhow::Result<()> {
    let host_results = slot_by_host(
        results,
        names,
        |name| cancelled_host_scp(name, None),
        not_attempted_host_scp,
    );
    let failures = host_results.iter().filter(|h| !h.ok).count();
    let total = host_results.len();
    output::print_scp_batch(
        direction,
        &host_results,
        limit,
        json,
        crate::json_wire::TargetSource::Selector,
    )?;
    crate::errors::finish_batch(
        failures,
        total,
        scp_op(
            direction,
            "multi-host scp upload",
            "multi-host scp download",
        ),
    )?;
    Ok(())
}
