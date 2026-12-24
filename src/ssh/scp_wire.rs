// SPDX-License-Identifier: MIT OR Apache-2.0
//! SCP wire protocol helpers (SRP extract — G-COMP-06a).
//!
//! Pure protocol framing/status classification used by [`super::client`]
//! upload/download. Kept free of session ownership so the SSH client can stay
//! focused on connect/auth/exec (one-shot lifecycle). The channel that carries it is in
//! `scp_channel`.
#![forbid(unsafe_code)]

use crate::constants::SFTP_PERM_MASK_UNTRUSTED;
use crate::errors::{SshCliError, SshCliResult};
use crate::ssh::sftp_path::utf8_entry_name;

/// SCP protocol ACK/OK byte (also used as payload terminator).
pub(crate) const SCP_OK: u8 = 0;

/// Name of a local file for the `C` line, exactly as it is on disk.
///
/// The server writes under this name when the destination is a folder, so a repaired name
/// could replace the file of somebody else. `windows` is the kind of the server; pass
/// `false` before connecting, when it is still unknown.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when the protocol or the server cannot carry the name.
pub(crate) fn scp_file_name(local: &std::path::Path, windows: bool) -> SshCliResult<&str> {
    let name = local.file_name().ok_or_else(|| {
        SshCliError::InvalidArgument(format!("local path has no file name: {}", local.display()))
    })?;
    let name = utf8_entry_name(name)?;
    if name.contains(['\n', '\r', '\0']) || (windows && name.contains('\\')) {
        return Err(SshCliError::InvalidArgument(format!(
            "scp cannot send a file named {name:?} to this server; rename it, or use `sftp upload` \
             with a full remote path that has none of these characters"
        )));
    }
    Ok(name)
}

/// The server said something that is not the SCP protocol, as one that only accepts SFTP
/// does. Asking again gets the same answer.
pub(super) fn not_scp(answer: std::fmt::Arguments<'_>) -> SshCliError {
    SshCliError::RemoteRefused(format!(
        "the server did not answer with the scp protocol ({answer}); try the sftp subcommand"
    ))
}

/// `C` line of the SCP protocol, ended by a real newline (`0x0a`).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn format_scp_upload_header(size: u64, file_name: &str) -> String {
    format_scp_upload_header_with_mode(0o644, size, file_name)
}

/// Header `C` with octal mode (e.g. `0644`) and a name from [`scp_file_name`].
pub(crate) fn format_scp_upload_header_with_mode(mode: u32, size: u64, file_name: &str) -> String {
    let mode = mode & 0o7777;
    format!("C{mode:04o} {size} {file_name}\n")
}

/// `T` line of the SCP protocol, which carries the dates (`-p`).
pub(crate) fn format_scp_t_line(mtime_secs: u64, atime_secs: u64) -> String {
    format!("T{mtime_secs} 0 {atime_secs} 0\n")
}

/// Parses the line `T mtime 0 atime 0`.
pub(crate) fn parse_scp_t_line(line: &str) -> SshCliResult<(u64, u64)> {
    let line = line.trim_end_matches(['\0', '\r', '\n']).trim();
    if !line.starts_with('T') {
        return Err(not_scp(format_args!("T line {line:?}")));
    }
    let resto = &line[1..];
    let partes: Vec<&str> = resto.split_whitespace().collect();
    if partes.len() < 3 {
        return Err(not_scp(format_args!("T line {line:?}")));
    }
    let seconds = |field: &str| {
        field
            .parse()
            .map_err(|_| not_scp(format_args!("T line {line:?}")))
    };
    Ok((seconds(partes[0])?, seconds(partes[2])?))
}

/// Parses the header `C0mmm size name` into `(mode, size)`.
pub(crate) fn parse_scp_header(header: &str) -> SshCliResult<(u32, u64)> {
    let header = header.trim_end_matches(['\0', '\r', '\n']);
    let malformed = || not_scp(format_args!("header {header:?}"));
    // The name may be a single space, so only the first two spaces separate.
    let mut fields = header
        .strip_prefix('C')
        .ok_or_else(malformed)?
        .splitn(3, ' ');
    let (Some(mode), Some(size), Some(_name)) = (fields.next(), fields.next(), fields.next())
    else {
        return Err(malformed());
    };
    let mode = u32::from_str_radix(mode, 8).map_err(|_| malformed())?;
    let size = size.parse().map_err(|_| malformed())?;
    // A3: this header is produced by the *server*, so the mode is untrusted. Masking
    // with 0o7777 would carry setuid/setgid/sticky from a hostile peer onto the local
    // file. Only plain permission triples may cross the network inbound.
    Ok((mode & SFTP_PERM_MASK_UNTRUSTED, size))
}

