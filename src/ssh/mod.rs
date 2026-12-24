// SPDX-License-Identifier: MIT OR Apache-2.0
// G-UNSAFE-01 / G-SECDEV-05: pure module — no `unsafe`.
#![forbid(unsafe_code)]
//! SSH engine via `russh`.
//!
//! - `client`: one-shot connection, password/key/agent auth, exec with timeout and
//!   abort through the SSH connection itself
//! - `known_hosts`: TOFU fingerprints under XDG
//! - `packing`: safe sudo/su packing for one-shot automation
//! - `key_material`: private-key permissions + weak-RSA policy (G-SSH-03/07)
//! - `client_handler` / `client_connect`: host-key TOFU + auth chain (G-SSH-01/04/06)
//! - `remote_platform`: server family from the SSH identification line
//! - `remote_abort`: ends a command that timed out or was cancelled, and proves it
//! - `remote_processes`: finds the processes of that command in a server listing
//!
//! ## Features
//!
//! The concrete [`SshClient`] is feature-gated:
//! - **`ssh-real`** (default): real client via `russh`
//! - without default features: stub that fails connect with a clear error

pub mod client;
#[cfg(feature = "ssh-real")]
pub(crate) mod client_connect;
#[cfg(feature = "ssh-real")]
pub(crate) mod client_handler;
#[cfg(feature = "ssh-real")]
pub(crate) mod connect;
pub mod connection;
#[cfg(feature = "ssh-real")]
pub(crate) mod key_material;
pub mod known_hosts;
/// Check of a local file while it is sent.
#[cfg(feature = "ssh-real")]
pub(crate) mod local_read;
pub mod packing;
#[cfg(feature = "ssh-real")]
pub(crate) mod partial_file;
/// Password that waits for a sign of the server.
#[cfg(feature = "ssh-real")]
pub(crate) mod password_gate;
#[cfg(feature = "ssh-real")]
pub(crate) mod remote_abort;
pub(crate) mod remote_platform;
#[cfg(feature = "ssh-real")]
pub(crate) mod remote_processes;
/// Channel of one remote `scp` (feature `ssh-real`).
#[cfg(feature = "ssh-real")]
pub(crate) mod scp_channel;
/// SCP protocol, without any channel (always available).
pub(crate) mod scp_wire;
pub(crate) mod session_io;
/// Listing of remote folders, limited while the names arrive.
#[cfg(feature = "ssh-real")]
pub(crate) mod sftp_list;
/// Pure remote path validation (G-SFTP-06/16).
pub(crate) mod sftp_path;
/// SFTP subsystem session + stream ops (G-SFTP; feature `ssh-real`).
#[cfg(feature = "ssh-real")]
pub(crate) mod sftp_session;
/// Recursive copies over one SFTP session.
#[cfg(feature = "ssh-real")]
pub(crate) mod sftp_tree;
/// SFTP list/stat DTOs (always available).
pub(crate) mod sftp_types;
/// Upload of one file under a temporary name.
#[cfg(feature = "ssh-real")]
pub(crate) mod sftp_upload;

pub use sftp_types::{SftpListEntry, SftpStat};

pub use client::ExecutionOutput;
/// SSH client type (real or stub depending on feature `ssh-real`).
#[cfg_attr(docsrs, doc(cfg(feature = "ssh-real")))]
pub use client::SshClient;
pub use connection::ConnectionConfig;
pub use packing::{
    append_description, escape_shell_single_quotes, pack_su, pack_sudo, remote_abort_pattern,
};
pub use session_io::truncate_utf8;
