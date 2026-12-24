// SPDX-License-Identifier: MIT OR Apache-2.0
// Shared by the SCP and SFTP uploads.
#![forbid(unsafe_code)]
//! What a local file announced against what it gave while it was sent.

use crate::errors::{SshCliError, SshCliResult};
use std::path::Path;

/// Opens a regular file and describes the open one.
///
/// The size its path shows may be old, as on a network disk. The caller refuses what is
/// not a regular file before this call, because opening a FIFO waits for a writer.
///
/// # Errors
/// [`SshCliError::Io`] when it cannot be opened, and [`SshCliError::InvalidArgument`]
/// when something else took its place.
pub(crate) async fn open_regular(
    local: &Path,
) -> SshCliResult<(tokio::fs::File, std::fs::Metadata)> {
    let file = tokio::fs::File::open(local).await?;
    let meta = file.metadata().await?;
    if meta.is_file() {
        return Ok((file, meta));
    }
    Err(SshCliError::InvalidArgument(format!(
        "{} is no longer a regular file",
        local.display()
    )))
}

/// Whether the open file has a size by now. One under `/proc` never does.
///
/// # Errors
/// [`SshCliError::Io`] when the system does not describe the file.
pub(crate) async fn has_size(file: &tokio::fs::File) -> SshCliResult<bool> {
    Ok(file.metadata().await?.len() > 0)
}

/// Checks that a local file gave all it announced in `before`, when its upload began.
///
/// # Errors
/// [`SshCliError::ChannelFailed`] when the file changed, so a repetition may work, and
/// [`SshCliError::Io`] when it did not: a file under `/sys` never tells its size.
pub(crate) async fn check_local_read(
    file: &tokio::fs::File,
    local: &Path,
    before: &std::fs::Metadata,
    read: u64,
) -> SshCliResult<()> {
    let Err(changed) = verify_local_read(local, before.len(), read) else {
        return Ok(());
    };
    let is_same = file.metadata().await.is_ok_and(|now| {
        now.len() == before.len() && now.modified().ok() == before.modified().ok()
    });
    if !is_same {
        return Err(changed);
    }
    Err(SshCliError::Io(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        format!(
            "{} announces {} bytes and gave {read}; copy it and send the copy",
            local.display(),
            before.len()
        ),
    )))
}

/// Fails when a local file gave fewer bytes than announced.
///
/// Sending fewer in silence turns a truncation into a success. More is fine: a file under
/// `/proc` announces 0.
///
/// # Errors
/// [`SshCliError::ChannelFailed`] when `read` is below `announced`.
fn verify_local_read(local: &Path, announced: u64, read: u64) -> SshCliResult<()> {
    if read >= announced {
        return Ok(());
    }
    Err(SshCliError::channel_msg(format!(
        "local file changed during the upload of {}: announced {announced} bytes, read {read}",
        local.display()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B2: SCP verified byte counts in both directions while SFTP verified in
    /// neither, so a truncated transfer reported `ok` with a plausible `bytes`
    /// field — the loop counted what it *wrote*, never what survived.
    #[test]
    fn upload_rejects_a_file_that_shrank_mid_read() {
        let err = verify_local_read(Path::new("/tmp/x"), 4096, 1024)
            .expect_err("a short read must not report success");
        let text = err.to_string();
        assert!(text.contains("4096"), "{text}");
        assert!(text.contains("1024"), "{text}");
    }

    #[test]
    fn upload_accepts_an_exact_read() {
        assert!(verify_local_read(Path::new("/tmp/x"), 4096, 4096).is_ok());
    }

    #[test]
    fn upload_accepts_an_empty_file() {
        // Zero-length uploads are legitimate; treating 0 as "nothing happened"
        // would fail every empty-file transfer.
        assert!(verify_local_read(Path::new("/tmp/x"), 0, 0).is_ok());
    }
}
