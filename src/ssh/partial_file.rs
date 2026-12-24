// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Temporary name and lifetime of a file that is still being transferred.
//!
//! Downloads by `scp` and by `sftp` share [`PartialGuard`]. An `sftp` upload uses only the
//! name, because its temporary file sits on the server.

#[cfg(unix)]
use crate::constants::SECRET_FILE_MODE_UNIX;
use crate::errors::{SshCliError, SshCliResult};
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

/// End of the name of every unfinished file (SCP-022).
const SCP_PARTIAL_SUFFIX: &str = ".ssh-cli.partial";

/// Name of a file that is still being written, on this machine or on the server.
///
/// Random, so nobody can place a file or a link under it beforehand. The final name is
/// left out: with it, a name near the 255-byte limit of most filesystems would not fit.
pub(crate) fn partial_file_name() -> String {
    format!("{}{SCP_PARTIAL_SUFFIX}", uuid::Uuid::new_v4().simple())
}

/// Next partial name for a download to `local`, different on every call.
///
/// It sits in the folder of `local`, so the rename never crosses a filesystem.
fn partial_download_path(local: &Path) -> PathBuf {
    local.with_file_name(partial_file_name())
}

/// Partial file of one download, removed on drop (G-SFTP-R04).
///
/// Drop covers what an error branch cannot: a deadline, a stop signal or an aborted
/// task, which discard the download midway. The path is empty once there is nothing left
/// to remove.
pub(crate) struct PartialGuard(PathBuf);

impl PartialGuard {
    /// Creates the partial file of a download to `local`.
    ///
    /// `restricted` keeps it closed to other users until
    /// [`apply_local_mode`](super::scp_wire::apply_local_mode) gives it the final permission.
    /// Without one to give, it is born with the system default. File and guard are born in
    /// the blocking task: if the caller is dropped while it runs, its result is dropped too
    /// and the file goes away.
    pub(crate) async fn create(
        local: &Path,
        restricted: bool,
    ) -> SshCliResult<(Self, tokio::fs::File)> {
        let partial = partial_download_path(local);
        let (guard, file) = tokio::task::spawn_blocking(move || {
            let file = partial_options(restricted).open(&partial)?;
            Ok::<_, std::io::Error>((Self(partial), file))
        })
        .await
        .map_err(|e| SshCliError::Io(std::io::Error::other(e)))??;
        Ok((guard, tokio::fs::File::from_std(file)))
    }

    /// Gives the finished download its final name.
    ///
    /// In a folder this run created (`folder_is_new`), a file already there came from this
    /// same run: two remote names that this filesystem treats as one.
    ///
    /// # Errors
    /// [`SshCliError::InvalidArgument`] on that collision and [`SshCliError::Io`] when the
    /// rename fails.
    pub(crate) async fn rename_to(self, local: &Path, folder_is_new: bool) -> SshCliResult<()> {
        let mut guard = self;
        let local = local.to_path_buf();
        tokio::task::spawn_blocking(move || {
            let guard = &mut guard;
            if folder_is_new && std::fs::symlink_metadata(&local).is_ok() {
                return Err(SshCliError::InvalidArgument(format!(
                    "two remote files would be written as the same local file: {}",
                    local.display()
                )));
            }
            std::fs::rename(&guard.0, &local)?;
            guard.0 = PathBuf::new();
            Ok(())
        })
        .await
        .map_err(|e| SshCliError::Io(std::io::Error::other(e)))?
    }
}

impl Drop for PartialGuard {
    fn drop(&mut self) {
        if self.0.as_os_str().is_empty() {
            return;
        }
        match std::fs::remove_file(&self.0) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                let path = std::path::absolute(&self.0).unwrap_or_else(|_| self.0.clone());
                // An error, because a warning is hidden unless `-v` is given.
                tracing::error!(err = %e, path = %path.display(), "temporary download file remains");
            }
            _ => {}
        }
    }
}

#[cfg(unix)]
fn partial_options(restricted: bool) -> OpenOptions {
    use std::os::unix::fs::OpenOptionsExt;

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    if restricted {
        options.mode(SECRET_FILE_MODE_UNIX);
    }
    options
}

#[cfg(not(unix))]
fn partial_options(_restricted: bool) -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_download_path_suffix() {
        let p = partial_download_path(Path::new("/tmp/out.bin"));
        assert!(p.to_string_lossy().ends_with(SCP_PARTIAL_SUFFIX));
        assert_eq!(p.parent(), Some(Path::new("/tmp")));
    }
}
