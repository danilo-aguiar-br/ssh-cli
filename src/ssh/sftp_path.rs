// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SFTP-06 / G-SFTP-16 / G-SFTP-R01: pure path safety for remote SFTP paths (no network).
#![forbid(unsafe_code)]
//! Remote SFTP path validation and join helpers.
//!
//! SFTP wire paths are POSIX-style strings (`/`). Local OS paths stay as
//! [`std::path::Path`]. Control characters and empty segments are rejected
//! fail-closed (agent/automation surface).
//!
//! Directory entry basenames from a remote listing are treated as **untrusted**
//! (malicious server) and must pass [`validate_entry_name`] before local join.

use crate::constants::SFTP_MAX_RECURSION_DEPTH;
use crate::errors::{SshCliError, SshCliResult};

/// Validates a remote SFTP path string for the CLI surface.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when empty, contains ASCII controls, or has
/// empty path segments (other than a lone `/`).
pub fn validate_remote_path(path: &str) -> SshCliResult<()> {
    if path.is_empty() {
        return Err(SshCliError::InvalidArgument(
            "sftp remote path must not be empty".into(),
        ));
    }
    if path.chars().any(|c| c.is_control() || c == '\0') {
        return Err(SshCliError::InvalidArgument(
            "sftp remote path must not contain control characters".into(),
        ));
    }
    // Allow "." / ".." as segments (server resolves); reject empty `//a//b` middles
    // only when they create empty components after split (except leading root).
    let stripped = path.trim_start_matches('/');
    if stripped.is_empty() {
        // "/" is valid (root).
        return Ok(());
    }
    for seg in stripped.split('/') {
        if seg.is_empty() {
            return Err(SshCliError::InvalidArgument(format!(
                "sftp remote path has empty segment: {path}"
            )));
        }
    }
    Ok(())
}

/// Validates a single directory entry basename (local or remote listing).
///
/// Rejects empty, `.`, `..`, controls, and path separators (`/` or `\`) so that
/// `Path::join` cannot escape the intended destination tree (G-SFTP-R01).
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when the name is unsafe.
pub fn validate_entry_name(name: &str) -> SshCliResult<()> {
    if name.is_empty() {
        return Err(SshCliError::InvalidArgument(
            "entry name must not be empty".into(),
        ));
    }
    if name == "." || name == ".." {
        return Err(SshCliError::InvalidArgument(format!(
            "entry name refuses relative segment: {name}"
        )));
    }
    if name
        .chars()
        .any(|c| c.is_control() || c == '\0' || c == '/' || c == '\\')
    {
        return Err(SshCliError::InvalidArgument(format!(
            "entry name must not contain controls or path separators: {name:?}"
        )));
    }
    Ok(())
}

/// Validates the name of an entry that a server listed.
///
/// `russh-sftp` replaces every byte outside UTF-8 before this CLI sees the name, so two
/// files could arrive as one. The replacement character is the only trace of it.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when the name is altered or unsafe.
pub fn validate_listed_name(name: &str) -> SshCliResult<()> {
    if name.contains(char::REPLACEMENT_CHARACTER) {
        return Err(SshCliError::InvalidArgument(format!(
            "remote file name is not valid UTF-8 and cannot be kept as it is: {name:?}"
        )));
    }
    validate_entry_name(name)
}

/// Remote path as typed, for scp and sftp, which carry it as text.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when it is not UTF-8: converting it would name another
/// file.
pub fn remote_str(remote: &std::path::Path) -> SshCliResult<String> {
    remote.to_str().map(str::to_owned).ok_or_else(|| {
        SshCliError::InvalidArgument(format!("remote path is not valid UTF-8: {remote:?}"))
    })
}

/// Name of a local entry as it will be sent to the server.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when the name is not UTF-8: converting it would merge
/// different files into one name.
pub fn utf8_entry_name(name: &std::ffi::OsStr) -> SshCliResult<&str> {
    name.to_str().ok_or_else(|| {
        SshCliError::InvalidArgument(format!(
            "local file name is not valid UTF-8 and cannot be sent as it is: {name:?}"
        ))
    })
}

/// Joins a remote directory and a file name with `/` (SFTP POSIX).
#[must_use]
pub fn join_remote(parent: &str, name: &str) -> String {
    if parent.is_empty() || parent == "." {
        return name.to_owned();
    }
    if parent.ends_with('/') {
        format!("{parent}{name}")
    } else {
        format!("{parent}/{name}")
    }
}

/// Ensures recursion depth stays within the product cap.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when `depth` exceeds [`SFTP_MAX_RECURSION_DEPTH`].
pub fn check_depth(depth: u32) -> SshCliResult<()> {
    if depth > SFTP_MAX_RECURSION_DEPTH {
        return Err(SshCliError::InvalidArgument(format!(
            "sftp recursion depth {depth} exceeds max {SFTP_MAX_RECURSION_DEPTH}"
        )));
    }
    Ok(())
}

/// Returns true when `candidate` is under `root` after string prefix rules
/// (both must be absolute-ish SFTP paths from `canonicalize` when possible).
///
/// Reserved for optional follow-symlink-if-under-root policy; unit-tested.
#[must_use]
// Reachable only from this module's tests today. Kept because it encodes the
// containment rule that SFTP recursion depends on: deleting it would move that
// rule into whichever call site next needs it, which is how path-traversal
// checks drift apart.
#[allow(dead_code)]
pub fn remote_is_under(root: &str, candidate: &str) -> bool {
    if root.is_empty() {
        return false;
    }
    if candidate == root {
        return true;
    }
    let root_slash = if root.ends_with('/') {
        root.to_owned()
    } else {
        format!("{root}/")
    };
    candidate.starts_with(&root_slash)
}

