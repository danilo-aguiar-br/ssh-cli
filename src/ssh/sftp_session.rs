// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SFTP: SFTP v3 client ops via russh-sftp (stream only — no full-file heap).
#![forbid(unsafe_code)]
//! Open the `sftp` subsystem and perform one-shot file/FS operations.
//!
//! # Memory
//!
//! Bulk transfer uses [`tokio::io`] on [`russh_sftp::client::fs::File`] in
//! [`crate::constants::SFTP_IO_CHUNK`] chunks. **Never** call
//! `SftpSession::read` / `SftpSession::write` for bulk (those allocate the whole
//! file — G-SFTP-11).
//!
//! # Symlinks
//!
//! Downloads **do not follow** remote symlinks (fail-safe default G-SFTP-06).
//!
//! Uploads live in [`super::sftp_upload`] and recursive copies in [`super::sftp_tree`].

use super::client::TransferResult;
use super::client_handler::ClientHandler;
use super::partial_file::PartialGuard;
use super::scp_wire::{apply_local_mode, apply_local_times, local_permissions};
use super::sftp_list::{read_dir, EntryCounter};
use super::sftp_path::validate_remote_path;
use super::sftp_types::{SftpListEntry, SftpStat};
use crate::constants::{GROUP_OTHER_MODE_MASK_UNIX, SFTP_IO_CHUNK, SFTP_PERM_MASK, SFTP_SUBSYSTEM};
use crate::errors::{SshCliError, SshCliResult};
pub use crate::net::under_timeout;
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::client::fs::File as RemoteFile;
use russh_sftp::client::{Config, SftpSession};
use russh_sftp::protocol::{FileAttributes, FileMode, StatusCode};
use std::path::Path;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_util::io::InspectReader;

/// One SFTP session, with the connection that carries it.
pub struct Sftp<'a> {
    pub(super) session: SftpSession,
    connection: &'a russh::client::Handle<ClientHandler>,
    /// The server is OpenSSH for Windows: its permissions are not real ones.
    pub(super) windows: bool,
    /// Folder entries that the server sent since [`read_dir`] last reset it.
    pub(super) listed: Arc<AtomicUsize>,
}

impl Sftp<'_> {
    pub(super) fn error(&self, path: &str, e: SftpError) -> SshCliError {
        map_sftp_err(path, e, self.connection.is_closed())
    }

    /// Error of a read, a write or a close of a remote file.
    ///
    /// The crate keeps its own error inside the I/O one. When there is none, the text is
    /// the answer of the server, which is a refusal.
    pub(super) fn io_error(&self, path: &str, e: std::io::Error) -> SshCliError {
        match e.downcast::<SftpError>() {
            Ok(e) => self.error(path, e),
            Err(e) => SshCliError::RemoteRefused(format!("sftp {path}: {e}")),
        }
    }
}

/// Milliseconds since `start`, as reported in every transfer result.
pub fn elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Tells a refusal, which is permanent, from an answer that never came.
///
/// The crate reports a dead channel and a broken protocol with the same variants, so
/// `connection_closed` only picks the words.
fn map_sftp_err(path: &str, e: SftpError, connection_closed: bool) -> SshCliError {
    match e {
        SftpError::Status(st) if st.status_code == StatusCode::NoSuchFile => {
            SshCliError::FileNotFound(path.to_owned())
        }
        SftpError::Timeout => SshCliError::channel_msg(format!("sftp timeout on {path}")),
        SftpError::Status(_) | SftpError::Limited(_) => {
            SshCliError::RemoteRefused(format!("sftp {path}: {e}"))
        }
        _ => {
            let what = if connection_closed {
                "connection lost"
            } else {
                "no valid answer from the server"
            };
            SshCliError::channel_msg(format!("sftp {path}: {what}: {e}"))
        }
    }
}

