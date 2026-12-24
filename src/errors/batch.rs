// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe` permitted.
#![forbid(unsafe_code)]
//! Outcome of a multi-host fan-out: one verdict per failed host, and the batch result.

use super::{SshCliError, SshCliResult};

/// What made one host of a fan-out fail, and whether repeating only that host may help.
///
/// Every batch envelope reports it as `error_code` and `retryable` next to `error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostVerdict {
    /// Same stable codes as [`SshCliError::error_code`], plus `not_attempted`.
    pub error_code: &'static str,
    /// Whether the same invocation may succeed for this host.
    pub retryable: bool,
}

impl HostVerdict {
    /// `--fail-fast` stopped the fan-out before this host, so nothing ran there.
    pub const NOT_ATTEMPTED: Self = Self {
        error_code: "not_attempted",
        retryable: true,
    };

    /// A signal stopped the work: whoever sent it does not want a repetition.
    pub const CANCELLED: Self = Self {
        error_code: "cancelled",
        retryable: false,
    };

    /// The remote command ran and exited with a non-zero status.
    pub const COMMAND_FAILED: Self = Self {
        error_code: "command_failed",
        retryable: false,
    };

    /// Verdict of a typed error.
    #[must_use]
    pub fn of(err: &SshCliError) -> Self {
        Self {
            error_code: err.error_code(),
            retryable: err.is_retryable(),
        }
    }

    /// Verdict of an error that travelled through `anyhow`.
    #[must_use]
    pub fn of_anyhow(err: &anyhow::Error) -> Self {
        for cause in err.chain() {
            if let Some(typed) = cause.downcast_ref::<SshCliError>() {
                return Self::of(typed);
            }
            if let Some(domain) = cause.downcast_ref::<crate::domain::DomainError>() {
                return Self::of(&SshCliError::from(domain.clone()));
            }
            if let Some(io) = cause.downcast_ref::<std::io::Error>() {
                return Self {
                    error_code: "io",
                    retryable: super::io_error_is_retryable(io),
                };
            }
        }
        Self {
            error_code: "unexpected",
            retryable: false,
        }
    }

    /// The same verdict when the remote work may have taken effect: never repeat it blindly.
    #[must_use]
    pub fn not_repeatable(self) -> Self {
        Self {
            retryable: false,
            ..self
        }
    }
}

/// Turns a multi-host fan-out tally into the batch outcome.
///
/// Single source for the "N of M failed" verdict. The same eight-line block used to
/// be copy-pasted across the SCP, SFTP, exec and health-check batch paths, each one
/// building a [`SshCliError::Config`] (exit 65) by hand — so a partial fan-out was
/// indistinguishable from corrupt TOML. Callers now report the tally and let this
/// decide.
///
/// `total` must count **every** target the caller was asked to reach, including ones
/// skipped by `--fail-fast`; otherwise the ratio understates the work not done.
///
/// # Errors
/// [`SshCliError::PartialFailure`] when `failed > 0`.
///
/// # Examples
///
/// ```
/// use ssh_cli::errors::{finish_batch, SshCliError};
///
/// assert!(finish_batch(0, 10, "exec").is_ok());
///
/// let err = finish_batch(3, 10, "exec").unwrap_err();
/// assert_eq!(err.exit_code(), ssh_cli::errors::exit_codes::EX_GENERAL);
/// assert_eq!(err.error_code(), "partial_failure");
/// assert!(matches!(err, SshCliError::PartialFailure { failed: 3, total: 10, .. }));
/// ```
pub fn finish_batch(failed: usize, total: usize, op: &'static str) -> SshCliResult<()> {
    if failed == 0 {
        return Ok(());
    }
    Err(SshCliError::PartialFailure { failed, total, op })
}