/// Ensures a local path stays under an intended destination root.
///
/// Component-wise comparison (does not require the path to exist yet).
/// Rejects any `..` (`ParentDir`) after `root` so joins cannot climb out. The root
/// itself is what the user typed, so `../out` is a legitimate destination.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when the path escapes the root.
pub fn ensure_local_under(root: &std::path::Path, candidate: &std::path::Path) -> SshCliResult<()> {
    use std::path::Component;
    let root_c = root.components().collect::<Vec<_>>();
    let cand_c = candidate.components().collect::<Vec<_>>();
    if !cand_c.starts_with(&root_c) {
        return Err(SshCliError::InvalidArgument(format!(
            "local path escapes destination root: {}",
            candidate.display()
        )));
    }
    if cand_c[root_c.len()..].contains(&Component::ParentDir) {
        return Err(SshCliError::InvalidArgument(format!(
            "local path must not contain '..': {}",
            candidate.display()
        )));
    }
    Ok(())
}

/// Name of a host as one component of a local path.
///
/// A name written by hand in the registry may hold a separator or be `..`, and would lead
/// the download out of its folder. Percent-encoding keeps two different names apart, so no
/// host writes over the file of another one.
#[must_use]
pub fn host_path_component(host: &str) -> String {
    let safe = host
        .replace('%', "%25")
        .replace('/', "%2F")
        .replace('\\', "%5C");
    if safe.trim_matches('.').is_empty() {
        safe.replacen('.', "%2E", 1)
    } else {
        safe
    }
}

/// Local destination of one remote file in a multi-file download (scp and sftp).
///
/// The name comes from the remote path under the rules of the server (`windows`) and
/// is validated before the join. `fallback` names a path without a basename, except
/// on a Windows server, where that path is refused.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when the path has no usable or safe file name.
pub fn local_download_path(
    local_dir: &std::path::Path,
    remote: &std::path::Path,
    windows: bool,
    fallback: &str,
) -> SshCliResult<std::path::PathBuf> {
    let name = match crate::ssh::remote_platform::remote_basename(remote, windows) {
        Some(name) => name,
        None if windows => {
            return Err(SshCliError::InvalidArgument(format!(
                "remote path has no file name: {}",
                remote.display()
            )))
        }
        None => fallback.to_owned(),
    };
    validate_entry_name(&name)?;
    let local = local_dir.join(&name);
    ensure_local_under(local_dir, &local)?;
    Ok(local)
}

/// Refuses sources that would end up under the same name in one destination folder.
///
/// Without it the last one silently replaces the others and the copy reports success.
/// Pass the final names, as the side that receives the files will see them.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] naming the first repeated name.
pub fn ensure_distinct_names<S: AsRef<str>>(
    names: impl IntoIterator<Item = S>,
) -> SshCliResult<()> {
    let mut seen = std::collections::HashSet::new();
    for name in names {
        let name = name.as_ref();
        if !seen.insert(name.to_owned()) {
            return Err(SshCliError::InvalidArgument(format!(
                "more than one source would be written as {name:?}; copy them separately \
                 or rename one"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn validate_accepts_normal_paths() {
        validate_remote_path("/var/log/app.log").unwrap();
        validate_remote_path("relative/file").unwrap();
        validate_remote_path("/").unwrap();
        validate_remote_path(".").unwrap();
    }

    #[test]
    fn validate_rejects_empty_and_controls() {
        assert!(validate_remote_path("").is_err());
        assert!(validate_remote_path("a\0b").is_err());
        assert!(validate_remote_path("a\nb").is_err());
        assert!(validate_remote_path("/a//b").is_err());
    }

    #[test]
    fn entry_name_rejects_escape() {
        validate_entry_name("ok-file.txt").unwrap();
        assert!(validate_entry_name("").is_err());
        assert!(validate_entry_name(".").is_err());
        assert!(validate_entry_name("..").is_err());
        assert!(validate_entry_name("a/b").is_err());
        assert!(validate_entry_name("a\\b").is_err());
        assert!(validate_entry_name("a\0b").is_err());
    }

    #[test]
    fn join_remote_handles_slash() {
        assert_eq!(join_remote("/tmp", "x"), "/tmp/x");
        assert_eq!(join_remote("/tmp/", "x"), "/tmp/x");
        assert_eq!(join_remote(".", "x"), "x");
    }

    #[test]
    fn depth_cap() {
        check_depth(0).unwrap();
        check_depth(SFTP_MAX_RECURSION_DEPTH).unwrap();
        assert!(check_depth(SFTP_MAX_RECURSION_DEPTH + 1).is_err());
    }

    #[test]
    fn under_prefix() {
        assert!(remote_is_under("/home/u", "/home/u/a"));
        assert!(remote_is_under("/home/u", "/home/u"));
        assert!(!remote_is_under("/home/u", "/home/other"));
        assert!(!remote_is_under("/home/u", "/home/u2/x"));
    }

    #[test]
    fn local_under() {
        let root = Path::new("/tmp/dest");
        ensure_local_under(root, Path::new("/tmp/dest/a")).unwrap();
        assert!(ensure_local_under(root, Path::new("/tmp/other")).is_err());
        // `..` component escapes when joined under root then checked as absolute-ish paths:
        // component list for `/tmp/dest/../other` differs from `/tmp/dest` prefix length rules.
        assert!(ensure_local_under(root, Path::new("/tmp/dest/../other")).is_err());
    }
}
