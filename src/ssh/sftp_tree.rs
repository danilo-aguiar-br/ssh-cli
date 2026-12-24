// SPDX-License-Identifier: MIT OR Apache-2.0
// Recursive SFTP copies: the whole tree is listed and checked before the first write.
#![forbid(unsafe_code)]
//! Recursive uploads and downloads over one SFTP session.
//!
//! The copy follows the list made at the start: an entry that appears later is left out,
//! and one that disappears is an error. Links are never followed below the root of a
//! download, nor anywhere in an upload.

use super::client::TransferResult;
use super::sftp_list::read_dir;
use super::sftp_path::{
    check_depth, ensure_local_under, join_remote, utf8_entry_name, validate_entry_name,
    validate_listed_name, validate_remote_path,
};
use super::sftp_session::{close_to_others, download_file, elapsed_ms, local_mode, Sftp};
use super::sftp_upload::Uploads;
use crate::constants::GROUP_OTHER_MODE_MASK_UNIX;
#[cfg(unix)]
use crate::constants::SECRET_DIR_MODE_UNIX;
use crate::errors::{SshCliError, SshCliResult};
use crate::fs_perm::refuse_special_destination;
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::protocol::{FileAttributes, StatusCode};
use std::fs::DirBuilder;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// One folder of a tree, on both sides, and the files to copy between them.
struct Folder {
    local: PathBuf,
    remote: String,
    /// Position of the folder that holds this one; `None` for the root.
    parent: Option<usize>,
    depth: u32,
    /// Permission of the source folder, when its system has a real one.
    mode: Option<u32>,
    files: Vec<String>,
}

impl Folder {
    fn root(local: &Path, remote: &str) -> Self {
        Self {
            local: local.to_path_buf(),
            remote: remote.to_owned(),
            parent: None,
            depth: 0,
            mode: None,
            files: Vec::new(),
        }
    }

    fn child(&self, name: &str, parent: usize) -> Self {
        Self {
            local: self.local.join(name),
            remote: join_remote(&self.remote, name),
            parent: Some(parent),
            depth: self.depth + 1,
            mode: None,
            files: Vec::new(),
        }
    }
}

/// Every folder, each one after the folder that holds it.
#[derive(Default)]
struct Tree {
    folders: Vec<Folder>,
    /// Links, FIFOs and devices left out.
    skipped: u64,
}

impl Tree {
    fn skip(&mut self, path: impl std::fmt::Display) {
        tracing::debug!(%path, "sftp tree: entry is neither a file nor a folder, skipped");
        self.skipped = self.skipped.saturating_add(1);
    }
}

/// Whether this run created the folder that holds `folder`; `None` for the root.
fn parent_is_new(folder: &Folder, created: &[bool]) -> Option<bool> {
    folder.parent.and_then(|at| created.get(at).copied())
}

/// Recursively uploads a local directory tree (no symlink follow).
///
/// # Errors
/// An unsafe name or a tree too deep before anything is sent, then any failure of a folder
/// or file.
pub async fn upload_tree(
    uploads: &mut Uploads<'_>,
    local_dir: &Path,
    remote_dir: &str,
) -> SshCliResult<TransferResult> {
    validate_remote_path(remote_dir)?;
    let start = Instant::now();
    let tree = list_local(local_dir, remote_dir).await?;

    let mut created = Vec::with_capacity(tree.folders.len());
    let mut bytes = 0_u64;
    for folder in &tree.folders {
        let is_new =
            prepare_remote_dir(&uploads.sftp, folder, parent_is_new(folder, &created)).await?;
        created.push(is_new);
        for name in &folder.files {
            let local = folder.local.join(name);
            let remote = join_remote(&folder.remote, name);
            let sent = uploads.upload_file(&local, &remote, is_new).await?;
            bytes = bytes.saturating_add(sent.bytes_transferred);
        }
    }
    Ok(TransferResult {
        bytes_transferred: bytes,
        duration_ms: elapsed_ms(start),
        skipped: tree.skipped,
        ..Default::default()
    })
}

