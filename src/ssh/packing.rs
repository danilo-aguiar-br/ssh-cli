// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe` permitted (crate root allows only OS FFI / test env).
#![forbid(unsafe_code)]
//! Safe packing of `sudo`/`su` commands for one-shot multi-host LLM flows.
//!
//! Builds **remote** `sh -c` strings with shell-safe single-quote escaping for
//! compound commands sent over the SSH channel (`channel.exec`), **not** local
//! `std::process::Command` spawns.
//!
//! # External process boundary (G-PROC)
//!
//! - Local product code never invokes `sh`/`sudo`/`su` via `Command`.
//! - Remote packing is intentional: elevation must run on the target host shell.
//! - Secrets go on channel stdin (`sudo -S` / `su`), never in argv / command text.
//! - Callers must pass payloads already rejected for NUL (`validate_command_length`).

use secrecy::{ExposeSecret, SecretString};
use zeroize::Zeroize;

/// Escapes a string for safe use inside shell single quotes.
///
/// Strategy: wrap in single quotes and escape inner single quotes
/// with the sequence `'\''` (close quote, backslash-quote, open quote).
#[must_use]
pub fn escape_shell_single_quotes(value: &str) -> String {
    let mut result = String::with_capacity(value.len() + 2);
    result.push('\'');
    for ch in value.chars() {
        if ch == '\'' {
            result.push_str("'\\''");
        } else {
            result.push(ch);
        }
    }
    result.push('\'');
    result
}

/// Puts `description` in a shell comment on a line of its own before `command`.
///
/// After the command it would become part of a heredoc delimiter, or of the word that a
/// final backslash leaves open.
#[must_use]
pub fn append_description(command: &str, description: Option<&str>) -> String {
    match description {
        Some(d) if !d.trim().is_empty() => {
            // CRLF is one line break, not two: collapsing it first keeps a Windows
            // caller's description from arriving with a doubled space.
            let cleaned = d.replace("\r\n", " ").replace(['\n', '\r'], " ");
            format!("# {cleaned}\n{command}")
        }
        _ => command.to_string(),
    }
}

/// Packing result: remote command **without** secret in argv + optional bytes
/// to send on the SSH channel stdin (GAP-SSH-SEC-001).
///
/// `stdin` may hold a password; [`Drop`] zeroizes it (memory / RAII rule).
/// Debug redacts stdin. Prefer handing all of it to `run_packed`, which waits for `mark`
/// and zeroizes after the channel write.
#[derive(Clone)]
pub struct PackedCommand {
    /// Remote command line (no embedded password).
    pub command: String,
    /// Bytes to write on channel stdin (e.g. password + `\n` for `sudo -S` / `su`).
    pub stdin: Option<Vec<u8>>,
    /// The password in `stdin` waits for this line of stdout; `None` sends `stdin` at
    /// once.
    pub mark: Option<String>,
}

impl std::fmt::Debug for PackedCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PackedCommand")
            .field("command", &self.command)
            .field("stdin", &self.stdin.as_ref().map(|_| "<redacted bytes>"))
            .field("mark", &self.mark)
            .finish()
    }
}

impl Drop for PackedCommand {
    fn drop(&mut self) {
        if let Some(ref mut bytes) = self.stdin {
            bytes.zeroize();
        }
    }
}

impl PackedCommand {
    /// Moves stdin out for the channel write; remaining drop is a no-op.
    ///
    /// Prefer this over field access: `Drop` prevents partial moves of `stdin`.
    #[must_use]
    pub fn take_stdin(&mut self) -> Option<Vec<u8>> {
        self.stdin.take()
    }

    /// Moves the mark out, as [`Self::take_stdin`] does with the password.
    #[must_use]
    pub fn take_mark(&mut self) -> Option<String> {
        self.mark.take()
    }
}

/// Goes before a command whose password travels on stdin. When `sudo` does not ask for
/// it, as with `NOPASSWD`, the command would inherit that stdin and read the password.
/// On the same line, so that the line numbers in shell errors stay right.
const WITHOUT_STDIN: &str = "exec </dev/null; ";