/// Refuses a remote path that is not a regular file.
///
/// Call it before opening the path: opening a FIFO that nobody else holds blocks the server
/// process, which then outlives the connection. Attributes without a file type are accepted,
/// because the protocol makes the type optional.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] for a folder, a link, a FIFO, a socket or a device.
pub(super) fn refuse_special_remote(remote: &str, meta: &FileAttributes) -> SshCliResult<()> {
    let kind = FileMode::from_bits_truncate(meta.permissions.unwrap_or_default());
    if kind.is_empty() || kind == FileMode::REG {
        return Ok(());
    }
    let what = if kind == FileMode::DIR {
        "a directory"
    } else {
        "not a regular file"
    };
    Err(SshCliError::InvalidArgument(format!(
        "remote path is {what}: {remote}"
    )))
}

/// Removes from a remote path the group and other permissions that its source lacks.
///
/// The ones of the owner stay: without them this same upload, or the next one, could be
/// refused. Returns whether anything changed; an unknown permission changes nothing.
///
/// # Errors
/// The refusal of the server, which leaves the path as it was.
pub(super) async fn close_to_others(
    sftp: &Sftp<'_>,
    remote: &str,
    source: Option<u32>,
    current: Option<u32>,
) -> SshCliResult<bool> {
    let (Some(source), Some(current)) = (source, current) else {
        return Ok(false);
    };
    let extra = current & !source & GROUP_OTHER_MODE_MASK_UNIX;
    if extra == 0 || sftp.windows {
        return Ok(false);
    }
    let mut attrs = FileAttributes::empty();
    attrs.permissions = Some(current & !extra & SFTP_PERM_MASK);
    sftp.session
        .set_metadata(remote.to_owned(), attrs)
        .await
        .map_err(|e| sftp.error(remote, e))?;
    Ok(true)
}

/// Permission bits of a local entry; `None` where the system has no POSIX ones.
///
/// Masks `S_IFMT`: `mode()` carries file-type bits and the protocol wants permissions only.
#[cfg(unix)]
pub(super) fn local_mode(meta: &std::fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    Some(meta.permissions().mode() & SFTP_PERM_MASK)
}

/// Permission bits of a local entry; `None` where the system has no POSIX ones.
#[cfg(not(unix))]
pub(super) fn local_mode(_meta: &std::fs::Metadata) -> Option<u32> {
    None
}

fn kind_from_attrs(attrs: &FileAttributes) -> String {
    let ft = attrs.file_type();
    if ft.is_dir() {
        "dir".into()
    } else if ft.is_symlink() {
        "symlink".into()
    } else if ft.is_file() {
        "file".into()
    } else {
        "other".into()
    }
}

/// Converts product timeout ms into SFTP response timeout seconds (crate default 10).
#[must_use]
pub fn sftp_timeout_secs(timeout_ms: u64) -> u64 {
    timeout_ms.div_ceil(1000).max(1)
}

