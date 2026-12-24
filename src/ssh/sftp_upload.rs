// SPDX-License-Identifier: MIT OR Apache-2.0
// Upload of one file under a temporary name, and the cleanup of what a cut one leaves.
#![forbid(unsafe_code)]
//! SFTP uploads that do not leave half a file under the final name.
//!
//! A destination that does not exist yet is written under a random name in the same folder
//! and renamed once it is complete. An existing one is written in place: replacing it would
//! break its links and lose its owner and access lists, which SFTP v3 cannot copy. A server
//! that forbids the rename or the removal also gets the file in place.

use super::client::TransferResult;
use super::local_read::{check_local_read, has_size, open_regular};
use super::partial_file::partial_file_name;
use super::sftp_path::validate_remote_path;
use super::sftp_session::{
    close_sftp, close_to_others, elapsed_ms, local_mode, refuse_special_remote, Sftp,
};
use crate::constants::{REMOTE_ABORT_GRACE_MS, SFTP_IO_CHUNK, SFTP_PERM_MASK};
use crate::errors::{SshCliError, SshCliResult};
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::client::fs::File as RemoteFile;
use russh_sftp::protocol::{FileAttributes, OpenFlags, StatusCode};
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

/// Local file being sent, and the destination the user knows it by.
struct Source<'a> {
    path: &'a Path,
    remote: &'a str,
    file: tokio::fs::File,
    attrs: FileAttributes,
    /// What the system said about it once it was open.
    meta: std::fs::Metadata,
}

/// What the server says about the destination of an upload.
enum Destination {
    Missing,
    /// Written in place, like a destination that the server refuses to describe. `mode` is
    /// its permission, when known.
    InPlace {
        mode: Option<u32>,
    },
}

/// Uploads over one SFTP session.
///
/// Keep it outside the deadline of the upload and call [`Self::finish`] in every case: only
/// then can an upload cut by the deadline or by Ctrl+C remove its temporary file.
pub struct Uploads<'a> {
    pub(super) sftp: Sftp<'a>,
    /// Temporary file that may exist on the server.
    temporary: Option<String>,
    /// The file under the final name is open, and its content is not whole yet.
    in_place: bool,
    /// Last folder checked, as a path prefix, and whether it accepts a rename.
    folder: Option<(String, bool)>,
}

impl<'a> Uploads<'a> {
    /// Starts with a session that has not uploaded anything.
    pub fn new(sftp: Sftp<'a>) -> Self {
        Self {
            sftp,
            temporary: None,
            in_place: false,
            folder: None,
        }
    }

    /// Streams a local regular file to `remote`.
    ///
    /// `folder_is_new` says that this run created the folder, so whatever is already there
    /// came from this same run and must not be replaced.
    ///
    /// # Errors
    /// Local I/O, missing local file, a destination that is not a regular file, or a
    /// refusal by the server.
    pub async fn upload_file(
        &mut self,
        local: &Path,
        remote: &str,
        folder_is_new: bool,
    ) -> SshCliResult<TransferResult> {
        validate_remote_path(remote)?;
        let start = Instant::now();
        let mut source = open_source(local, remote).await?;

        let destination = if folder_is_new {
            Destination::Missing
        } else {
            self.destination(remote).await?
        };
        let bytes = match destination {
            Destination::Missing => self.create(&mut source).await?,
            Destination::InPlace { mode } => self.overwrite(&mut source, mode).await?,
        };

        Ok(TransferResult {
            bytes_transferred: bytes,
            duration_ms: elapsed_ms(start),
            ..Default::default()
        })
    }

    /// Removes what an unfinished upload left behind, closes the session and hands back the
    /// `result` of the uploads. Its error says so when a file was cut under its final name.
    ///
    /// It has a deadline of its own, because the one of the upload may be over.
    ///
    /// # Errors
    /// The one in `result`.
    pub async fn finish<T>(self, result: SshCliResult<T>) -> SshCliResult<T> {
        if let Some(path) = &self.temporary {
            let grace = Duration::from_millis(REMOTE_ABORT_GRACE_MS);
            let removal = tokio::time::timeout(grace, self.remove_temporary(path));
            if removal.await.is_err() {
                // An error, because a warning is hidden unless `-v` is given.
                tracing::error!(
                    %path,
                    "the server did not confirm the removal of a temporary upload file"
                );
            }
        }
        close_sftp(&self.sftp).await;
        if self.in_place {
            result.map_err(|e| SshCliError::UploadUnfinished(Box::new(e)))
        } else {
            result
        }
    }