/// Goes before a command run by `su`. When `su` does not ask for the password, as in a
/// login that is root already, this takes it off the stdin. The `exec` used for `sudo`
/// would not do: the shell of root may be a csh.
const DRAIN_STDIN: &str = "cat >/dev/null; ";

/// The password as `sudo` and `su` read it from stdin. The buffer has its final size from
/// the start: growing it would leave a copy of the password that nobody zeroizes.
fn password_line(password: &SecretString) -> Vec<u8> {
    let password = password.expose_secret().as_bytes();
    let mut line = Vec::with_capacity(password.len() + 1);
    line.extend_from_slice(password);
    line.push(b'\n');
    line
}

/// Packs `elevated` after an `echo` of a random word, and the password waits for that
/// line.
///
/// A forced command that runs instead never prints the line, so it never gets the
/// password. Quotes cut the word in the request, because that command may print the
/// request. The line is exact, because a terminal ends it with `\r\n` and would repeat
/// the password in the output.
fn after_mark(elevated: &str, password: &SecretString) -> PackedCommand {
    let word = uuid::Uuid::new_v4().simple().to_string();
    let (start, end) = word.split_at(word.len() / 2);
    PackedCommand {
        command: format!("echo {start}\"\"{end}; {elevated}"),
        stdin: Some(password_line(password)),
        mark: Some(format!("{word}\n")),
    }
}

/// Packs a command for `sudo` with `sh -c`.
///
/// - With password: `echo WORD; sudo -S -p '' sh -c 'exec </dev/null; cmd'` and password
///   on the **channel stdin** (not argv), out of reach of the command.
/// - Without password: `sudo -n sh -c 'cmd'`.
#[must_use]
pub fn pack_sudo(command: &str, sudo_password: Option<&SecretString>) -> PackedCommand {
    match sudo_password {
        Some(password) => {
            let cmd_esc = escape_shell_single_quotes(&format!("{WITHOUT_STDIN}{command}"));
            after_mark(&format!("sudo -S -p '' sh -c {cmd_esc}"), password)
        }
        None => PackedCommand {
            command: format!("sudo -n sh -c {}", escape_shell_single_quotes(command)),
            stdin: None,
            mark: None,
        },
    }
}

/// Packs a command as `echo WORD; su - root -c 'cat >/dev/null; cmd'`, with the password
/// on the **channel stdin** (not argv), out of reach of the command.
///
/// The caller must end that stdin, or the `cat` never finishes.
#[must_use]
pub fn pack_su(command: &str, su_password: &SecretString) -> PackedCommand {
    let cmd_esc = escape_shell_single_quotes(&format!("{DRAIN_STDIN}{command}"));
    after_mark(&format!("su - root -c {cmd_esc}"), su_password)
}

/// How a command gets its privileges.
#[derive(Debug, Clone, Default)]
pub enum Elevation {
    /// Those of the login user.
    #[default]
    None,
    /// `sudo`, with the password when one is stored.
    Sudo(Option<SecretString>),
    /// `su`, with its password.
    Su(SecretString),
}

impl Elevation {
    /// Packs `command` to run with these privileges; without elevation it is sent
    /// exactly as given.
    #[must_use]
    pub fn pack(&self, command: &str) -> PackedCommand {
        match self {
            Self::None => PackedCommand {
                command: command.to_owned(),
                stdin: None,
                mark: None,
            },
            Self::Sudo(password) => pack_sudo(command, password.as_ref()),
            Self::Su(password) => pack_su(command, password),
        }
    }
}

