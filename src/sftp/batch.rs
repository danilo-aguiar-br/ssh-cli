// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SFTP-08: multi-host SFTP fan-out (map_bounded_with; 1 session per host).
#![forbid(unsafe_code)]
//! Multi-file and multi-host SFTP transfers.

use super::{connect_record, SftpOptions};
use crate::constants::SFTP_FALLBACK_BASENAME;
use crate::errors::{HostVerdict, SshCliError, SshCliResult};
use crate::output;
use crate::ssh::client::{SshClient, TransferResult};
use crate::ssh::sftp_path::{
    ensure_distinct_names, host_path_component, join_remote, local_download_path, utf8_entry_name,
    validate_entry_name,
};
use crate::ssh::sftp_session::{close_sftp, download_file, elapsed_ms, under_timeout};
use crate::ssh::sftp_upload::Uploads;
use crate::vps;
use std::ffi::OsStr;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// Per-host SFTP transfer result (batch JSON).
#[derive(Debug, Clone)]
pub struct HostSftpResult {
    /// VPS name (or host:path label).
    pub name: String,
    /// Success flag.
    pub ok: bool,
    /// Bytes when ok.
    pub bytes: Option<u64>,
    /// Duration when measured.
    pub duration_ms: Option<u64>,
    /// Local path.
    pub local: Option<String>,
    /// Error detail.
    pub error: Option<String>,
    /// Code and repeatability of the failure; `None` when `ok`.
    pub verdict: Option<HostVerdict>,
    /// Entries left out of the copy when ok.
    pub skipped: Option<u64>,
}

impl HostSftpResult {
    fn new(name: String, local: Option<String>, outcome: SshCliResult<TransferResult>) -> Self {
        match outcome {
            Ok(done) => Self {
                name,
                ok: true,
                bytes: Some(done.bytes_transferred),
                duration_ms: Some(done.duration_ms),
                local,
                error: None,
                verdict: None,
                skipped: Some(done.skipped),
            },
            Err(e) => Self::failed(name, local, &e),
        }
    }

    fn failed(name: String, local: Option<String>, err: &SshCliError) -> Self {
        Self {
            name,
            ok: false,
            bytes: None,
            duration_ms: None,
            local,
            error: Some(crate::i18n::host_error_text(err)),
            verdict: Some(HostVerdict::of(err)),
            skipped: None,
        }
    }

    /// B4: a host that the fan-out never admitted produces no result at all. Emitting
    /// nothing for it would silently shrink the batch and make "3/3 ok" mean "3 of the 5
    /// you asked for". Every requested host gets a row.
    fn never_started(name: String) -> Self {
        // A signal also stops admission, and it wins over `--fail-fast`: whoever sent it
        // does not want a repetition.
        if crate::signals::should_stop() {
            return Self::failed(name, None, &SshCliError::Cancelled);
        }
        Self {
            error: Some(crate::i18n::host_phrase(
                HOST_NOT_ATTEMPTED,
                crate::i18n::Message::HostNotAttempted,
            )),
            verdict: Some(HostVerdict::NOT_ATTEMPTED),
            ..Self::failed(name, None, &SshCliError::Cancelled)
        }
    }
}

const HOST_NOT_ATTEMPTED: &str = "not attempted (fan-out admission stopped)";

/// Batch op label for [`crate::errors::finish_batch`] (needs `&'static str`).
fn sftp_batch_op(direction: &str) -> &'static str {
    if direction == "upload" {
        "multi-host sftp upload"
    } else {
        "multi-host sftp download"
    }
}

/// Collapses fan-out outcomes into one row per **requested** host, in `names` order.
///
/// `names` is the host list handed to the fan-out, so index `i` of a result maps
/// back to `names[i]`.
fn finish_batch(
    direction: &'static str,
    results: Vec<crate::concurrency::IndexedResult<HostSftpResult>>,
    names: &[String],
    limit: usize,
    json: bool,
) -> anyhow::Result<()> {
    let mut slots: Vec<Option<HostSftpResult>> = (0..names.len()).map(|_| None).collect();
    // Indices outside `names` cannot happen, but dropping a row would be worse than
    // appending one, so keep any surplus instead of discarding it.
    let mut surplus: Vec<HostSftpResult> = Vec::new();

    for r in results {
        let row = match r.outcome {
            Ok(h) => h,
            Err(e) if e.is_panic() => std::panic::resume_unwind(e.into_panic()),
            // Not a panic, so a second signal aborted the task.
            Err(_) => {
                let name = names.get(r.index).cloned();
                HostSftpResult::failed(
                    name.unwrap_or_else(|| format!("task-{}", r.index)),
                    None,
                    &SshCliError::Cancelled,
                )
            }
        };
        match slots.get_mut(r.index) {
            Some(slot) => *slot = Some(row),
            None => surplus.push(row),
        }
    }

    let mut host_results: Vec<HostSftpResult> = slots
        .into_iter()
        .zip(names)
        .map(|(slot, name)| slot.unwrap_or_else(|| HostSftpResult::never_started(name.clone())))
        .collect();
    host_results.extend(surplus);

    let failures = host_results.iter().filter(|h| !h.ok).count();
    let total = host_results.len();
    output::print_sftp_batch(direction, &host_results, limit, json)?;
    crate::errors::finish_batch(failures, total, sftp_batch_op(direction))?;
    Ok(())
}