/// Octal mode for the SCP `C` header derived from local metadata.
pub(crate) fn scp_mode_from_metadata(meta: &std::fs::Metadata) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o7777
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        0o644
    }
}

/// Seconds since the Unix epoch; zero for a date before it.
pub(crate) fn system_time_secs(t: std::time::SystemTime) -> u64 {
    t.duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// GAP-SSH-IO-010 / GAP-AUD-025: classify SCP err → missing file (66) vs refusal (74).
///
/// OpenSSH typically emits `scp: PATH: No such file or directory` on status `1`/`2`.
/// Missing-file messages are normalized to a clean path for the Display wrapper
/// `file not found: {path}` (no stacked `SCP:` / `scp:` prefixes).
pub(crate) fn classify_scp_message(msg: &str) -> SshCliError {
    let lower = msg.to_ascii_lowercase();
    if lower.contains("no such file") || lower.contains("not found") {
        SshCliError::FileNotFound(normalize_scp_missing_path(msg))
    } else if msg.is_empty() {
        SshCliError::RemoteRefused("SCP rejected the transfer".to_owned())
    } else if msg.starts_with("SCP:") || msg.starts_with("SCP ") {
        SshCliError::RemoteRefused(msg.to_owned())
    } else {
        SshCliError::RemoteRefused(format!("SCP: {msg}"))
    }
}

/// Strips `SCP:` / `scp:` wrappers and trailing OS phrases → remote path or cleaned msg.
pub(crate) fn normalize_scp_missing_path(msg: &str) -> String {
    let mut s = msg.trim().to_string();
    for prefix in ["SCP: ", "SCP:", "scp: ", "scp:"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim().to_string();
        }
    }
    // Pattern: `/path: No such file or directory` or `path: not found`
    let lower = s.to_ascii_lowercase();
    for needle in [": no such file or directory", ": not found"] {
        if let Some(idx) = lower.find(needle) {
            return s[..idx].trim().trim_matches('"').to_string();
        }
    }
    s
}

/// Interprets the first SCP status byte: `0`=OK, `1`/`2`=error (+ message).
pub(crate) fn interpret_scp_status(bytes: &[u8]) -> SshCliResult<()> {
    if bytes.is_empty() {
        return Err(SshCliError::channel_msg(
            "empty SCP status (expected ACK 0x00)",
        ));
    }
    match bytes[0] {
        SCP_OK => Ok(()),
        1 | 2 => {
            let msg = String::from_utf8_lossy(&bytes[1..]).trim().to_string();
            if msg.is_empty() {
                Err(SshCliError::RemoteRefused(format!(
                    "SCP rejected the transfer (status {})",
                    bytes[0]
                )))
            } else {
                // Stable prefix for agents; classifier looks at OpenSSH text.
                let full = format!("SCP: {msg}");
                Err(classify_scp_message(&full))
            }
        }
        other => Err(not_scp(format_args!("status 0x{other:02x}"))),
    }
}

/// Builds `scp -t[p]/-f[p]` with remote path escaped for the remote shell.
///
/// OpenSSH: source (`-f`) only emits `T` line and honest mode with **`-p`**.
/// Sink (`-t`) with `-p` applies full mode (no sticky umask mask).
/// `-p` is always sent, in both directions (SCP-023). With `-d` the sink also refuses a
/// destination that is not a folder.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when the path is not UTF-8, or when the server is
/// Windows and the path holds a character that its shells would expand.
pub(crate) fn remote_scp_command(
    mode: &str,
    remote: &std::path::Path,
    windows: bool,
) -> SshCliResult<String> {
    let raw = super::sftp_path::remote_str(remote)?;
    let path = if windows {
        quote_windows_scp_path(&raw)?
    } else {
        crate::ssh::packing::escape_shell_single_quotes(&raw)
    };
    // `mode` expected: `-t`, `-td` or `-f` (without `-p`); we append `p` explicitly.
    let mode_p = if mode.contains('p') {
        mode.to_string()
    } else {
        format!("{mode}p")
    };
    // Quoted path (no `--` for maximum legacy OpenSSH scp compatibility).
    Ok(format!("scp {mode_p} {path}"))
}