/// Starts an SFTP session on a `channel` that was just opened over `connection`.
///
/// # Errors
/// Subsystem / SFTP INIT failures, and [`SshCliError::RemoteRefused`] when the server does
/// not offer the subsystem.
pub async fn open_sftp_session(
    connection: &russh::client::Handle<ClientHandler>,
    mut channel: russh::Channel<russh::client::Msg>,
    timeout_ms: u64,
    windows: bool,
) -> SshCliResult<Sftp<'_>> {
    use russh::ChannelMsg;

    channel
        .request_subsystem(true, SFTP_SUBSYSTEM)
        .await
        .map_err(|e| {
            SshCliError::channel_msg(format!("request subsystem {SFTP_SUBSYSTEM}: {e}"))
        })?;
    // The stream below drops the answer to the request, and a refused subsystem would look
    // like a server that never replies.
    loop {
        match channel.wait().await {
            Some(ChannelMsg::Success) => break,
            Some(ChannelMsg::Failure | ChannelMsg::Close) => {
                return Err(SshCliError::RemoteRefused(format!(
                    "the server does not offer the {SFTP_SUBSYSTEM} subsystem"
                )));
            }
            Some(_) => {}
            None => {
                return Err(SshCliError::channel_msg(format!(
                    "connection lost while starting the {SFTP_SUBSYSTEM} subsystem"
                )));
            }
        }
    }
    // The default write limit counts the packet header, so it would split every
    // SFTP_IO_CHUNK in two. The chunk itself already bounds each write.
    let config = Config {
        max_write_packet_len: u32::MAX,
        // Set here because the start of the session already waits for answers, and one second
        // later than the command, so that the deadline of the command is the one that ends
        // the wait and names the error.
        request_timeout_secs: sftp_timeout_secs(timeout_ms).saturating_add(1),
        ..Config::default()
    };
    let listed = Arc::new(AtomicUsize::new(0));
    let mut counter = EntryCounter::new(Arc::clone(&listed));
    let stream = InspectReader::new(channel.into_stream(), move |bytes: &[u8]| {
        counter.feed(bytes);
    });
    let session = SftpSession::new_with_config(stream, config)
        .await
        .map_err(|e| {
            let closed = connection.is_closed();
            if closed || matches!(e, SftpError::Timeout) {
                map_sftp_err("session start", e, closed)
            } else {
                // What the server started does not speak SFTP, and would fail again.
                SshCliError::RemoteRefused(format!("sftp session start: {e}"))
            }
        })?;
    Ok(Sftp {
        session,
        connection,
        windows,
        listed,
    })
}

/// Best-effort close (errors logged, not fatal to the transfer result).
pub async fn close_sftp(sftp: &Sftp<'_>) {
    if let Err(e) = sftp.session.close().await {
        tracing::debug!(err = %e, "sftp close failed");
    }
}

/// Fails when a download received fewer bytes than the server announced.
///
/// More is fine: the files under `/proc` announce 0, and some servers announce less than
/// they deliver. A file that grew is cut at the announced size before this check.
/// A server that omits `size` from its `stat` cannot be checked, and that case is
/// accepted rather than turned into a false failure — asserting on an attribute
/// the protocol makes optional would break valid servers to catch nothing.
///
/// # Errors
/// [`SshCliError::ChannelFailed`] when `received` is below a declared size.
fn verify_received(remote: &str, announced: Option<u64>, received: u64) -> SshCliResult<()> {
    match announced {
        Some(size) if received < size => Err(SshCliError::channel_msg(format!(
            "truncated SFTP download: {remote} announced {size} bytes, received {received}"
        ))),
        _ => Ok(()),
    }
}

/// Asks the size of the open file again after a byte beyond `announced`.
///
/// Tells a file still being written from a server that announces less than it delivers.
/// No answer counts as not grown, so nothing is cut on a guess.
async fn has_grown(file: &RemoteFile, remote: &str, announced: u64) -> bool {
    match file.metadata().await {
        Ok(now) => now.size.is_some_and(|size| size > announced),
        Err(e) => {
            tracing::debug!(err = %e, remote, "sftp: no second size for the open file");
            false
        }
    }
}

