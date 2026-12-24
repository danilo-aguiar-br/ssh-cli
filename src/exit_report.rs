// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe` permitted.
#![forbid(unsafe_code)]
//! Last step of an invocation: prints its error and picks the exit code of the process.

use crate::errors::SshCliError;
use crate::{errors, i18n, json_wire, output, signals};
use anyhow::Result;

/// Prints a product error envelope and returns its exit code.
///
/// The code of a received signal wins over the one of the error, in the envelope too.
fn emit_resolved_ssh_error(ssh_err: &SshCliError, wants_json: bool) -> i32 {
    let code = signals::signal_exit_code().unwrap_or_else(|| ssh_err.exit_code());
    let remote = match ssh_err {
        SshCliError::CommandFailed { exit_code, .. } => Some(*exit_code),
        _ => None,
    };
    if wants_json {
        // Envelope DTO owns the message String (required by serde).
        // G-RETRY / G-ERR-08: error_code + error_class + retryable.
        let _ = output::print_error_envelope(
            code,
            ssh_err.error_code(),
            &ssh_err.to_string(),
            remote,
            ssh_err.classify(),
            ssh_err.is_retryable(),
            ssh_err.suggestion(),
        );
    } else if let Some(localized) = i18n::localized_error_text(ssh_err) {
        // B2: human branch only. The JSON envelope above deliberately keeps the
        // English Display, because agents parse `error_code`, never prose.
        let _ = output::print_error(&localized);
    } else {
        // G-MAC-01: Display via write_fmt — no temporary String.
        // Reached for error codes without a translation (json, toml_*, …).
        let _ = output::print_error_fmt(format_args!("{ssh_err}"));
    }
    if !wants_json {
        // Same order as the envelope: a live process is the more urgent thing to check.
        if json_wire::remote_may_still_run() {
            output::print_warning(&i18n::t(i18n::Message::RemoteMayStillRun));
        } else if json_wire::remote_work_done() {
            output::print_warning(&i18n::t(i18n::Message::WorkMayBeDone));
        }
    }
    let _ = std::io::Write::flush(&mut std::io::stderr());
    code
}

/// Reports, on the signal path, a remote command whose end was never confirmed.
fn emit_unconfirmed_abort(code: i32) {
    if output::wants_json_errors() {
        // `code` is the signal's own, so it is passed in instead of `err.exit_code()`.
        let err = SshCliError::Cancelled;
        let _ = output::print_error_envelope(
            code,
            err.error_code(),
            &err.to_string(),
            None,
            err.classify(),
            err.is_retryable(),
            err.suggestion(),
        );
    } else {
        output::print_warning(&i18n::t(i18n::Message::RemoteMayStillRun));
    }
    let _ = std::io::Write::flush(&mut std::io::stderr());
}

