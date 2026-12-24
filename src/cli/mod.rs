// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe` permitted (crate root allows only OS FFI / test env).
#![forbid(unsafe_code)]
//! CLI argument definitions via `clap` derive and dispatcher.
//!
//! 1. CRUD de VPS — `vps add|list|remove|edit|show|path|doctor|export|import`
//! 2. `connect` — writes sibling `active` file (not a TOML field)
//! 3. One-shot execution — `exec|sudo-exec|su-exec|scp|sftp|tunnel|health-check`
//! 4. `secrets` — primary-key status/init/reencrypt (cifragem at-rest default)
//! 5. Completions / `commands` (agent command-tree discovery)
//!
//! ZERO `.env` at runtime. ZERO telemetry. One-shot cycle: start → dispatch → exit.

mod commands;
mod discovery;
mod dry_run;
mod help_text;
mod locale_cmd;
mod path_parse;
mod process_flags;
mod schema_cmd;
mod scp_args;
mod sftp_args;
mod targeting;
mod tunnel_mode;
mod vps_action;

pub use commands::{
    Command, LocaleAction, SecretsAction, TlsAcmeAccountAction, TlsAcmeAction, TlsAction,
    TlsMtlsAction,
};
pub(crate) use path_parse::{parse_hosts_list, parse_scp_target, ScpPathPlan, TransferSlots};
pub use schema_cmd::run_schema;
pub use scp_args::ScpAction;
pub use sftp_args::SftpAction;
pub use tunnel_mode::resolve_tunnel_mode;
pub use vps_action::VpsAction;

use anyhow::Result;
use clap::{ArgAction, Parser, ValueHint};
use clap_complete::Shell;
use std::path::PathBuf;

/// Output format supported by the CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum OutputFormat {
    /// Human-readable text (default).
    #[default]
    Text,
    /// Structured JSON.
    Json,
}

/// Parses `--max-*-chars` values: decimal `usize`, or `none`/`0` for unlimited.
pub(crate) fn parse_cli_char_limit(s: &str) -> Result<usize, String> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("none") || t == "0" {
        return Ok(0);
    }
    t.parse::<usize>()
        .map_err(|e| format!("invalid char limit '{s}': {e}"))
}

/// Shared SSH authentication overrides (flatten into exec/scp/tunnel/health-check).
///
/// Converted to domain strings at the command boundary (G-08/G-09/G-24).
#[derive(Debug, Clone, Default, clap::Args)]
#[command(next_help_heading = "Authentication")]
pub struct SshAuthArgs {
    /// SSH password for every host of this call, over the stored one.
    #[arg(long, conflicts_with = "password_stdin")]
    pub password: Option<String>,
    /// Reads the SSH password from stdin, for every host of this call.
    #[arg(long, action = ArgAction::SetTrue)]
    pub password_stdin: bool,
    /// Private key path override.
    #[arg(long, value_name = "PATH", value_hint = ValueHint::FilePath)]
    pub key: Option<PathBuf>,
    /// Key passphrase.
    #[arg(long, conflicts_with = "key_passphrase_stdin")]
    pub key_passphrase: Option<String>,
    /// Reads the key passphrase from stdin.
    #[arg(long, action = ArgAction::SetTrue)]
    pub key_passphrase_stdin: bool,
    /// Authenticate via ssh-agent (G-SSH-04). Requires `--agent-socket` on Unix.
    #[arg(long, action = ArgAction::SetTrue)]
    pub use_agent: bool,
    /// Agent socket (Unix) or named pipe (Windows). CLI/XDG only — not env store.
    #[arg(long, value_name = "PATH", value_hint = ValueHint::AnyPath)]
    pub agent_socket: Option<PathBuf>,
}
impl SshAuthArgs {
    /// Domain boundary: `--key` as text for the VPS/SSH layers.
    ///
    /// # Errors
    /// Refuses a path that is not UTF-8, because the text would name another file.
    pub fn key_path_string(&self) -> crate::errors::SshCliResult<Option<String>> {
        path_text(self.key.as_deref(), "key_path")
    }

    /// Domain boundary: `--agent-socket` as text, under the rule of
    /// [`Self::key_path_string`].
    ///
    /// # Errors
    /// Refuses a path that is not UTF-8.
    pub fn agent_socket_string(&self) -> crate::errors::SshCliResult<Option<String>> {
        path_text(self.agent_socket.as_deref(), "agent_socket")
    }
}