/// Runs one transfer per selected host and reports one row for each.
///
/// `local_label` names the local side of a host in its row. `transfer` receives the
/// connected client and the host name; the connection is closed here.
async fn run_fleet<L, W, Fut>(
    direction: &'static str,
    selection: &vps::HostSelection,
    config_override: Option<PathBuf>,
    opts: SftpOptions,
    local_label: L,
    transfer: W,
) -> anyhow::Result<()>
where
    L: Fn(&str) -> Option<String> + Send + Sync + 'static,
    W: Fn(Arc<SshClient>, String) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = SshCliResult<TransferResult>> + Send + 'static,
{
    let path = vps::resolve_config_path(config_override.as_deref())?;
    let file = vps::load(&path)?;
    let jobs = vps::resolve_host_jobs(selection, &file)?;
    let names: Vec<String> = jobs.iter().map(|(n, _)| n.clone()).collect();
    let limit = crate::concurrency::effective_limit();
    let json = opts.json;
    let shared = Arc::new((opts, path, transfer));

    let results = crate::concurrency::map_bounded_with(
        jobs,
        limit,
        move |(name, record)| {
            let shared = Arc::clone(&shared);
            let local = local_label(&name);
            async move {
                let (opts, path, transfer) = &*shared;
                let outcome = if crate::signals::should_stop() {
                    Err(SshCliError::Cancelled)
                } else {
                    match connect_record(record, opts, path).await {
                        Ok(client) => {
                            let client = Arc::new(client);
                            let outcome = transfer(Arc::clone(&client), name.clone()).await;
                            let _ = client.disconnect().await;
                            outcome
                        }
                        Err(e) => Err(e),
                    }
                };
                HostSftpResult::new(name, local, outcome)
            }
        },
        |row: &HostSftpResult| !row.ok,
    )
    .await;

    finish_batch(direction, results, &names, limit, json)
}

pub(crate) async fn run_sftp_all_upload(
    selection: &vps::HostSelection,
    local: &Path,
    remote: &str,
    config_override: Option<PathBuf>,
    opts: SftpOptions,
) -> anyhow::Result<()> {
    let recursive = opts.recursive;
    let label = local.display().to_string();
    let paths = Arc::new((local.to_path_buf(), remote.to_owned()));
    run_fleet(
        "upload",
        selection,
        config_override,
        opts,
        move |_| Some(label.clone()),
        move |client, _| {
            let paths = Arc::clone(&paths);
            async move {
                let (local, remote) = &*paths;
                if recursive {
                    client.sftp_upload_tree(local, remote).await
                } else {
                    client.sftp_upload(local, remote).await
                }
            }
        },
    )
    .await
}

/// Local destination of one host, so that two hosts never write the same path.
fn local_for_host(base: &Path, name: &str, recursive: bool) -> PathBuf {
    let name = host_path_component(name);
    if recursive || base.is_dir() {
        return base.join(name);
    }
    let mut file = base
        .file_stem()
        .unwrap_or(OsStr::new("download"))
        .to_os_string();
    file.push(".");
    file.push(name);
    if let Some(ext) = base.extension() {
        file.push(".");
        file.push(ext);
    }
    base.with_file_name(file)
}

pub(crate) async fn run_sftp_all_download(
    selection: &vps::HostSelection,
    remote: &str,
    local: &Path,
    config_override: Option<PathBuf>,
    opts: SftpOptions,
) -> anyhow::Result<()> {
    let recursive = opts.recursive;
    let base = local.to_path_buf();
    let paths = Arc::new((remote.to_owned(), local.to_path_buf()));
    run_fleet(
        "download",
        selection,
        config_override,
        opts,
        move |name| Some(local_for_host(&base, name, recursive).display().to_string()),
        move |client, name| {
            let paths = Arc::clone(&paths);
            async move {
                let (remote, base) = &*paths;
                let local = local_for_host(base, &name, recursive);
                if recursive {
                    client.sftp_download_tree(remote, &local).await
                } else {
                    client.sftp_download(remote, &local).await
                }
            }
        },
    )
    .await
}

