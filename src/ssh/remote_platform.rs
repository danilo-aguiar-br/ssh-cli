// SPDX-License-Identifier: MIT OR Apache-2.0
// Pure module — no `unsafe`, no network, no `russh` import.
#![forbid(unsafe_code)]
//! What the remote server says it is, and the path rules that follow from it.

use std::path::Path;

/// Start of the identification line sent by the Windows port of OpenSSH.
const WINDOWS_OPENSSH_PREFIX: &[u8] = b"SSH-2.0-OpenSSH_for_Windows";

/// Start of the identification line sent by OpenSSH on every other system.
const OPENSSH_PREFIX: &[u8] = b"SSH-2.0-OpenSSH_";

/// Server family, read from the SSH identification line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ServerKind {
    /// OpenSSH running on Windows.
    WindowsOpenSsh,
    /// OpenSSH on a Unix-like system.
    OpenSsh,
    /// Any other server, or one whose identification is unknown.
    Other,
}

/// Classifies the identification line by prefix only.
///
/// Text after the version is free-form and administrators can edit it, so a
/// match anywhere else in the line proves nothing about the platform.
pub(crate) fn server_kind(sshid: &[u8]) -> ServerKind {
    if sshid.starts_with(WINDOWS_OPENSSH_PREFIX) {
        ServerKind::WindowsOpenSsh
    } else if sshid.starts_with(OPENSSH_PREFIX) {
        ServerKind::OpenSsh
    } else {
        ServerKind::Other
    }
}

/// Final component of a remote path, or `None` when the path names no file.
///
/// The separator depends on the server, not on the machine running this CLI:
/// a backslash is a valid file name character on Unix servers.
pub(crate) fn remote_basename(remote: &Path, windows: bool) -> Option<String> {
    if !windows {
        return remote
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
    }
    let text = remote.to_string_lossy();
    let name = text
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()?;
    let is_drive = matches!(name.as_bytes(), [letter, b':'] if letter.is_ascii_alphabetic());
    let names_a_file = !matches!(name, "" | "." | "..") && !is_drive;
    names_a_file.then(|| name.to_owned())
}
