// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SFTP-07 / G-SFTP-12: SFTP clap surface extracted from cli/mod (SRP).
#![forbid(unsafe_code)]
//! Clap types for `ssh-cli sftp …`.

use super::help_text::{
    SFTP_DOWNLOAD_EXAMPLES, SFTP_LS_EXAMPLES, SFTP_MKDIR_EXAMPLES, SFTP_RENAME_EXAMPLES,
    SFTP_RMDIR_EXAMPLES, SFTP_RM_EXAMPLES, SFTP_STAT_EXAMPLES, SFTP_UPLOAD_EXAMPLES,
};
use super::SshAuthArgs;
use clap::{ArgAction, Subcommand};

/// Actions of the `sftp` subcommand (SFTP v3 subsystem).
#[derive(Debug, Subcommand)]
pub enum SftpAction {
    /// Uploads a local file or tree to the remote host via SFTP.
    #[command(after_long_help = SFTP_UPLOAD_EXAMPLES)]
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
        /// Paths: `VPS LOCAL REMOTE`, multi-file `VPS LOCAL... REMOTE_DIR`, or fleet `--all`/`--hosts` `LOCAL REMOTE`.
        #[arg(num_args = 0.., value_names = ["VPS", "LOCAL", "REMOTE"])]
        target: Vec<String>,
        /// Recursively upload a local directory tree (no symlink follow).
        #[arg(short = 'r', long, action = ArgAction::SetTrue)]
        recursive: bool,
        /// SSH authentication overrides.
        #[command(flatten)]
        auth: SshAuthArgs,
        /// Deadline in milliseconds for the connection, and again for each file.
        #[arg(long, value_name = "MS")]
        timeout: Option<u64>,
        /// JSON output (from global `--json`).
        #[arg(from_global)]
        json: bool,
    },

    /// Downloads a remote file or tree to the local host via SFTP.
    #[command(after_long_help = SFTP_DOWNLOAD_EXAMPLES)]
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
        /// Paths: `VPS REMOTE LOCAL`, multi-file forms, or fleet `--all`/`--hosts` `REMOTE LOCAL`.
        #[arg(num_args = 0.., value_names = ["VPS", "REMOTE", "LOCAL"])]
        target: Vec<String>,
        /// Recursively download a remote directory tree (no symlink follow).
        #[arg(short = 'r', long, action = ArgAction::SetTrue)]
        recursive: bool,
        /// SSH authentication overrides.
        #[command(flatten)]
        auth: SshAuthArgs,
        /// Deadline in milliseconds for the connection, and again for each file.
        #[arg(long, value_name = "MS")]
        timeout: Option<u64>,
        /// JSON output (from global `--json`).
        #[arg(from_global)]
        json: bool,
    },

    /// Lists a remote directory.
    #[command(after_long_help = SFTP_LS_EXAMPLES)]
    Ls {
        /// VPS name.
        vps_name: String,
        /// Remote directory path.
        remote: String,
        /// SSH authentication overrides.
        #[command(flatten)]
        auth: SshAuthArgs,
        /// Timeout override in milliseconds.
        #[arg(long, value_name = "MS")]
        timeout: Option<u64>,
        /// JSON output (from global `--json`).
        #[arg(from_global)]
        json: bool,
    },

    /// Creates a remote directory.
    #[command(after_long_help = SFTP_MKDIR_EXAMPLES)]
    Mkdir {
        /// VPS name.
        vps_name: String,
        /// Remote directory path.
        remote: String,
        /// SSH authentication overrides.
        #[command(flatten)]
        auth: SshAuthArgs,
        /// Timeout override in milliseconds.
        #[arg(long, value_name = "MS")]
        timeout: Option<u64>,
        /// JSON output (from global `--json`).
        #[arg(from_global)]
        json: bool,
    },

    /// Removes an empty remote directory.
    #[command(after_long_help = SFTP_RMDIR_EXAMPLES)]
    Rmdir {
        /// VPS name.
        vps_name: String,
        /// Remote directory path.
        remote: String,
        /// SSH authentication overrides.
        #[command(flatten)]
        auth: SshAuthArgs,
        /// Timeout override in milliseconds.
        #[arg(long, value_name = "MS")]
        timeout: Option<u64>,
        /// JSON output (from global `--json`).
        #[arg(from_global)]
        json: bool,
    },

    /// Removes a remote file.
    #[command(after_long_help = SFTP_RM_EXAMPLES)]
    Rm {
        /// VPS name.
        vps_name: String,
        /// Remote file path.
        remote: String,
        /// SSH authentication overrides.
        #[command(flatten)]
        auth: SshAuthArgs,
        /// Timeout override in milliseconds.
        #[arg(long, value_name = "MS")]
        timeout: Option<u64>,
        /// JSON output (from global `--json`).
        #[arg(from_global)]
        json: bool,
    },

    /// Shows metadata for a remote path.
    #[command(after_long_help = SFTP_STAT_EXAMPLES)]
    Stat {
        /// VPS name.
        vps_name: String,
        /// Remote path.
        remote: String,
        /// SSH authentication overrides.
        #[command(flatten)]
        auth: SshAuthArgs,
        /// Timeout override in milliseconds.
        #[arg(long, value_name = "MS")]
        timeout: Option<u64>,
        /// JSON output (from global `--json`).
        #[arg(from_global)]
        json: bool,
    },

    /// Renames a remote path.
    #[command(after_long_help = SFTP_RENAME_EXAMPLES)]
    Rename {
        /// VPS name.
        vps_name: String,
        /// Current remote path.
        from: String,
        /// New remote path.
        to: String,
        /// SSH authentication overrides.
        #[command(flatten)]
        auth: SshAuthArgs,
        /// Timeout override in milliseconds.
        #[arg(long, value_name = "MS")]
        timeout: Option<u64>,
        /// JSON output (from global `--json`).
        #[arg(from_global)]
        json: bool,
    },
}