pub(crate) async fn run_sftp_multi_host_multi_file_upload(
    selection: &vps::HostSelection,
    sources: Vec<PathBuf>,
    dest_dir: &str,
    config_override: Option<PathBuf>,
    opts: SftpOptions,
) -> anyhow::Result<()> {
    let files = Arc::new(upload_plan(&sources, dest_dir)?);
    run_fleet(
        "upload",
        selection,
        config_override,
        opts,
        |_| None,
        move |client, _| {
            let files = Arc::clone(&files);
            async move { upload_files(&client, &files).await }
        },
    )
    .await
}

pub(crate) async fn run_sftp_multi_host_multi_file_download(
    selection: &vps::HostSelection,
    remotes: Vec<PathBuf>,
    local_dir: &Path,
    config_override: Option<PathBuf>,
    opts: SftpOptions,
) -> anyhow::Result<()> {
    let base = local_dir.to_path_buf();
    let shared = Arc::new((remotes, local_dir.to_path_buf()));
    run_fleet(
        "download",
        selection,
        config_override,
        opts,
        move |name| Some(base.join(host_path_component(name)).display().to_string()),
        move |client, name| {
            let shared = Arc::clone(&shared);
            async move {
                let (remotes, base) = &*shared;
                let local_dir = base.join(host_path_component(&name));
                download_files(&client, remotes, &local_dir).await
            }
        },
    )
    .await
}

/// Remote destination of every local source, checked before anything is sent.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when a name cannot be sent as it is, or when two
/// sources would end up under the same name.
pub(crate) fn upload_plan(
    sources: &[PathBuf],
    dest_dir: &str,
) -> SshCliResult<Vec<(PathBuf, String)>> {
    let mut names = Vec::with_capacity(sources.len());
    for source in sources {
        let name = match source.file_name() {
            Some(name) => utf8_entry_name(name)?,
            None => SFTP_FALLBACK_BASENAME,
        };
        validate_entry_name(name)?;
        names.push(name);
    }
    ensure_distinct_names(&names)?;
    // Remote paths are always `/`-separated: `Path::join` would emit `\` on Windows.
    Ok(sources
        .iter()
        .zip(names)
        .map(|(source, name)| (source.clone(), join_remote(dest_dir, name)))
        .collect())
}

/// Uploads the files of an [`upload_plan`] over one session.
///
/// B10: `--timeout` is a per-operation budget. Wrapping the whole loop made the deadline
/// shrink with every extra file, so a healthy 40-file batch failed while each single file
/// was fast.
pub(crate) async fn upload_files(
    client: &SshClient,
    files: &[(PathBuf, String)],
) -> SshCliResult<TransferResult> {
    let start = Instant::now();
    let timeout_ms = client.timeout_ms();
    let mut uploads = Uploads::new(under_timeout(timeout_ms, client.open_sftp()).await?);
    let mut bytes = 0_u64;
    let mut outcome = Ok(());
    for (local, remote) in files {
        match under_timeout(timeout_ms, uploads.upload_file(local, remote, false)).await {
            Ok(sent) => bytes = bytes.saturating_add(sent.bytes_transferred),
            Err(e) => {
                outcome = Err(e);
                break;
            }
        }
    }
    // B5: never `?` past this point of the loop, or the session and a temporary file stay.
    uploads.finish(outcome).await.map(|()| TransferResult {
        bytes_transferred: bytes,
        duration_ms: elapsed_ms(start),
        ..Default::default()
    })
}

/// Downloads several remote files into `local_dir` over one session, each with its own
/// deadline (B10).
///
/// The names follow the rules of the server, known only after connecting, so this is the
/// earliest point where two equal ones can be refused.
pub(crate) async fn download_files(
    client: &SshClient,
    remotes: &[PathBuf],
    local_dir: &Path,
) -> SshCliResult<TransferResult> {
    let start = Instant::now();
    let windows = client.is_windows_server();
    let mut files = Vec::with_capacity(remotes.len());
    for remote in remotes {
        let local = local_download_path(local_dir, remote, windows, SFTP_FALLBACK_BASENAME)?;
        crate::fs_perm::refuse_special_destination(&local)?;
        files.push((super::remote_str(remote)?, local));
    }
    ensure_distinct_names(files.iter().map(|(_, local)| local.to_string_lossy()))?;
    tokio::fs::create_dir_all(local_dir)
        .await
        .map_err(SshCliError::Io)?;

    let timeout_ms = client.timeout_ms();
    let sftp = under_timeout(timeout_ms, client.open_sftp()).await?;
    let mut bytes = 0_u64;
    let mut outcome = Ok(());
    for (remote, local) in &files {
        match under_timeout(timeout_ms, download_file(&sftp, remote, local, false)).await {
            Ok(got) => bytes = bytes.saturating_add(got.bytes_transferred),
            Err(e) => {
                outcome = Err(e);
                break;
            }
        }
    }
    close_sftp(&sftp).await;
    outcome.map(|()| TransferResult {
        bytes_transferred: bytes,
        duration_ms: elapsed_ms(start),
        ..Default::default()
    })
}
