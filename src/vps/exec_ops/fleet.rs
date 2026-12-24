// SPDX-License-Identifier: MIT OR Apache-2.0
//! Bounded multi-host exec fan-out (A7 split).
#![forbid(unsafe_code)]
#![allow(unused_imports)]
use super::*;

/// One output stream of a host, joined across its steps.
#[derive(Default)]
struct JoinedStream {
    text: String,
    /// Exact bytes. Starts at the first step that lost information: until then
    /// `text` holds the same bytes, so a second copy would be waste.
    raw: Option<Vec<u8>>,
    /// Some step delivered less than the command wrote.
    truncated: bool,
}

impl JoinedStream {
    fn push(&mut self, text: &str, raw: Option<&[u8]>, truncated: bool) {
        self.truncated |= truncated;
        if raw.is_some() && self.raw.is_none() {
            self.raw = Some(self.text.as_bytes().to_vec());
        }
        if let Some(bytes) = self.raw.as_mut() {
            bytes.extend_from_slice(raw.unwrap_or(text.as_bytes()));
        }
        self.text.push_str(text);
    }
}

/// What one host produced so far, kept even when a later step fails.
#[derive(Default)]
struct HostCapture {
    stdout: JoinedStream,
    stderr: JoinedStream,
    exit_code: Option<i32>,
    /// Exit 127 on step zero stopped the host with steps still pending.
    steps_skipped: bool,
    /// Some command started here, so repeating this host may run it again.
    work_done: bool,
}

impl HostCapture {
    /// Joins the output of one step, whole or cut short.
    fn add_step(&mut self, header: Option<&str>, output: &ExecutionOutput) {
        if let Some(header) = header {
            self.stdout.push(header, None, false);
        }
        self.stdout.push(
            &output.stdout,
            output.stdout_raw.as_deref(),
            output.truncated_stdout,
        );
        self.stderr.push(
            &output.stderr,
            output.stderr_raw.as_deref(),
            output.truncated_stderr,
        );
        // First non-zero wins: it is the step the agent must inspect.
        match (self.exit_code, output.exit_code) {
            (None, code) => self.exit_code = code,
            (Some(0), Some(code)) if code != 0 => self.exit_code = Some(code),
            _ => {}
        }
    }
}

/// Runs every step of one host on an open session, filling `capture` as it goes.
///
/// The caller disconnects on every outcome.
async fn run_host_steps(
    client: &mut dyn SshClientTrait,
    kind: ExecKind,
    vps: &mut VpsRecord,
    labels: &[String],
    capture: &mut HostCapture,
) -> SshCliResult<()> {
    if matches!(kind, ExecKind::Sudo | ExecKind::Su) {
        refuse_elevation_on_windows(client)?;
    }
    let max_out = effective_limit(vps.max_output_chars.wire());
    // Moves the secret out of the record once; each step re-packs from it.
    let elevation = match kind {
        ExecKind::Plain => Elevation::None,
        ExecKind::Sudo => Elevation::Sudo(vps.sudo_password.take()),
        ExecKind::Su => Elevation::Su(
            vps.su_password
                .take()
                .ok_or(SshCliError::SuPasswordMissing)?,
        ),
    };
    client.set_abort_elevation(elevation.clone());
    let multi = labels.len() > 1;
    for (i, raw) in labels.iter().enumerate() {
        // Same rule as the single-host loop: no new command after a cancel.
        if crate::signals::should_stop() {
            return Err(SshCliError::Cancelled);
        }
        let header = multi.then(|| format!("--- step {i}: {raw} ---\n"));
        let output = match client.run_packed(elevation.pack(raw), max_out).await {
            Ok(output) => output,
            Err(e) => {
                capture.work_done |= client.command_started();
                if let Some(partial) = client.take_partial_output() {
                    capture.add_step(header.as_deref(), &partial);
                }
                return Err(e);
            }
        };
        capture.add_step(header.as_deref(), &output);
        capture.work_done = true;
        if output.exit_code.is_none() {
            return Err(SshCliError::ExitStatusMissing);
        }
        if is_step_zero_not_found(i, output.exit_code) {
            capture.steps_skipped = multi;
            break;
        }
    }
    Ok(())
}