fn path_text(
    path: Option<&std::path::Path>,
    field: &'static str,
) -> crate::errors::SshCliResult<Option<String>> {
    let text = path
        .map(|p| crate::domain::utf8_path(p, field))
        .transpose()?;
    Ok(text.map(str::to_owned))
}

/// Global ssh-cli arguments.
#[derive(Debug, Parser)]
#[command(
    name = crate::constants::APP_NAME,
    version = concat!(env!("CARGO_PKG_VERSION"), " (", env!("SSH_CLI_COMMIT_HASH"), ")"),
    about = "One-shot multi-host XDG Rust CLI for LLMs to operate servers over SSH.",
    long_about = "ssh-cli: lightweight one-shot binary (spawn→run→exit). Multi-host XDG storage without .env. \
Password or key auth. No telemetry.",
    after_help = help_text::ROOT_AFTER_HELP,
    propagate_version = true,
    arg_required_else_help = true,
    subcommand_required = true,
    next_help_heading = "Global options"
)]
pub struct CliArgs {
    /// Forces the CLI language (BCP47; must negotiate to `en` or `pt-BR`).
    ///
    /// Examples: `en`, `en-US`, `pt-BR`, `pt`. Invalid tags fail clap validation.
    #[arg(
        long,
        global = true,
        value_name = "LOCALE",
        value_parser = crate::locale::parse_lang_cli_arg
    )]
    pub lang: Option<String>,

    /// Increases log verbosity on stderr (`-v` info, `-vv` debug, `-vvv` trace).
    ///
    /// Always scoped to this crate (G2/G14): never a bare global `debug`/`trace`
    /// that would enable `russh::client::encrypted` password dumps.
    #[arg(
        short,
        long,
        global = true,
        action = ArgAction::Count,
        conflicts_with = "quiet"
    )]
    pub verbose: u8,

    /// Suppresses non-JSON output (quiet mode).
    #[arg(
        short,
        long,
        global = true,
        action = ArgAction::SetTrue,
        conflicts_with = "verbose"
    )]
    pub quiet: bool,

    /// Configuration directory override (useful for tests).
    #[arg(
        long,
        global = true,
        value_name = "DIR",
        value_hint = ValueHint::DirPath
    )]
    pub config_dir: Option<PathBuf>,

    /// Disables colored output.
    #[arg(long, global = true, action = ArgAction::SetTrue)]
    pub no_color: bool,

    /// Global output format (text, json). If omitted: JSON when stdout is not a TTY.
    #[arg(long, global = true, value_enum)]
    pub output_format: Option<OutputFormat>,

    /// Force JSON on stdout (agent; alias of `--output-format json`; G-AUD-01).
    ///
    /// Global — appears before or after subcommands. Subcommand fields use
    /// `from_global` so there is a single `--json` long name (clap uniqueness).
    #[arg(long, global = true, action = ArgAction::SetTrue)]
    pub json: bool,

    /// Keep only these dotted paths in each record (CSV; alias `--fields`).
    ///
    /// Agent-native shaping: applied **before** serialization, so the full envelope is
    /// never built. Without it an agent must pipe through `jaq`, by which point the
    /// oversized payload has already been written and the tokens already spent.
    #[arg(
        long,
        global = true,
        alias = "fields",
        value_name = "PATHS",
        value_delimiter = ','
    )]
    pub select: Vec<String>,

    /// Keep records matching `key=value`, `key!=value` or `key~substring` (repeatable, AND).
    ///
    /// A malformed predicate is rejected at parse time rather than silently matching
    /// nothing — a typo must not be indistinguishable from an empty result.
    #[arg(long, global = true, value_name = "EXPR")]
    pub filter: Vec<String>,

    /// Emit at most N records (distinct from per-command query limits).
    #[arg(long, global = true, value_name = "N")]
    pub limit: Option<usize>,

    /// Sort records ascending by dotted path (numbers compare numerically).
    #[arg(long, global = true, value_name = "PATH")]
    pub sort: Option<String>,

    /// Drop later records repeating this dotted path's value.
    #[arg(long, global = true, value_name = "PATH")]
    pub dedupe_by: Option<String>,

    /// Replace the record collection with `{"count": N}`, counted after all filtering.
    #[arg(long, global = true, action = ArgAction::SetTrue)]
    pub count_only: bool,

    /// Shorten strings longer than N **characters** (never bytes; UTF-8 stays valid).
    #[arg(long, global = true, value_name = "CHARS")]
    pub truncate_content: Option<usize>,

    /// Cap envelope size by dropping trailing records (never by slicing the JSON text).
    #[arg(long, global = true, value_name = "BYTES")]
    pub max_output_bytes: Option<usize>,

    /// Refuse to read stdin; fail fast instead of blocking on an absent human.
    #[arg(long, global = true, action = ArgAction::SetTrue)]
    pub no_input: bool,

    /// Print the plan for a destructive operation and exit without executing it.
    ///
    /// Accepted only by commands that implement it (see
    /// [`supports_dry_run`]); anywhere else it is rejected with exit 64 rather
    /// than accepted and ignored. A global flag that silently does nothing on
    /// half the surface is worse than no flag at all — that is exactly how
    /// `--no-input` shipped broken on `vps add`.
    #[arg(long, global = true, action = ArgAction::SetTrue)]
    pub dry_run: bool,

    /// How long a writer may wait for the config lock before failing with exit 69.
    ///
    /// Default: 5000 ms (`CONFIG_LOCK_WAIT_MS`); max 300000. The wait uses
    /// full-jitter backoff and aborts earlier on a signal, so Ctrl-C during
    /// contention still exits 130 rather than being reported as unavailable.
    #[arg(
        long = "lock-wait-ms",
        global = true,
        value_name = "MS",
        value_parser = clap::value_parser!(u64).range(1..=crate::constants::CONFIG_LOCK_WAIT_MAX_MS)
    )]
    pub lock_wait_ms: Option<u64>,

    /// Disables sudo-exec/su-exec for this invocation (alias --disableSudo).
    #[arg(long, global = true, alias = "disableSudo", action = ArgAction::SetTrue)]
    pub disable_sudo: bool,

    /// Replaces a diverging host key in TOFU `known_hosts`.
    #[arg(long, global = true, action = ArgAction::SetTrue)]
    pub replace_host_key: bool,

    /// Allow plaintext secrets at rest (no auto `secrets.key`). Prefer for tests only.
    #[arg(long, global = true, action = ArgAction::SetTrue)]
    pub allow_plaintext_secrets: bool,

    /// Path to a 64-hex primary-key file (overrides XDG `secrets.key` for this one-shot).
    #[arg(
        long,
        global = true,
        value_name = "PATH",
        value_hint = ValueHint::FilePath
    )]
    pub secrets_key_file: Option<PathBuf>,

    /// Prefer OS keyring for the primary key (CLI flag only; no product env store).
    #[arg(long, global = true, action = ArgAction::SetTrue)]
    pub use_keyring: bool,

    /// Global default timeout in milliseconds for SSH ops (exec/scp/health-check) and for
    /// ACME (120000 when absent). Local `--timeout` on a subcommand wins. Tunnel still
    /// requires `--timeout-ms`.
    #[arg(long, global = true, value_name = "MS")]
    pub timeout: Option<u64>,

    /// Cap concurrent multi-host SSH sessions / tunnel forwards (1..=`MAX_CONCURRENCY`).
    ///
    /// Default: auto from CPUs × I/O oversubscribe vs free RAM (see `concurrency`).
    /// Applies to `--all` fan-out and tunnel accepts (no env store; G-UNSAFE-14).
    #[arg(
        long,
        global = true,
        value_name = "N",
        value_parser = clap::value_parser!(u16).range(1..=(crate::constants::MAX_CONCURRENCY as i64))
    )]
    pub max_concurrency: Option<u16>,

    /// Stop admitting new multi-host units after the first failure (G-O1).
    ///
    /// Default: continue all hosts (agent-friendly partial success). In-flight
    /// units still finish; a never-started host stays in the batch results with
    /// `error_code` `not_attempted` and `retryable: true`.
    #[arg(long, global = true, action = ArgAction::SetTrue)]
    pub fail_fast: bool,

    /// Max concurrent SCP file transfers on **one** SSH session (G-O4).
    ///
    /// Default: 1 (serial multi-file, session reuse). Values >1 open parallel
    /// SCP channels on the same session (bounded). Env: not used; CLI only.
    #[arg(
        long,
        global = true,
        value_name = "N",
        value_parser = clap::value_parser!(u16).range(1..=(crate::constants::MAX_CONCURRENCY as i64))
    )]
    pub scp_file_concurrency: Option<u16>,

    /// Subcommand to run.
    #[command(subcommand)]
    pub command: Command,
}

