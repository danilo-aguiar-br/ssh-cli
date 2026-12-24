// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe` permitted.
#![forbid(unsafe_code)]
//! Process exit codes aligned with sysexits.h and Unix signal conventions.
//!
//! # Examples
//!
//! ```
//! use ssh_cli::errors::exit_codes;
//!
//! assert_eq!(exit_codes::EX_OK, 0);
//! assert_eq!(exit_codes::EX_PIPE, 141);
//! assert_eq!(exit_codes::EX_SIGINT, 130);
//! assert_eq!(exit_codes::EX_SIGTERM, 143);
//! assert_eq!(exit_codes::EX_NOPERM, 77);
//! ```

/// Success.
pub const EX_OK: i32 = 0;
/// Generic domain failure.
pub const EX_GENERAL: i32 = 1;
/// Incorrect CLI usage.
pub const EX_USAGE: i32 = 64;
/// Invalid input data.
pub const EX_DATAERR: i32 = 65;
/// Input not found.
pub const EX_NOINPUT: i32 = 66;
/// A required host service is unavailable (OS keyring, secret service).
///
/// G-ERR-R01: these failures used to exit [`EX_DATAERR`], which told an agent the
/// *input* was malformed and that retrying was pointless. A locked keyring is the
/// opposite: the argv is fine and the very same invocation succeeds once the
/// service is up, so it is classified transient.
pub const EX_UNAVAILABLE: i32 = 69;
/// Internal software failure with no user-fixable input (CSPRNG unavailable).
///
/// G-ERR-R01: distinct from [`EX_UNAVAILABLE`] because waiting does not help —
/// nothing the caller can change makes the next attempt succeed.
pub const EX_SOFTWARE: i32 = 70;
/// Cannot create output.
pub const EX_CANTCREAT: i32 = 73;
/// I/O error.
pub const EX_IOERR: i32 = 74;
/// Permission denied.
pub const EX_NOPERM: i32 = 77;
/// Terminated by SIGHUP (the terminal closed).
pub const EX_SIGHUP: i32 = 129;
/// Terminated by SIGINT (Ctrl+C).
pub const EX_SIGINT: i32 = 130;
/// Broken pipe on stdout (128 + SIGPIPE=13) — agent/pipe consumers closed early.
pub const EX_PIPE: i32 = 141;
/// Terminated by SIGTERM.
pub const EX_SIGTERM: i32 = 143;

// Compile-time invariants for sysexits-aligned codes.
const _: () = assert!(EX_OK == 0);
const _: () = assert!(EX_USAGE == 64);
const _: () = assert!(EX_UNAVAILABLE == 69);
const _: () = assert!(EX_SOFTWARE == 70);
const _: () = assert!(EX_PIPE == 141);
const _: () = assert!(EX_SIGHUP == 129);
const _: () = assert!(EX_SIGINT == 130);
const _: () = assert!(EX_SIGTERM == 143);