/// Maps a [`run`](crate::run) / [`run_with_args`](crate::run_with_args) result to a
/// sysexits-aligned exit code.
///
/// Side effect: on domain errors (and not signal/pipe), prints the human or
/// JSON error envelope to stderr via [`output`] (same contract as the binary).
/// A signal stays silent unless it left something to check on the server: a command that
/// may still be running, or a file that an upload may have cut.
///
/// Prefer this from `main` so exit policy stays in the library (G-IO-11).
///
/// Recovers [`errors::SshCliError`] and bare [`crate::domain::DomainError`]
/// that bubbled through `anyhow` without the product wrapper (R-04 / R-14).
///
/// # Examples
///
/// ```
/// use ssh_cli::{errors::exit_codes, resolve_exit_code};
///
/// assert_eq!(resolve_exit_code(Ok(())), exit_codes::EX_OK);
/// ```
#[must_use]
pub fn resolve_exit_code(result: Result<()>) -> i32 {
    match result {
        Ok(()) => signals::signal_exit_code().unwrap_or(errors::exit_codes::EX_OK),
        Err(e) => {
            if let Some(sig) = signals::signal_exit_code() {
                if json_wire::remote_may_still_run() {
                    emit_unconfirmed_abort(sig);
                } else if let Some(cut @ SshCliError::UploadUnfinished(_)) = e.downcast_ref() {
                    return emit_resolved_ssh_error(cut, output::wants_json_errors());
                }
                return sig;
            }
            if errors::anyhow_is_broken_pipe(&e) {
                return errors::exit_codes::EX_PIPE;
            }
            let wants_json = output::wants_json_errors();
            if let Some(ssh_err) = e.downcast_ref::<SshCliError>() {
                return emit_resolved_ssh_error(ssh_err, wants_json);
            }
            if let Some(domain) = e.downcast_ref::<crate::domain::DomainError>() {
                let ssh_err = SshCliError::from(domain.clone());
                return emit_resolved_ssh_error(&ssh_err, wants_json);
            }
            // Walk the chain for DomainError / SshCliError nested under context.
            for cause in e.chain().skip(1) {
                if let Some(ssh_err) = cause.downcast_ref::<SshCliError>() {
                    return emit_resolved_ssh_error(ssh_err, wants_json);
                }
                if let Some(domain) = cause.downcast_ref::<crate::domain::DomainError>() {
                    let ssh_err = SshCliError::from(domain.clone());
                    return emit_resolved_ssh_error(&ssh_err, wants_json);
                }
            }
            // D15: `src/output/emit.rs` returns `io::Result`, and 28 product call
            // sites propagate it with a bare `?` into `anyhow::Result`. The result
            // was that one identical failure reported two different contracts:
            // `schema` mapped it and exited 74 with `error_code: "io"`, while
            // `commands` and `vps export` leaked it here and exited 1 with
            // `error_code: "unexpected"`. Measured with `> /dev/full` (ENOSPC).
            //
            // Classifying at this seam fixes every call site at once and keeps
            // `emit.rs` on `io::Result`, which is the honest type for a writer.
            // The original error is moved out whole, because its class may sit in the
            // system code or in an error it wraps.
            let e = match e.downcast::<std::io::Error>() {
                Ok(io_err) => {
                    return emit_resolved_ssh_error(&SshCliError::Io(io_err), wants_json);
                }
                Err(e) => e,
            };
            // Wrapped by another typed error it can only be borrowed, so it is rebuilt.
            for cause in e.chain() {
                if let Some(io_err) = cause.downcast_ref::<std::io::Error>() {
                    let rebuilt = match io_err.raw_os_error() {
                        Some(code) => std::io::Error::from_raw_os_error(code),
                        None => std::io::Error::new(io_err.kind(), io_err.to_string()),
                    };
                    return emit_resolved_ssh_error(&SshCliError::Io(rebuilt), wants_json);
                }
            }
            let code = errors::exit_codes::EX_GENERAL;
            if wants_json {
                let _ = output::print_error_envelope(
                    code,
                    "unexpected",
                    &e.to_string(),
                    None,
                    errors::ErrorClass::Permanent,
                    false,
                    Some("unexpected non-domain error; do not blind-retry"),
                );
            } else {
                // C2: the untyped branch is localized too. B2 wired every typed
                // `SshCliError` through i18n and left this one printing the raw
                // English `anyhow` chain under `--lang pt-BR`. Only the label is
                // translated; the chain itself stays verbatim so no diagnostic
                // detail is lost.
                let _ = output::print_error(&i18n::localized_unexpected_text(&e.to_string()));
            }
            let _ = std::io::Write::flush(&mut std::io::stderr());
            code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::errors::exit_codes;

    #[test]
    fn resolve_ok_is_ex_ok_without_signal() {
        // If a prior test left signal flags set, signal_exit_code wins — only
        // assert the pure Ok path when no signal is active.
        if signals::signal_exit_code().is_none() {
            assert_eq!(resolve_exit_code(Ok(())), exit_codes::EX_OK);
        }
    }

    #[test]
    fn resolve_broken_pipe_is_141() {
        let err = SshCliError::Io(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "pipe"));
        // Prefer signal exit if a concurrent test set flags; otherwise EPIPE.
        let code = resolve_exit_code(Err(err.into()));
        assert!(
            code == exit_codes::EX_PIPE
                || code == exit_codes::EX_SIGHUP
                || code == exit_codes::EX_SIGINT
                || code == exit_codes::EX_SIGTERM,
            "unexpected exit code {code}"
        );
    }

    #[test]
    fn resolve_auth_failed_is_77_without_signal() {
        if signals::signal_exit_code().is_some() {
            return;
        }
        let code = resolve_exit_code(Err(SshCliError::AuthenticationFailed.into()));
        assert_eq!(code, exit_codes::EX_NOPERM);
    }

    #[test]
    fn resolve_bare_domain_error_is_usage_not_unexpected() {
        if signals::signal_exit_code().is_some() {
            return;
        }
        let d = crate::domain::DomainError::new(
            "vps_auth",
            "primary auth methods are mutually exclusive",
        );
        let code = resolve_exit_code(Err(anyhow::Error::new(d)));
        assert_eq!(code, exit_codes::EX_USAGE);
    }
}