async fn list_local(local_root: &Path, remote_root: &str) -> SshCliResult<Tree> {
    let mut tree = Tree::default();
    let mut pending = vec![Folder::root(local_root, remote_root)];
    while let Some(mut folder) = pending.pop() {
        check_depth(folder.depth)?;
        folder.mode = local_dir_mode(&folder.local).await?;
        let mut entries = tokio::fs::read_dir(&folder.local)
            .await
            .map_err(SshCliError::Io)?;
        while let Some(entry) = entries.next_entry().await.map_err(SshCliError::Io)? {
            let kind = entry.file_type().await.map_err(SshCliError::Io)?;
            if !kind.is_dir() && !kind.is_file() {
                tree.skip(entry.path().display());
                continue;
            }
            let name = entry.file_name();
            let name = utf8_entry_name(&name)?;
            // G-SFTP-R07: fail-closed on hostile/odd basenames.
            validate_entry_name(name)?;
            if kind.is_dir() {
                pending.push(folder.child(name, tree.folders.len()));
            } else {
                folder.files.push(name.to_owned());
            }
        }
        tree.folders.push(folder);
    }
    Ok(tree)
}

/// Permission of a local source folder, refusing anything else.
async fn local_dir_mode(local_dir: &Path) -> SshCliResult<Option<u32>> {
    // G-SFTP-R06: no-follow at every level (incl. root).
    let meta = tokio::fs::symlink_metadata(local_dir).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            SshCliError::FileNotFound(local_dir.display().to_string())
        } else {
            SshCliError::Io(e)
        }
    })?;
    if meta.file_type().is_symlink() {
        return Err(SshCliError::InvalidArgument(format!(
            "sftp upload tree refuses local symlink (no-follow): {}",
            local_dir.display()
        )));
    }
    if !meta.is_dir() {
        return Err(SshCliError::InvalidArgument(
            "sftp --recursive upload source must be a directory".into(),
        ));
    }
    Ok(local_mode(&meta))
}

/// Makes sure the remote folder exists; `true` when this run created it.
async fn prepare_remote_dir(
    sftp: &Sftp<'_>,
    folder: &Folder,
    parent_is_new: Option<bool>,
) -> SshCliResult<bool> {
    let remote_dir = folder.remote.as_str();
    if parent_is_new != Some(true) {
        // A4: `try_exists` resolves through `stat`, which *follows* symlinks — a remote
        // symlink pointing at an unrelated directory would report "exists" and the whole
        // subtree would land wherever the link aims. The module contract is no-follow, so
        // probe with `symlink_metadata` and refuse a symlinked destination outright.
        match sftp.session.symlink_metadata(remote_dir.to_owned()).await {
            Ok(meta) if meta.file_type().is_dir() => return Ok(false),
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(SshCliError::InvalidArgument(format!(
                    "sftp upload tree refuses remote symlink destination (no-follow): {remote_dir}"
                )));
            }
            Ok(_) => {
                return Err(SshCliError::InvalidArgument(format!(
                    "sftp upload tree destination exists and is not a directory: {remote_dir}"
                )));
            }
            Err(SftpError::Status(st)) if st.status_code == StatusCode::NoSuchFile => {}
            Err(e) => return Err(sftp.error(remote_dir, e)),
        }
    }
    sftp.session
        .create_dir(remote_dir.to_owned())
        .await
        .map_err(|e| sftp.error(remote_dir, e))?;
    close_remote_dir(sftp, folder).await?;
    Ok(true)
}

/// Removes from a new remote folder the group and other permissions its source lacks.
///
/// The crate cannot send a permission in the MKDIR.
async fn close_remote_dir(sftp: &Sftp<'_>, folder: &Folder) -> SshCliResult<()> {
    let lacking = folder.mode.map_or(0, |mode| !mode) & GROUP_OTHER_MODE_MASK_UNIX;
    if lacking == 0 || sftp.windows {
        return Ok(());
    }
    let remote_dir = folder.remote.as_str();
    let created = sftp
        .session
        .symlink_metadata(remote_dir.to_owned())
        .await
        .map_err(|e| sftp.error(remote_dir, e))?;
    close_to_others(sftp, remote_dir, folder.mode, created.permissions).await?;
    Ok(())
}

