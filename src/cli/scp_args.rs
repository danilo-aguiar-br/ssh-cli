// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SFTP-R12: SCP clap surface extracted from cli/mod (SRP; parity with sftp_args).
#![forbid(unsafe_code)]
//! Clap types for `ssh-cli scp …` (regular files only).

use super::help_text::{SCP_DOWNLOAD_EXAMPLES, SCP_UPLOAD_EXAMPLES};
use super::SshAuthArgs;
use clap::{ArgAction, Subcommand};

/// Actions of the `scp` subcommand (regular files only; no `-r`).
///
/// Directory trees use [`super::SftpAction`] (`ssh-cli sftp … --recursive`).
#[derive(Debug, Subcommand)]
pub enum ScpAction {
    /// Uploads a local file to the remote host (regular files only).
    #[command(after_long_help = SCP_UPLOAD_EXAMPLES)]
    Upload {
        /// Upload to every registered host (bounded concurrency).
        #[arg(long, action = ArgAction::SetTrue, conflicts_with = "hosts")]
        all: bool,
        /// Comma-separated host subset (bounded fan-out).
        #[arg(long, value_name = "LIST", conflicts_with = "all")]
        hosts: Option<String>,
        /// Named source slot (repeatable). Pairs with `--dest`; never remaps a positional.
        #[arg(long = "src", value_name = "PATH", action = ArgAction::Append)]
        src: Vec<String>,
        /// Named destination slot. Always a directory, whatever the source count.
        #[arg(long = "dest", value_name = "DIR")]
        dest: Option<String>,
        /// Paths: `VPS LOCAL REMOTE`, or `VPS LOCAL... REMOTE_DIR` (multi-file, one session),
        /// or with `--all`/`--hosts`: `LOCAL REMOTE` (one file only — more sources need `--src`/`--dest`).
        #[arg(num_args = 0.., value_names = ["VPS", "LOCAL", "REMOTE"])]
        target: Vec<String>,
        /// SSH authentication overrides (password/key/passphrase).
        #[command(flatten)]
        auth: SshAuthArgs,
        /// Deadline in milliseconds for the connection, and again for each file.
        #[arg(long, value_name = "MS")]
        timeout: Option<u64>,
        /// JSON output (from global `--json`).
        #[arg(from_global)]
        json: bool,
    },

    /// Downloads a remote file to the local host (regular files only).
    #[command(after_long_help = SCP_DOWNLOAD_EXAMPLES)]
    Download {
        /// Download from every registered host (bounded concurrency).
        #[arg(long, action = ArgAction::SetTrue, conflicts_with = "hosts")]
        all: bool,
        /// Comma-separated host subset (bounded fan-out).
        #[arg(long, value_name = "LIST", conflicts_with = "all")]
        hosts: Option<String>,
        /// Named source slot (repeatable). Pairs with `--dest`; never remaps a positional.
        #[arg(long = "src", value_name = "PATH", action = ArgAction::Append)]
        src: Vec<String>,
        /// Named destination slot. Always a directory, whatever the source count.
        #[arg(long = "dest", value_name = "DIR")]
        dest: Option<String>,
        /// Paths: `VPS REMOTE LOCAL`, or `VPS REMOTE... LOCAL_DIR` (multi-file, one session),
        /// or with `--all`/`--hosts`: `REMOTE LOCAL` (one file only — more sources need `--src`/`--dest`).
        #[arg(num_args = 0.., value_names = ["VPS", "REMOTE", "LOCAL"])]
        target: Vec<String>,
        /// SSH authentication overrides (password/key/passphrase).
        #[command(flatten)]
        auth: SshAuthArgs,
        /// Deadline in milliseconds for the connection, and again for each file.
        #[arg(long, value_name = "MS")]
        timeout: Option<u64>,
        /// JSON output (from global `--json`).
        #[arg(from_global)]
        json: bool,
    },
}