/// Quotes a remote path for a Windows server, whose shell is `cmd.exe` or PowerShell.
///
/// Neither shell treats single quotes the way `sh` does, and inside double quotes
/// both still expand some characters (`%VAR%`, `$(...)`, backtick), while the remote
/// `scp` expands wildcards. No escape works in both shells, so those are refused.
fn quote_windows_scp_path(path: &str) -> SshCliResult<String> {
    // PowerShell also accepts the curly double quotes as string delimiters.
    const REFUSED: [char; 10] = [
        '"', '\u{201C}', '\u{201D}', '\u{201E}', '%', '$', '`', '*', '?', '[',
    ];
    if let Some(c) = path.chars().find(|c| c.is_control() || REFUSED.contains(c)) {
        return Err(SshCliError::InvalidArgument(format!(
            "scp cannot safely send {c:?} in a remote path to a Windows server; \
             use the sftp subcommand for this file"
        )));
    }
    // A trailing backslash would escape the closing quote, so the final run is doubled.
    let trailing = &path[path.trim_end_matches('\\').len()..];
    Ok(format!("\"{path}{trailing}\""))
}

/// Permission a finished download must have; `None` keeps the system default.
///
/// A mode announced by a POSIX server is applied. A Windows server announces one that
/// maps to no real permission and may be writable by everyone, so it is ignored: the
/// download takes the permission of the file it replaces, if there is one. Elevation bits
/// never land on content a server chose (A3).
///
/// G-PAR-50: `tokio::fs` so multi-host download does not block Tokio workers.
///
/// # Errors
/// [`SshCliError::Io`] when the file to be replaced cannot be inspected.
pub(crate) async fn local_permissions(
    local: &std::path::Path,
    remote_mode: Option<u32>,
    windows: bool,
) -> SshCliResult<Option<std::fs::Permissions>> {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    let permissions = if windows {
        match tokio::fs::metadata(local).await {
            Ok(meta) => Some(meta.permissions()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(SshCliError::Io(e)),
        }
    } else {
        #[cfg(unix)]
        {
            remote_mode.map(std::fs::Permissions::from_mode)
        }
        #[cfg(not(unix))]
        {
            let _ = remote_mode;
            None
        }
    };
    #[cfg(unix)]
    let permissions = permissions
        .map(|found| std::fs::Permissions::from_mode(found.mode() & SFTP_PERM_MASK_UNTRUSTED));
    Ok(permissions)
}

/// Stamps the remote dates on a finished partial; `false` when they did not stick.
///
/// Deliberately not fatal: the content is complete, and refusing it over a date would
/// break every download onto a filesystem that cannot represent one. Call it before
/// [`apply_local_mode`] and after the last write, which would move the date again.
pub(crate) async fn apply_local_times(partial: &tokio::fs::File, mtime: u64, atime: u64) -> bool {
    let stamped = async {
        let partial = partial.try_clone().await?.into_std().await;
        // The server picks both numbers, and a huge one does not fit in a `SystemTime`.
        let at = |secs| {
            std::time::UNIX_EPOCH
                .checked_add(std::time::Duration::from_secs(secs))
                .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidData))
        };
        let times = std::fs::FileTimes::new()
            .set_modified(at(mtime)?)
            .set_accessed(at(atime)?);
        tokio::task::spawn_blocking(move || partial.set_times(times))
            .await
            .map_err(std::io::Error::other)?
    }
    .await;
    if let Err(e) = &stamped {
        tracing::debug!(err = %e, "download: modification time not preserved");
    }
    stamped.is_ok()
}

/// Gives a finished partial its exact permission, through the file that is still open.
///
/// A read-only file could not be opened again to receive its dates, hence the order.
///
/// # Errors
/// [`SshCliError::Io`] when the permission cannot be changed.
pub(crate) async fn apply_local_mode(
    partial: &tokio::fs::File,
    permissions: Option<std::fs::Permissions>,
) -> SshCliResult<()> {
    let Some(permissions) = permissions else {
        return Ok(());
    };
    partial
        .set_permissions(permissions)
        .await
        .map_err(SshCliError::Io)
}

/// Splits a possibly coalesced SCP read at the first newline.
///
/// Returns `(line, rest)`, where `line` keeps its terminating newline. SSH gives
/// no framing guarantee, so a source is free to pack the `C`/`T` header and the
/// first payload bytes into one `ChannelMsg::Data`. Returning only the line and
/// dropping `rest` truncates the download by exactly the coalesced amount while
/// still reporting success, so callers must carry `rest` into the payload loop.
pub(crate) fn split_scp_line(mut buf: Vec<u8>) -> (Vec<u8>, Vec<u8>) {
    match buf.iter().position(|b| *b == b'\n') {
        Some(pos) => {
            let rest = buf.split_off(pos + 1);
            (buf, rest)
        }
        None => (buf, Vec::new()),
    }
}