    /// Looks at `remote`, refusing anything a plain write must not open.
    ///
    /// A server may forbid one of the two questions, or both. A refusal never counts as a
    /// missing file, and then the write itself reports the real problem, if there is one.
    async fn destination(&self, remote: &str) -> SshCliResult<Destination> {
        let session = &self.sftp.session;
        let listed = match session.symlink_metadata(remote.to_owned()).await {
            Ok(meta) => Some(meta),
            Err(e) if is_missing(&e) => return Ok(Destination::Missing),
            Err(SftpError::Status(_)) => None,
            Err(e) => return Err(self.sftp.error(remote, e)),
        };
        let target = match listed {
            Some(meta) if !meta.file_type().is_symlink() => meta,
            listed => match session.metadata(remote.to_owned()).await {
                Ok(meta) => meta,
                Err(e) if is_missing(&e) && listed.is_none() => return Ok(Destination::Missing),
                // A broken link, whose target the write creates, or a forbidden question.
                Err(SftpError::Status(_)) => return Ok(Destination::InPlace { mode: None }),
                Err(e) => return Err(self.sftp.error(remote, e)),
            },
        };
        refuse_special_remote(remote, &target)?;
        Ok(Destination::InPlace {
            mode: target.permissions,
        })
    }

    /// Sends a file that does not exist on the server yet.
    async fn create(&mut self, source: &mut Source<'_>) -> SshCliResult<u64> {
        let remote = source.remote;
        if self.folder_accepts_rename(remote).await? {
            let temporary = self.temporary_beside(remote);
            match self
                .create_temporary(&temporary, source.attrs.clone())
                .await
            {
                Ok(file) => {
                    let bytes = self.fill(source, file, &temporary).await?;
                    if self.give_final_name(&temporary, source).await? {
                        return Ok(bytes);
                    }
                    source.file.rewind().await.map_err(SshCliError::Io)?;
                }
                // The creation below asks the same again and reports the real reason.
                Err(SftpError::Status(_)) => {}
                Err(e) => return Err(self.sftp.error(remote, e)),
            }
        }
        // Exclusive: a file that appeared since the check is never written over.
        let flags = OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::WRITE;
        let file = self
            .open_in_place(flags, source)
            .await
            .map_err(|e| self.sftp.error(remote, e))?;
        self.fill_in_place(source, file).await
    }

    /// Replaces the content of a remote file, whose permission is `mode`.
    ///
    /// Whoever could read the old content must not read the new one while it arrives, when
    /// the local file does not allow it.
    async fn overwrite(&mut self, source: &mut Source<'_>, mode: Option<u32>) -> SshCliResult<u64> {
        let remote = source.remote;
        let closed = close_to_others(&self.sftp, remote, source.attrs.permissions, mode).await?;
        let flags = OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE;
        let file = match self.open_in_place(flags, source).await {
            Ok(file) => file,
            Err(e) => {
                if closed {
                    // Nothing was written, so the old file gets its permission back.
                    let mut attrs = FileAttributes::empty();
                    attrs.permissions = mode.map(|bits| bits & SFTP_PERM_MASK);
                    let undone = self.sftp.session.set_metadata(remote.to_owned(), attrs);
                    if let Err(e) = undone.await {
                        tracing::error!(err = %e, remote, "remote permission was not restored");
                    }
                }
                return Err(self.sftp.error(remote, e));
            }
        };
        self.fill_in_place(source, file).await
    }

    /// Opens the destination under its final name, where a cut upload stays visible.
    async fn open_in_place(
        &mut self,
        flags: OpenFlags,
        source: &Source<'_>,
    ) -> Result<RemoteFile, SftpError> {
        // Before the request: it creates or empties the file, and a deadline can discard
        // its answer. Only a refusal proves that nothing changed.
        self.in_place = true;
        let opened = self
            .sftp
            .session
            .open_with_flags_and_attributes(source.remote.to_owned(), flags, source.attrs.clone())
            .await;
        self.in_place = !matches!(opened, Err(SftpError::Status(_)));
        opened
    }

    async fn fill_in_place(
        &mut self,
        source: &mut Source<'_>,
        file: RemoteFile,
    ) -> SshCliResult<u64> {
        let sent = self.fill(source, file, source.remote).await?;
        self.in_place = false;
        Ok(sent)
    }

    /// Whether the folder of `remote` accepts what a temporary file needs, asked once per
    /// folder.
    ///
    /// Some servers forbid a rename or a removal, and the refusal would only show up after
    /// the whole content was sent, or leave the temporary file there for good. The question
    /// uses names that do not exist, so it changes nothing.
    async fn folder_accepts_rename(&mut self, remote: &str) -> SshCliResult<bool> {
        let prefix = self.folder_prefix(remote);
        if let Some((known, accepts)) = &self.folder {
            if known == prefix {
                return Ok(*accepts);
            }
        }
        let session = &self.sftp.session;
        let absent = self.temporary_beside(remote);
        let renamed = session
            .rename(absent.clone(), self.temporary_beside(remote))
            .await;
        let removed = session.remove_file(absent).await;
        let mut accepts = true;
        for answer in [renamed, removed] {
            match answer {
                Err(e) if is_missing(&e) => {}
                Ok(()) | Err(SftpError::Status(_)) => accepts = false,
                Err(e) => return Err(self.sftp.error(remote, e)),
            }
        }
        self.folder = Some((prefix.to_owned(), accepts));
        Ok(accepts)
    }