/// Parses CLI arguments.
#[must_use]
pub fn parse_args() -> CliArgs {
    CliArgs::parse()
}

/// Merges local subcommand timeout with global `--timeout` (local wins).
#[must_use]
pub fn effective_timeout(local: Option<u64>, global: Option<u64>) -> Option<u64> {
    local.or(global)
}

/// Merges local/global timeout and refines to [`crate::domain::TimeoutMs`] (G-TYPE-18).
///
/// # Errors
/// Returns domain error text when the effective value is out of range.
pub fn effective_timeout_ms(
    local: Option<u64>,
    global: Option<u64>,
) -> Result<Option<crate::domain::TimeoutMs>, String> {
    match effective_timeout(local, global) {
        None => Ok(None),
        Some(ms) => crate::domain::TimeoutMs::try_new(ms)
            .map(Some)
            .map_err(|e| e.to_string()),
    }
}

/// Maps CLI `--step` strings into refined remote commands (G-TYPE-19).
///
/// # Errors
/// Returns domain error text when any step is empty or contains NUL.
pub fn parse_remote_steps(steps: Vec<String>) -> Result<Vec<crate::domain::RemoteCommand>, String> {
    steps
        .into_iter()
        .map(|s| crate::domain::RemoteCommand::try_new(s).map_err(|e| e.to_string()))
        .collect()
}