/// Streams a remote regular file to a local path (partial + atomic rename).
///
/// A file that grows meanwhile is cut at the size it had when opened, as `scp` does:
/// following a busy log would only end at the deadline.
///
/// A download that stops midway removes the partial file (G-SFTP-R04). The caller checks
/// `local` with [`crate::fs_perm::refuse_special_destination`]. `folder_is_new` says that
/// this run created the local folder, so nothing in it may be replaced.
///
/// # Errors
/// Missing remote, a remote path that is not a regular file, SFTP read, or local I/O
/// failures.
pub async fn download_file(
    sftp: &Sftp<'_>,
    remote: &str,
    local: &Path,
    folder_is_new: bool,
) -> SshCliResult<TransferResult> {
    validate_remote_path(remote)?;
    let start = Instant::now();

    // Symlink no-follow: refuse when the path itself is a symlink.
    let listed = sftp
        .session
        .symlink_metadata(remote.to_owned())
        .await
        .map_err(|e| sftp.error(remote, e))?;
    if listed.file_type().is_symlink() {
        return Err(SshCliError::InvalidArgument(format!(
            "sftp download refuses remote symlink (no-follow): {remote}"
        )));
    }
    if listed.file_type().is_dir() {
        return Err(SshCliError::InvalidArgument(
            "sftp download of a directory requires --recursive".into(),
        ));
    }
    refuse_special_remote(remote, &listed)?;

    let mut remote_file = sftp
        .session
        .open(remote.to_owned())
        .await
        .map_err(|e| sftp.error(remote, e))?;
    // The path may lead to another file by now, or to the same one with a new size.
    let meta = match remote_file.metadata().await {
        Ok(opened) => {
            refuse_special_remote(remote, &opened)?;
            opened
        }
        Err(e) => {
            tracing::debug!(err = %e, remote, "sftp: no attributes for the open file");
            listed
        }
    };

    if let Some(parent) = local.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(SshCliError::Io)?;
        }
    }

    let permissions = local_permissions(local, meta.permissions, sftp.windows).await?;
    let (partial, mut partial_file) = PartialGuard::create(local, permissions.is_some()).await?;

    let mut buf = vec![0_u8; SFTP_IO_CHUNK];
    let mut bytes = 0_u64;
    // `None` once only the end of the file can stop the copy.
    let mut announced = meta.size;
    loop {
        let mut n = remote_file
            .read(&mut buf)
            .await
            .map_err(|e| sftp.io_error(remote, e))?;
        if n == 0 {
            break;
        }
        let mut cut = false;
        if let Some(size) = announced.filter(|size| bytes.saturating_add(n as u64) > *size) {
            announced = None;
            cut = has_grown(&remote_file, remote, size).await;
            if cut {
                n = usize::try_from(size.saturating_sub(bytes)).map_or(n, |room| room.min(n));
            }
        }
        partial_file
            .write_all(&buf[..n])
            .await
            .map_err(SshCliError::Io)?;
        bytes = bytes.saturating_add(n as u64);
        if cut {
            break;
        }
    }
    // B2: verified *before* the atomic rename, so a short read never reaches the
    // final path. Checking after the rename would leave a truncated file in place
    // with an error beside it — the worst of both outcomes, since a retry would
    // then have to distinguish "absent" from "present but wrong".
    verify_received(remote, meta.size, bytes)?;

    partial_file.flush().await.map_err(SshCliError::Io)?;
    let mtime_preserved = match meta.mtime {
        Some(mtime) => {
            let atime = meta.atime.unwrap_or(mtime);
            apply_local_times(&partial_file, mtime.into(), atime.into()).await
        }
        None => true,
    };
    // G18: set on the partial and never silent, so the final name never has a wrong mode.
    apply_local_mode(&partial_file, permissions).await?;
    // Durability barrier before atomic rename (parity with SCP G9).
    partial_file.sync_all().await.map_err(SshCliError::Io)?;
    drop(partial_file);
    partial.rename_to(local, folder_is_new).await?;

    Ok(TransferResult {
        bytes_transferred: bytes,
        duration_ms: elapsed_ms(start),
        mtime_preserved,
        ..Default::default()
    })
}

/// Lists a remote directory (non-recursive).
pub async fn list_dir(sftp: &Sftp<'_>, remote: &str) -> SshCliResult<Vec<SftpListEntry>> {
    validate_remote_path(remote)?;
    let entries = read_dir(sftp, remote, "ls").await?;
    Ok(entries
        .map(|entry| {
            let meta = entry.metadata();
            SftpListEntry {
                name: entry.file_name(),
                path: entry.path(),
                kind: kind_from_attrs(&meta),
                size: meta.size,
                mode: meta.permissions,
            }
        })
        .collect())
}