    /// Creates a file that did not exist.
    ///
    /// The name is noted before the request: a deadline can discard the answer after the
    /// server created the file. A refusal means there is nothing to remove.
    async fn create_temporary(
        &mut self,
        name: &str,
        attrs: FileAttributes,
    ) -> Result<RemoteFile, SftpError> {
        self.temporary = Some(name.to_owned());
        let flags = OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::WRITE;
        let opened = self
            .sftp
            .session
            .open_with_flags_and_attributes(name.to_owned(), flags, attrs)
            .await;
        if matches!(opened, Err(SftpError::Status(_))) {
            self.temporary = None;
        }
        opened
    }

    async fn remove_temporary(&self, path: &str) {
        match self.sftp.session.remove_file(path.to_owned()).await {
            Ok(()) => {}
            Err(e) if is_missing(&e) => {}
            // An error, because a warning is hidden unless `-v` is given.
            Err(e) => {
                tracing::error!(err = %e, path, "temporary upload file may remain on the server");
            }
        }
    }

    /// Renames a finished temporary file; `false` when the folder cannot rename after all.
    ///
    /// Some file systems have no rename that refuses to replace a file. The temporary file
    /// is removed then, and the caller writes in place.
    ///
    /// OpenSSH adds the final name first and removes the temporary one after. In a folder
    /// that refuses removals the file is complete all the same, under both names.
    async fn give_final_name(
        &mut self,
        temporary: &str,
        source: &Source<'_>,
    ) -> SshCliResult<bool> {
        let remote = source.remote;
        // The plain rename of SFTP v3 never replaces a file. `posix-rename` would.
        let renamed = self
            .sftp
            .session
            .rename(temporary.to_owned(), remote.to_owned())
            .await;
        match renamed {
            Ok(()) => {
                self.temporary = None;
                return Ok(true);
            }
            Err(SftpError::Status(_)) => {}
            Err(e) => return Err(self.sftp.error(remote, e)),
        }
        let exists = matches!(self.destination(remote).await?, Destination::InPlace { .. });
        if exists && !self.are_one_file(temporary, source).await {
            return Err(SshCliError::RemoteRefused(format!(
                "{remote} appeared on the server during the upload and was left as it is"
            )));
        }
        self.folder = Some((self.folder_prefix(remote).to_owned(), false));
        self.remove_temporary(temporary).await;
        self.temporary = None;
        Ok(exists)
    }

    /// Whether `temporary` and the destination are two names of one file.
    ///
    /// SFTP v3 does not number files. A date given to the first name and seen under the
    /// second one shows it. The date is random, because another upload to the same name may
    /// be asking the same question at this moment.
    async fn are_one_file(&self, temporary: &str, source: &Source<'_>) -> bool {
        let remote = source.remote;
        let session = &self.sftp.session;
        let look = |path: &str| {
            let path = path.to_owned();
            async move { session.symlink_metadata(path).await.ok() }
        };
        let mut dates = FileAttributes::empty();
        dates.mtime = source.attrs.mtime;
        dates.atime = source.attrs.atime;
        if dates.mtime.is_none() {
            // SFTP v3 cannot carry a date before 1970, so the server chose this one.
            let Some(own) = look(temporary).await.filter(|meta| meta.mtime.is_some()) else {
                return false;
            };
            dates.mtime = own.mtime;
            dates.atime = own.atime.or(own.mtime);
        }
        // Kept below 2^31, the last date of a file system with signed 32-bit seconds.
        let mark = Some(uuid::Uuid::new_v4().as_fields().0 >> 1);
        let mut marked = dates.clone();
        marked.mtime = mark;

        let before = look(remote).await.and_then(|meta| meta.mtime);
        if session
            .set_metadata(temporary.to_owned(), marked)
            .await
            .is_err()
        {
            return false;
        }
        let after = look(remote).await.and_then(|meta| meta.mtime);
        if let Err(e) = session.set_metadata(temporary.to_owned(), dates).await {
            tracing::error!(err = %e, remote, "remote date was not restored");
        }
        before != mark && after == mark
    }