/// Installs stderr tracing before clap parse (delegates to [`crate::tracing_setup`]).
#[inline]
pub fn bootstrap_logs() {
    crate::tracing_setup::bootstrap_logs();
}

/// Reloads the tracing filter from CLI flags (delegates to [`crate::tracing_setup`]).
#[inline]
pub fn initialize_logs(args: &CliArgs) {
    crate::tracing_setup::initialize_logs(args.verbose);
}

/// Writes shell completions to stdout.
///
/// GAP-SSH-CLI-003 / G-IO-08: broken pipe (EPIPE) does not panic — returns
/// [`crate::errors::SshCliError::Io`] so `main` exits **141**.
///
/// # Errors
/// Stdout write failures (including `BrokenPipe`).
pub fn generate_completions(shell: Shell) -> Result<()> {
    use clap::CommandFactory;
    use std::io::Write;
    let mut cmd = CliArgs::command();
    let mut buf: Vec<u8> = Vec::new();
    clap_complete::generate(shell, &mut cmd, crate::constants::APP_NAME, &mut buf);
    let mut out = std::io::stdout().lock();
    out.write_all(&buf).and_then(|()| out.flush())?;
    Ok(())
}

pub use discovery::command_tree_json;

/// Renders a man page for `ssh-cli` (G-12 / `clap_mangen`).
///
/// # Errors
/// Returns an I/O error when the man page cannot be rendered into the buffer.
pub fn render_manpage() -> Result<Vec<u8>, std::io::Error> {
    use clap::CommandFactory;
    use std::io::Write;
    let cmd = CliArgs::command();
    let man = clap_mangen::Man::new(cmd);
    let mut buf = Vec::new();
    man.render(&mut buf)?;
    // Ensure trailing newline for POSIX man consumers.
    if !buf.ends_with(b"\n") {
        buf.write_all(b"\n")?;
    }
    Ok(buf)
}

/// Resolves a secret from `--*-stdin` or an argv value into [`secrecy::SecretString`].
///
/// G-SECDEV-01: wrap credentials at the CLI boundary — never forward bare
/// `String` passwords into exec/scp/tunnel/health overrides.
pub(crate) fn read_stdin_if(
    flag: bool,
    value: Option<String>,
) -> Result<Option<secrecy::SecretString>> {
    if flag {
        // C2: `--no-input` refuses stdin declaratively. Without it, an agent that
        // passed `--password-stdin` with nothing piped in would block forever waiting
        // on a human who is not there — the failure mode is a hung process rather than
        // an error, which is the worst outcome for unattended automation.
        //
        // The refusal lives inside `read_secret_stdin` so every caller inherits it;
        // duplicating it here would leave `vps add`/`vps edit` uncovered again.
        Ok(Some(crate::vps::read_secret_stdin()?))
    } else {
        Ok(value.map(secrecy::SecretString::from))
    }
}

/// Reads the SSH password and the key passphrase of one invocation, in this order.
///
/// # Errors
/// Refuses both from stdin, and propagates a failed read.
pub(crate) fn read_auth_secrets(
    auth: &SshAuthArgs,
) -> Result<(Option<secrecy::SecretString>, Option<secrecy::SecretString>)> {
    crate::vps::ensure_single_stdin_secret(&[auth.password_stdin, auth.key_passphrase_stdin])?;
    Ok((
        read_stdin_if(auth.password_stdin, auth.password.clone())?,
        read_stdin_if(auth.key_passphrase_stdin, auth.key_passphrase.clone())?,
    ))
}