/// Creates a remote directory.
pub async fn mkdir(sftp: &Sftp<'_>, remote: &str) -> SshCliResult<()> {
    validate_remote_path(remote)?;
    sftp.session
        .create_dir(remote.to_owned())
        .await
        .map_err(|e| sftp.error(remote, e))
}

/// Removes an empty remote directory.
pub async fn rmdir(sftp: &Sftp<'_>, remote: &str) -> SshCliResult<()> {
    validate_remote_path(remote)?;
    sftp.session
        .remove_dir(remote.to_owned())
        .await
        .map_err(|e| sftp.error(remote, e))
}

/// Removes a remote file.
pub async fn rm(sftp: &Sftp<'_>, remote: &str) -> SshCliResult<()> {
    validate_remote_path(remote)?;
    sftp.session
        .remove_file(remote.to_owned())
        .await
        .map_err(|e| sftp.error(remote, e))
}

/// Stats a remote path (follows for metadata; reports symlink via `symlink_metadata`).
pub async fn stat(sftp: &Sftp<'_>, remote: &str) -> SshCliResult<SftpStat> {
    validate_remote_path(remote)?;
    let meta = sftp
        .session
        .symlink_metadata(remote.to_owned())
        .await
        .map_err(|e| sftp.error(remote, e))?;
    Ok(SftpStat {
        path: remote.to_owned(),
        kind: kind_from_attrs(&meta),
        size: meta.size,
        mode: meta.permissions,
        mtime: meta.mtime,
    })
}

/// Renames a remote path.
pub async fn rename(sftp: &Sftp<'_>, from: &str, to: &str) -> SshCliResult<()> {
    validate_remote_path(from)?;
    validate_remote_path(to)?;
    sftp.session
        .rename(from.to_owned(), to.to_owned())
        .await
        .map_err(|e| sftp.error(from, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_rejects_a_short_read() {
        let err = verify_received("/srv/db.dump", Some(9_000), 8_192)
            .expect_err("a truncated download must not be renamed into place");
        assert!(err.to_string().contains("9000"), "{err}");
    }

    #[test]
    fn download_accepts_an_exact_read() {
        assert!(verify_received("/srv/db.dump", Some(8_192), 8_192).is_ok());
    }

    #[test]
    fn download_accepts_a_server_that_omits_the_size() {
        // `size` is optional in the SFTP attribute set. Asserting on an attribute
        // the protocol does not require would break valid servers to catch nothing.
        assert!(verify_received("/srv/db.dump", None, 8_192).is_ok());
    }

    #[test]
    fn timeout_secs_ceil() {
        assert_eq!(sftp_timeout_secs(1), 1);
        assert_eq!(sftp_timeout_secs(1000), 1);
        assert_eq!(sftp_timeout_secs(1001), 2);
        assert_eq!(sftp_timeout_secs(30_000), 30);
    }

    /// Tripwire for russh-sftp #89: `dummy()` is a NEW-DIRECTORY template, and it used to
    /// be what `Default` returned. Uploading with it makes the post-CLOSE SETSTAT carry
    /// `size = 0`, truncating every uploaded file while every request still answers
    /// `Status::Ok`. Upload paths MUST build from `empty()`. If a dependency bump ever
    /// changes either invariant, this fails loudly instead of destroying user data.
    #[test]
    fn upstream_dummy_attributes_are_destructive_use_empty() {
        let dummy = FileAttributes::dummy();
        assert_eq!(
            dummy.size,
            Some(0),
            "upstream dummy no longer carries size=0; revisit the upload attrs"
        );
        let neutral = FileAttributes::empty();
        assert!(
            neutral.size.is_none(),
            "empty() must omit size (no truncate)"
        );
        assert!(neutral.uid.is_none(), "empty() must omit uid (no chown)");
        assert!(neutral.gid.is_none(), "empty() must omit gid (no chown)");
    }
}