/// Reduces a command to a plain-text fragment that is safe to use as a pattern.
///
/// It takes no part in aborting remote commands: a pattern taken from command
/// text also matches processes that belong to other people. Accepts
/// alphanumerics and a restricted symbol set; stops at the first dangerous
/// metacharacter. Requires at least 3 characters.
#[must_use]
pub fn remote_abort_pattern(command: &str) -> Option<String> {
    let mut cleaned = String::with_capacity(command.len().min(128));
    for ch in command.chars().take(128) {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '/' | ' ' | ':' | '=') {
            cleaned.push(ch);
        } else {
            break;
        }
    }
    // Avoid a second heap string when trim does not shrink `cleaned`.
    let trimmed = cleaned.trim();
    if trimmed.len() < 3 {
        None
    } else if trimmed.len() == cleaned.len() {
        Some(cleaned)
    } else {
        Some(trimmed.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_single_quote() {
        assert_eq!(escape_shell_single_quotes("ab'cd"), "'ab'\\''cd'");
        assert_eq!(escape_shell_single_quotes("abc"), "'abc'");
    }

    #[test]
    fn sudo_with_password_uses_sh_c_no_secret_in_argv() {
        let password = SecretString::from("s3cr3t".to_string());
        let pack = pack_sudo("echo hi | tee /tmp/x", Some(&password));
        assert!(pack.command.contains("sudo -S -p '' sh -c"));
        assert!(!pack.command.contains("s3cr3t"));
        assert!(!pack.command.contains("printf"));
        let mut pack = pack;
        let stdin = pack.take_stdin().expect("stdin with password");
        assert_eq!(stdin, b"s3cr3t\n");
    }

    #[test]
    fn sudo_without_password_uses_n() {
        let pack = pack_sudo("id", None);
        assert_eq!(pack.command, "sudo -n sh -c 'id'");
        assert!(pack.stdin.is_none());
    }

    #[test]
    fn su_pack_no_secret_in_argv() {
        let password = SecretString::from("rootpw".to_string());
        let pack = pack_su("whoami", &password);
        assert!(pack
            .command
            .ends_with("; su - root -c 'cat >/dev/null; whoami'"));
        assert!(!pack.command.contains("rootpw"));
        assert_eq!(pack.stdin.as_deref(), Some(b"rootpw\n".as_slice()));
    }

    #[test]
    fn description_goes_before_the_command() {
        assert_eq!(
            append_description("ls", Some("lista arquivos")),
            "# lista arquivos\nls"
        );
        assert_eq!(append_description("ls", None), "ls");
    }

    /// A description carrying a line break must not become a second shell command.
    ///
    /// The comment goes to a remote shell together with the command, so a raw newline
    /// would end the comment and turn everything after it into a command the caller never
    /// asked for. Both separators are replaced, and a description that is only whitespace
    /// must not produce a dangling `#`.
    #[test]
    fn description_sanitizes_line_breaks() {
        assert_eq!(
            append_description("ls", Some("one\ntwo")),
            "# one two\nls",
            "a newline must not survive into the wire command"
        );
        assert_eq!(
            append_description("ls", Some("one\r\ntwo")),
            "# one two\nls",
            "CRLF must not survive either"
        );
        assert_eq!(
            append_description("ls", Some("one\r two")),
            "# one  two\nls"
        );
        assert_eq!(
            append_description("ls", Some("   ")),
            "ls",
            "a blank description must add no comment at all"
        );
        assert_eq!(append_description("ls", Some("")), "ls");
    }

    #[test]
    fn debug_redacts_stdin() {
        let password = SecretString::from("s3cr3t".to_string());
        let pack = pack_sudo("id", Some(&password));
        let dbg = format!("{pack:?}");
        assert!(!dbg.contains("s3cr3t"));
        assert!(dbg.contains("<redacted bytes>"));
    }

    #[test]
    fn abort_pattern_sanitizes() {
        assert_eq!(
            remote_abort_pattern("sleep 999"),
            Some("sleep 999".to_string())
        );
        // GAP-SSH-TEST-003: dangerous metacharacter → reject (not a tautology).
        assert_eq!(remote_abort_pattern("$(rm -rf)"), None);
        assert!(remote_abort_pattern("ab").is_none());
    }
}