pub use process_flags::{is_no_input, lock_wait_ms, set_lock_wait_ms, set_no_input};

pub use dry_run::{
    dry_run_stop, guard_dry_run_supported, is_dry_run, set_dry_run, supports_dry_run,
};

/// Refuses an empty secret on argv (not stdin flags) and warns about any other.
///
/// An empty one is usually a variable that was never set, and `vps edit` would store it
/// over the real secret.
///
/// # Errors
/// [`crate::errors::SshCliError::InvalidArgument`] for an empty secret.
pub(crate) fn check_argv_secrets(args: &CliArgs) -> Result<(), crate::errors::SshCliError> {
    let secrets = argv_secrets(&args.command);
    if secrets.iter().any(|secret| secret.is_empty()) {
        return Err(crate::errors::SshCliError::InvalidArgument(
            "a secret given on the command line is empty; leave the option out, or use \
             `vps edit` with --clear-sudo-password, --clear-su-password or --no-key to \
             remove a stored one"
                .to_owned(),
        ));
    }
    if !secrets.is_empty() {
        crate::output::print_warning(&crate::i18n::t(crate::i18n::Message::PasswordOnArgvWarning));
    }
    Ok(())
}

/// Every secret whose value is on argv.
///
/// G-AUD-08: inspect concrete `Option` fields — never `Debug` string heuristics
/// (`password: None` + any `Some(` elsewhere was a false positive).
fn argv_secrets(command: &Command) -> Vec<&str> {
    let (auth, elevation) = match command {
        Command::Exec { auth, .. }
        | Command::HealthCheck { auth, .. }
        | Command::Tunnel { auth, .. }
        | Command::Scp {
            action: ScpAction::Upload { auth, .. } | ScpAction::Download { auth, .. },
        } => (auth, &None),
        Command::SudoExec {
            auth,
            sudo_password,
            ..
        } => (auth, sudo_password),
        Command::SuExec {
            auth, su_password, ..
        } => (auth, su_password),
        Command::Sftp { action } => (sftp_auth(action), &None),
        Command::Vps { action } => return vps_argv_secrets(action),
        _ => return Vec::new(),
    };
    present([&auth.password, &auth.key_passphrase, elevation])
}

fn present<const N: usize>(secrets: [&Option<String>; N]) -> Vec<&str> {
    secrets.into_iter().flatten().map(String::as_str).collect()
}

fn sftp_auth(action: &SftpAction) -> &SshAuthArgs {
    match action {
        SftpAction::Upload { auth, .. }
        | SftpAction::Download { auth, .. }
        | SftpAction::Ls { auth, .. }
        | SftpAction::Mkdir { auth, .. }
        | SftpAction::Rmdir { auth, .. }
        | SftpAction::Rm { auth, .. }
        | SftpAction::Rename { auth, .. }
        | SftpAction::Stat { auth, .. } => auth,
    }
}

fn vps_argv_secrets(action: &VpsAction) -> Vec<&str> {
    match action {
        VpsAction::Add {
            password,
            key_passphrase,
            sudo_password,
            su_password,
            ..
        }
        | VpsAction::Edit {
            password,
            key_passphrase,
            sudo_password,
            su_password,
            ..
        } => present([password, key_passphrase, sudo_password, su_password]),
        _ => Vec::new(),
    }
}

/// Resolves output format: `--json` global / explicit enum > non-TTY JSON > Text.
///
/// G-AUD-01/12: no `SSH_CLI_FORCE_TEXT` env store — use `--output-format text`.
#[must_use]
pub fn resolve_format(explicit: Option<OutputFormat>) -> OutputFormat {
    if let Some(f) = explicit {
        return f;
    }
    if !std::io::IsTerminal::is_terminal(&std::io::stdout()) {
        OutputFormat::Json
    } else {
        OutputFormat::Text
    }
}

/// Resolves format from global `--json` + `--output-format` (G-AUD-01).
///
/// # Errors
/// Currently always returns `Ok`: `--json` wins over `--output-format`.
pub fn resolve_format_from_cli(
    json: bool,
    explicit: Option<OutputFormat>,
) -> Result<OutputFormat, crate::errors::SshCliError> {
    // G-AUD-01: `--json` always wins (including when tests pass `--output-format text`
    // for human stderr isolation while still requesting JSON success bodies).
    if json {
        return Ok(OutputFormat::Json);
    }
    Ok(resolve_format(explicit))
}

mod dispatch;
pub use dispatch::{dispatch, dispatch_impl};

#[cfg(test)]
mod tests;