/// Recursively downloads a remote directory tree (no symlink follow).
///
/// Entry basenames are untrusted (G-SFTP-R01/R02): validated and constrained
/// under `local_dir` via [`ensure_local_under`].
///
/// # Errors
/// An unsafe name or a tree too deep before anything is written, then any failure of a
/// folder or file.
pub async fn download_tree(
    sftp: &Sftp<'_>,
    remote_dir: &str,
    local_dir: &Path,
) -> SshCliResult<TransferResult> {
    validate_remote_path(remote_dir)?;
    let start = Instant::now();
    let tree = list_remote(sftp, remote_dir, local_dir).await?;

    let mut created = Vec::with_capacity(tree.folders.len());
    let mut bytes = 0_u64;
    for folder in &tree.folders {
        let is_new = prepare_local_dir(folder, parent_is_new(folder, &created)).await?;
        created.push(is_new);
        for name in &folder.files {
            let local = folder.local.join(name);
            refuse_special_destination(&local)?;
            let remote = join_remote(&folder.remote, name);
            let got = download_file(sftp, &remote, &local, is_new).await?;
            bytes = bytes.saturating_add(got.bytes_transferred);
        }
    }
    Ok(TransferResult {
        bytes_transferred: bytes,
        duration_ms: elapsed_ms(start),
        skipped: tree.skipped,
        ..Default::default()
    })
}

async fn list_remote(sftp: &Sftp<'_>, remote_root: &str, local_root: &Path) -> SshCliResult<Tree> {
    let source = sftp
        .session
        .symlink_metadata(remote_root.to_owned())
        .await
        .map_err(|e| sftp.error(remote_root, e))?;
    if source.file_type().is_symlink() {
        return Err(SshCliError::InvalidArgument(format!(
            "sftp download tree refuses remote symlink (no-follow): {remote_root}"
        )));
    }
    if !source.file_type().is_dir() {
        return Err(SshCliError::InvalidArgument(
            "sftp --recursive download source must be a directory".into(),
        ));
    }
    // The permission a Windows server announces is not a real one.
    let mode_of = |meta: &FileAttributes| meta.permissions.filter(|_| !sftp.windows);

    let mut tree = Tree::default();
    let mut root = Folder::root(local_root, remote_root);
    root.mode = mode_of(&source);
    let mut pending = vec![root];
    while let Some(mut folder) = pending.pop() {
        check_depth(folder.depth)?;
        for entry in read_dir(sftp, &folder.remote, "directory listing").await? {
            let kind = entry.file_type();
            if !kind.is_dir() && !kind.is_file() {
                tree.skip(entry.path());
                continue;
            }
            let name = entry.file_name();
            // G-SFTP-R01: malicious server basenames must not escape local_root.
            validate_listed_name(&name)?;
            ensure_local_under(local_root, &folder.local.join(&name))?;
            if kind.is_dir() {
                let mut child = folder.child(&name, tree.folders.len());
                child.mode = mode_of(&entry.metadata());
                pending.push(child);
            } else {
                folder.files.push(name);
            }
        }
        tree.folders.push(folder);
    }
    Ok(tree)
}

/// Makes sure the local folder exists; `true` when this run created it.
async fn prepare_local_dir(folder: &Folder, parent_is_new: Option<bool>) -> SshCliResult<bool> {
    let local_dir = folder.local.as_path();
    // The user names the root and may point it at a link. Nothing below it is followed.
    let existing = if parent_is_new.is_none() {
        tokio::fs::metadata(local_dir).await
    } else {
        tokio::fs::symlink_metadata(local_dir).await
    };
    match existing {
        Ok(_) if parent_is_new == Some(true) => {
            return Err(SshCliError::InvalidArgument(format!(
                "two remote entries would be written as the same local path: {}",
                local_dir.display()
            )));
        }
        Ok(meta) if meta.is_dir() => return Ok(false),
        Ok(_) => {
            return Err(SshCliError::InvalidArgument(format!(
                "local destination exists and is a link or is not a folder: {}",
                local_dir.display()
            )));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(SshCliError::Io(e)),
    }
    refuse_special_destination(local_dir)?;
    if parent_is_new.is_none() {
        if let Some(above) = local_dir.parent().filter(|p| !p.as_os_str().is_empty()) {
            tokio::fs::create_dir_all(above)
                .await
                .map_err(SshCliError::Io)?;
        }
    }
    dir_builder(folder.mode)
        .create(local_dir)
        .map_err(SshCliError::Io)?;
    Ok(true)
}

/// Creates a folder without the group and other permissions that `source` lacks.
///
/// It is born closed, and the umask can only narrow it further.
#[cfg(unix)]
fn dir_builder(source: Option<u32>) -> DirBuilder {
    use std::os::unix::fs::DirBuilderExt;

    let mut builder = DirBuilder::new();
    if let Some(mode) = source {
        builder.mode(SECRET_DIR_MODE_UNIX | (mode & GROUP_OTHER_MODE_MASK_UNIX));
    }
    builder
}

#[cfg(not(unix))]
fn dir_builder(_source: Option<u32>) -> DirBuilder {
    DirBuilder::new()
}
