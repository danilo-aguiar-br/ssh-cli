// SPDX-License-Identifier: MIT OR Apache-2.0
//! Multi-host exec batch emitter, split out of `batch.rs` for the line budget.
#![forbid(unsafe_code)]

use super::sanitize::escape_untrusted;
use super::{is_quiet, print_warning_fmt, report_json_serialize_error};
use crate::domain::BatchRunId;
use crate::i18n::{t, Message};
use crate::json_wire::{self, ExecBatchJson, ExecHostJson};
use crate::vps::HostExecResult;
use std::io::{self, Write};

/// Prints multi-host exec results (text or single-root JSON batch).
///
/// In text mode each host whose output had bytes outside UTF-8 also gets one localized
/// warning on stderr, after the results.
///
/// # Errors
/// Serialization or stdout I/O.
pub fn print_exec_batch(
    results: &[HostExecResult],
    max_concurrency: usize,
    json: bool,
) -> io::Result<()> {
    if json {
        let batch_run_id = BatchRunId::new().to_string_canonical();
        let v = ExecBatchJson {
            event: "exec-batch".into(),
            batch_run_id,
            max_concurrency: u32::try_from(max_concurrency).unwrap_or(u32::MAX),
            results: results.iter().map(ExecHostJson::from).collect(),
        };
        return match json_wire::print_json_line(&v) {
            Ok(()) => Ok(()),
            Err(e) => {
                report_json_serialize_error(&e);
                Err(e)
            }
        };
    }
    if is_quiet() {
        return Ok(());
    }
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    writeln!(
        out,
        "exec --all (max_concurrency={max_concurrency}, hosts={})",
        results.len()
    )?;
    for h in results {
        let status = if h.ok { "ok" } else { "ERR" };
        write!(
            out,
            "  {status}  {}  exit={:?}  {}ms",
            escape_untrusted(&h.name),
            h.exit_code,
            h.duration_ms
        )?;
        if h.remote_process_may_be_running {
            write!(
                out,
                "  {}: {}",
                t(Message::WarningPrefix),
                t(Message::RemoteMayStillRun)
            )?;
        }
        writeln!(out)?;
        if !h.stdout.is_empty() {
            for line in h.stdout.lines() {
                writeln!(out, "    | {line}")?;
            }
        }
        if !h.stderr.is_empty() {
            for line in h.stderr.lines() {
                writeln!(out, "    ! {line}")?;
            }
        }
        if h.truncated_stdout {
            writeln!(out, "    (stdout was truncated)")?;
        }
        if h.truncated_stderr {
            writeln!(out, "    (stderr was truncated)")?;
        }
        // A bare `exit N` is already in the status line, and a host that failed before
        // any output carries the same text in `stderr`.
        let status_error = h.exit_code.map(|code| format!("exit {code}"));
        if let Some(error) = &h.error {
            if *error != h.stderr && status_error.as_ref() != Some(error) {
                for line in error.lines() {
                    writeln!(out, "    ! {}", escape_untrusted(line))?;
                }
            }
        }
    }
    out.flush()?;
    for h in results {
        if h.stdout_raw.is_some() || h.stderr_raw.is_some() {
            print_warning_fmt(format_args!(
                "{}: {}",
                escape_untrusted(&h.name),
                t(Message::OutputNotUtf8)
            ));
        }
    }
    Ok(())
}