/// Multi-host exec/sudo/su with bounded concurrency (I/O-bound SSH).
///
/// Uses [`resolve_host_jobs`] so `--all` and `--hosts` share one gate (G-PAR-31).
pub(crate) async fn run_exec_all(
    selection: &HostSelection,
    command: &str,
    config_override: Option<PathBuf>,
    format: OutputFormat,
    json: bool,
    opts: ExecOptions,
    kind: ExecKind,
) -> Result<()> {
    let path = resolve_config_path(config_override.as_deref())?;
    let file = load(&path)?;
    let jobs = resolve_host_jobs(selection, &file)?;
    let limit = crate::concurrency::effective_limit();
    let cmd_base = command.to_string();
    let path_c = path.clone();
    // G-O6: Arc options — clone Arc per task, not full SecretString bundle by accident.
    let opts_c = std::sync::Arc::new(opts);
    let replace = opts_c.replace_host_key;
    let total_jobs = jobs.len();
    // Kept outside the fan-out so hosts that are never admitted can still be reported
    // by name instead of by task index.
    let job_names: Vec<String> = jobs.iter().map(|(name, _)| name.clone()).collect();

    tracing::info!(
        hosts = jobs.len(),
        max_concurrency = limit,
        fail_fast = crate::concurrency::fail_fast_enabled(),
        kind = ?match kind {
            ExecKind::Plain => "exec",
            ExecKind::Sudo => "sudo-exec",
            ExecKind::Su => "su-exec",
        },
        "multi-host exec fan-out"
    );

    let results = crate::concurrency::map_bounded_with(
        jobs,
        limit,
        move |(name, mut vps)| {
            let cmd_base = cmd_base.clone();
            let path_c = path_c.clone();
            let opts_arc = std::sync::Arc::clone(&opts_c);
            async move {
                let mut opts = (*opts_arc).clone();

                if crate::signals::should_stop() {
                    return HostExecResult {
                        stderr: "cancelled".into(),
                        ..HostExecResult::failed(name, &SshCliError::Cancelled)
                    };
                }
                apply_overrides(&mut vps, opts.take_auth_overrides());
                let cmd = append_description(&cmd_base, opts.description.as_deref());
                if let Err(e) = validate_command_length(&cmd, vps.max_command_chars.wire()) {
                    return HostExecResult::failed(name, &e);
                }
                match kind {
                    ExecKind::Sudo | ExecKind::Su if opts.disable_sudo || vps.disable_sudo => {
                        return HostExecResult::failed(name, &SshCliError::SudoDisabled);
                    }
                    _ => {}
                }
                // G-O3 parity with the single-host paths: run the primary command and
                // every `--step` on the same session instead of silently dropping them.
                let mut labels = step_labels(&cmd, &opts.steps);
                for extra in labels.iter().skip(1) {
                    if let Err(e) = validate_command_length(extra, vps.max_command_chars.wire()) {
                        return HostExecResult::failed(name, &e);
                    }
                }
                let start = std::time::Instant::now();
                let mut capture = HostCapture::default();
                let mut may_still_run = false;
                let run = match connect_vps(&vps, &path_c, replace).await {
                    Ok(mut client) => {
                        // `#` is not a comment in cmd.exe, which would try to run the
                        // description.
                        if client.is_windows_server() {
                            labels = step_labels(&cmd_base, &opts.steps);
                        }
                        let run =
                            run_host_steps(&mut *client, kind, &mut vps, &labels, &mut capture)
                                .await;
                        may_still_run = client.remote_may_still_run();
                        let _ = client.disconnect().await;
                        run
                    }
                    Err(e) => Err(e),
                };
                let duration_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
                let mut stderr = capture.stderr.text;
                let failed_code = capture.exit_code.filter(|code| *code != 0);
                let (exit_code, error, verdict) = match (run, failed_code) {
                    // The step that failed never reported a code, so an earlier zero
                    // must not stand for this host.
                    (Err(e), code) => {
                        let reason = crate::i18n::host_error_text(&e);
                        if stderr.is_empty() {
                            stderr.push_str(&reason);
                        }
                        let mut verdict = HostVerdict::of(&e);
                        if may_still_run || capture.work_done {
                            verdict = verdict.not_repeatable();
                        }
                        (code, Some(reason), Some(verdict))
                    }
                    (Ok(()), Some(code)) => {
                        let mut reason = format!("exit {code}");
                        if capture.steps_skipped {
                            reason.push_str(&crate::i18n::host_phrase(
                                "; remaining steps not run",
                                crate::i18n::Message::HostStepsNotRun,
                            ));
                        }
                        (Some(code), Some(reason), Some(HostVerdict::COMMAND_FAILED))
                    }
                    (Ok(()), None) => (capture.exit_code, None, None),
                };
                HostExecResult {
                    name,
                    ok: error.is_none(),
                    exit_code,
                    stdout: capture.stdout.text,
                    stderr,
                    duration_ms,
                    error,
                    verdict,
                    truncated_stdout: capture.stdout.truncated,
                    truncated_stderr: capture.stderr.truncated,
                    stdout_raw: capture.stdout.raw,
                    stderr_raw: capture.stderr.raw,
                    remote_process_may_be_running: may_still_run,
                }
            }
        },
        |h: &HostExecResult| !h.ok,
    )
    .await;

    let mut host_results = Vec::with_capacity(total_jobs.max(results.len()));
    let mut seen = std::collections::BTreeSet::new();
    for r in results {
        // A join error is still that host's outcome: report it under the real name so
        // the agent can act on it, not under an opaque task index.
        let name = job_names
            .get(r.index)
            .cloned()
            .unwrap_or_else(|| format!("task-{}", r.index));
        match r.outcome {
            Ok(h) => {
                seen.insert(r.index);
                host_results.push(h);
            }
            Err(e) if e.is_panic() => std::panic::resume_unwind(e.into_panic()),
            // Not a panic, so a second signal cancelled the task. That may cut the
            // abort short, and then nothing proves that the remote command ended.
            Err(_) => {
                seen.insert(r.index);
                host_results.push(HostExecResult {
                    remote_process_may_be_running: true,
                    ..HostExecResult::failed(name, &SshCliError::Cancelled)
                });
            }
        }
    }
    // G-O1: every requested host must appear with an explicit state. Hosts that were
    // never admitted (fail-fast or cooperative cancel) are reported by their real name
    // as "not attempted", so the agent can tell them apart from hosts that ran and
    // failed — the old synthetic `skipped-{i}` entries hid which target was skipped.
    for (i, name) in job_names.iter().enumerate() {
        if !seen.contains(&i) {
            host_results.push(HostExecResult::not_attempted(name.clone()));
        }
    }

    let as_json = format == OutputFormat::Json || json;
    if let Err(e) = output::print_exec_batch(&host_results, limit, as_json) {
        crate::json_wire::set_remote_work_done();
        return Err(e.into());
    }
    // Denominator is every host asked for, including the ones never attempted.
    let failed = host_results.iter().filter(|h| !h.ok).count();
    finish_batch(failed, total_jobs, "exec")?;
    Ok(())
}