    /// Sends the content, then the permission and the dates, and checks what arrived.
    async fn fill(
        &self,
        source: &mut Source<'_>,
        mut file: RemoteFile,
        target: &str,
    ) -> SshCliResult<u64> {
        let remote = source.remote;
        let mut buf = vec![0_u8; SFTP_IO_CHUNK];
        let mut bytes = 0_u64;
        // A log grows while it is sent, so only the announced part goes. A file that
        // announces nothing, like those under `/proc`, goes until it ends.
        let size = source.meta.len();
        let limit = if size == 0 { u64::MAX } else { size };
        let mut content = (&mut source.file).take(limit);
        loop {
            let n = content.read(&mut buf).await.map_err(SshCliError::Io)?;
            if n == 0 {
                break;
            }
            // Empty when the upload began and written since: nothing of it was announced.
            if size == 0 && bytes == 0 && has_size(content.get_ref()).await? {
                break;
            }
            file.write_all(&buf[..n])
                .await
                .map_err(|e| self.sftp.io_error(remote, e))?;
            bytes = bytes.saturating_add(n as u64);
        }
        file.shutdown()
            .await
            .map_err(|e| self.sftp.io_error(remote, e))?;

        // G4: SETSTAT is a mutating op — never discard its Result (was the silent
        // path that made G1 undetectable). Failure aborts the transfer.
        self.sftp
            .session
            .set_metadata(target.to_owned(), source.attrs.clone())
            .await
            .map_err(|e| self.sftp.error(remote, e))?;

        // B2: counting the bytes handed over only proves what the client attempted. A quota
        // or a full disk that the server hides shows up in the size it reports.
        check_local_read(&source.file, source.path, &source.meta, bytes).await?;
        let kept = self
            .sftp
            .session
            .metadata(target.to_owned())
            .await
            .map_err(|e| self.sftp.error(remote, e))?;
        match kept.size {
            Some(size) if size != bytes => Err(SshCliError::channel_msg(format!(
                "truncated SFTP upload: sent {bytes} bytes, server holds {size} for {remote}"
            ))),
            // A server that omits the size cannot be checked, which is not a failure.
            _ => Ok(bytes),
        }
    }

    fn temporary_beside(&self, remote: &str) -> String {
        format!("{}{}", self.folder_prefix(remote), partial_file_name())
    }

    /// `remote` up to and including its last separator; empty when it has none.
    fn folder_prefix<'p>(&self, remote: &'p str) -> &'p str {
        let windows = self.sftp.windows;
        let end = remote
            .rfind(|c| c == '/' || (windows && c == '\\'))
            .map_or(0, |last| last + 1);
        &remote[..end]
    }
}

fn is_missing(e: &SftpError) -> bool {
    matches!(e, SftpError::Status(st) if st.status_code == StatusCode::NoSuchFile)
}

async fn open_source<'a>(path: &'a Path, remote: &'a str) -> SshCliResult<Source<'a>> {
    // symlink_metadata: no-follow (G-SFTP-06).
    let meta = tokio::fs::symlink_metadata(path).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            SshCliError::FileNotFound(path.display().to_string())
        } else {
            SshCliError::Io(e)
        }
    })?;
    if meta.file_type().is_symlink() {
        return Err(SshCliError::InvalidArgument(
            "sftp upload refuses local symlinks (no-follow policy)".into(),
        ));
    }
    if meta.is_dir() {
        return Err(SshCliError::InvalidArgument(
            "sftp upload of a directory requires --recursive".into(),
        ));
    }
    if !meta.is_file() {
        return Err(SshCliError::InvalidArgument(
            "sftp upload only supports regular files (or --recursive for trees)".into(),
        ));
    }
    let (file, meta) = open_regular(path).await?;
    Ok(Source {
        path,
        remote,
        file,
        attrs: upload_file_attrs(&meta),
        meta,
    })
}

/// Builds wire `FileAttributes` for an SFTP upload from local metadata (G1/G3/G12/G19).
///
/// Uses [`FileAttributes::empty`] (neutral) — never [`FileAttributes::dummy`] (directory
/// template with `size: Some(0)` that truncates after CLOSE).
fn upload_file_attrs(meta: &std::fs::Metadata) -> FileAttributes {
    let mut attrs = FileAttributes::empty();
    attrs.permissions = local_mode(meta);
    // SFTP v3 ACMODTIME is atomic: missing atime serializes as 0 (epoch). Always
    // pair atime+mtime; fall back to mtime when local atime is unreadable.
    if let Ok(mtime) = meta.modified() {
        if let Ok(d) = mtime.duration_since(std::time::UNIX_EPOCH) {
            let mtime_secs = u32::try_from(d.as_secs()).unwrap_or(u32::MAX);
            attrs.mtime = Some(mtime_secs);
            attrs.atime = Some(
                meta.accessed()
                    .ok()
                    .and_then(|a| a.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(mtime_secs, |a| {
                        u32::try_from(a.as_secs()).unwrap_or(u32::MAX)
                    }),
            );
        }
    }
    attrs
}
