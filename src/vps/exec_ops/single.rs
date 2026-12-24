// SPDX-License-Identifier: MIT OR Apache-2.0
//! Single-host exec and the shared multi-step engine (A7 split).
#![forbid(unsafe_code)]
#![allow(unused_imports)]
use super::*;

/// Runs a shell command on one VPS or a multi-host selection (bounded).
///
/// Workload: **I/O-bound** SSH. Multi-host (`All` / `Named`) uses
/// [`crate::concurrency::map_bounded`]. Batch JSON when [`HostSelection::is_batch`].
///
/// # Errors
/// Returns an error when the run is cancelled, a host cannot be resolved, the connection or
/// authentication fails, the output cannot be written, or the command exits non-zero.
pub async fn run_exec(
    selection: HostSelection,
    command: &str,
    config_override: Option<PathBuf>,
    format: OutputFormat,
    json: bool,
    mut opts: ExecOptions,
) -> Result<()> {
    if crate::signals::should_stop() {
        return Err(cancelled_err());
    }
    if selection.is_batch() {
        return run_exec_all(
            &selection,
            command,
            config_override,
            format,
            json,
            opts,
            ExecKind::Plain,
        )
        .await;
    }
    let vps_name = expect_single(selection)?;
    // GAP-SSH-EXEC-ENVELOPE-002: capture the identity before the name is consumed by
    // the registry lookup, so every emitted event can name its own target.
    let target = crate::json_wire::ExecTarget::new(vps_name.clone(), opts.target_source);
    let path = resolve_config_path(config_override.as_deref())?;
    let mut file = load(&path)?;
    // Move the record out of the local map (file is discarded after connect setup).
    let mut vps = file
        .hosts
        .remove(&vps_name)
        .ok_or(SshCliError::VpsNotFound(vps_name))?;
    // GAP-SSH-EXEC-ENVELOPE-002: publish the target only once the lookup succeeded,
    // so every failure from here on names its host. Publishing before the `?` above
    // would make a `VpsNotFound` envelope claim a host it never resolved.
    crate::json_wire::set_resolved_target(&target);

    apply_overrides(&mut vps, opts.take_auth_overrides());
    let cmd = append_description(command, opts.description.as_deref());
    validate_command_length(&cmd, vps.max_command_chars.wire())?;
    for s in &opts.steps {
        validate_command_length(s.as_str(), vps.max_command_chars.wire())?;
    }
    let client = connect_vps(&vps, &path, opts.replace_host_key).await?;
    // `#` is not a comment in cmd.exe, which would try to run the description.
    let sent = if client.is_windows_server() {
        command
    } else {
        cmd.as_str()
    };
    run_exec_with_client_steps(&vps, sent, &opts.steps, client, format, json, &target).await
}

/// Testable version of `run_exec`.
///
/// # Errors
/// Returns `SshCliError::CommandFailed` when the command exits non-zero, and an error when
/// the output cannot be written.
pub async fn run_exec_with_client(
    vps: &VpsRecord,
    command: &str,
    client: Box<dyn SshClientTrait>,
    format: OutputFormat,
    json: bool,
) -> Result<()> {
    let target =
        crate::json_wire::ExecTarget::new(vps.name.as_str(), crate::json_wire::TargetSource::Argv);
    run_exec_with_client_steps(vps, command, &[], client, format, json, &target).await
}

/// Builds `primary + --step …` as raw command strings (description only on the primary).
pub(crate) fn step_labels(command: &str, steps: &[crate::domain::RemoteCommand]) -> Vec<String> {
    let mut out = Vec::with_capacity(1 + steps.len());
    out.push(command.to_owned());
    out.extend(steps.iter().map(|s| s.as_str().to_owned()));
    out
}

/// Prints what one step produced: one JSON document, or one text block.
///
/// `step` is the index and the command as the caller typed it. It is set only when
/// the run has several steps, because a single step emits a plain document (G8).
fn emit_step(
    output: &ExecutionOutput,
    step: Option<(usize, &str)>,
    as_json: bool,
    target: &crate::json_wire::ExecTarget,
) -> std::io::Result<()> {
    match step {
        None if as_json => crate::output::print_execution_output_json(output, target),
        None => crate::output::print_execution_output(output),
        Some((i, command)) if as_json => {
            let mut v =
                serde_json::to_value(crate::json_wire::ExecutionJson::with_target(output, target))
                    .unwrap_or_else(|_| serde_json::json!({}));
            if let Some(obj) = v.as_object_mut() {
                obj.insert("step".into(), serde_json::json!(i));
                obj.insert("command".into(), serde_json::json!(command));
            }
            crate::output::print_json_value(&v)
        }
        Some((i, command)) => {
            crate::output::write_line_fmt(format_args!("--- step {i}: {command} ---"))?;
            crate::output::print_execution_output(output)
        }
    }
}

/// G-O3: runs every step on **one** SSH session, then disconnects.
///
/// `labels` are the commands as the caller typed them; `elevation` turns each one
/// into what goes over the channel, so output still shows the command the user wrote.
///
/// Shared by `exec`, `sudo-exec` and `su-exec`: the elevated paths used to ignore
/// `--step` entirely and still exit 0, which reported a partial run as a full one.
/// Every step is executed here, the first non-zero exit is remembered, and the
/// remaining steps still run so their output is not lost.
///
/// One exception, and it is a security one: exit **127 on step zero** aborts the
/// batch immediately (GAP-SSH-EXEC-ARGC-001 rule 6). That code on the first step is
/// the fingerprint of a host name having been promoted to a command, so continuing
/// would run the remaining steps against a machine the caller never designated.
/// Every other non-zero exit, at any index, keeps the run-everything contract.
///
/// A step cut short by the deadline, a lost session or a signal still prints what it
/// had written before the error is returned. So does a step that ended without an exit
/// status, which also stops the run: nothing tells whether it worked.
///
/// Once a command has finished, any later failure marks the remote work as done, so the
/// error envelope never offers to run the finished steps again.
pub(crate) async fn run_steps(
    vps: &VpsRecord,
    labels: Vec<String>,
    elevation: Elevation,
    mut client: Box<dyn SshClientTrait>,
    format: OutputFormat,
    json: bool,
    target: &crate::json_wire::ExecTarget,
) -> Result<()> {
    if crate::signals::should_stop() {
        return Err(cancelled_err());
    }
    if !matches!(elevation, Elevation::None) {
        if let Err(e) = refuse_elevation_on_windows(&*client) {
            let _ = client.disconnect().await;
            return Err(e.into());
        }
    }
    client.set_abort_elevation(elevation.clone());
    let max_out = effective_limit(vps.max_output_chars.wire());
    let as_json = format == OutputFormat::Json || json;
    let multi = labels.len() > 1;
    let mut failed: Option<(i32, String)> = None;
    for (i, label) in labels.iter().enumerate() {
        if crate::signals::should_stop() {
            if i > 0 {
                crate::json_wire::set_remote_work_done();
            }
            let _ = client.disconnect().await;
            return Err(cancelled_err());
        }
        tracing::debug!(step = i, "exec multi-cmd step");
        let step = multi.then_some((i, label.as_str()));
        match client.run_packed(elevation.pack(label), max_out).await {
            Ok(output) => {
                if let Some(code) = output.exit_code {
                    if code != 0 && failed.is_none() {
                        failed = Some((code, output.stderr.clone()));
                    }
                }
                // Printed even when the step failed: a non-zero remote exit still
                // produced output the caller needs.
                if let Err(e) = emit_step(&output, step, as_json, target) {
                    crate::json_wire::set_remote_work_done();
                    let _ = client.disconnect().await;
                    return Err(e.into());
                }
                if output.exit_code.is_none() {
                    if i > 0 {
                        crate::json_wire::set_remote_work_done();
                    }
                    let _ = client.disconnect().await;
                    return Err(SshCliError::ExitStatusMissing.into());
                }
                // GAP-SSH-EXEC-ARGC-001 rule 6: 127 on step *zero* is the
                // signature of the misdirection itself. When a host name is
                // promoted to a command, the shell answers `command not found`
                // and every later `--step` then runs on a machine nobody named,
                // which is exactly how one incident aggregated to exit 0.
                // `failed` already holds the 127, so leaving the loop reports it.
                if is_step_zero_not_found(i, output.exit_code) {
                    break;
                }
            }
            Err(e) => {
                if client.remote_may_still_run() {
                    crate::json_wire::set_remote_may_still_run();
                }
                if i > 0 || client.command_started() {
                    crate::json_wire::set_remote_work_done();
                }
                if let Some(partial) = client.take_partial_output() {
                    // The error of the command outranks a failure to print.
                    if let Err(io) = emit_step(&partial, step, as_json, target) {
                        tracing::warn!(err = %io, "could not print the partial output");
                    }
                }
                let _ = client.disconnect().await;
                return Err(e.into());
            }
        }
    }
    let _ = client.disconnect().await;
    if let Some((code, stderr)) = failed {
        return Err(SshCliError::CommandFailed {
            exit_code: code,
            stderr,
        }
        .into());
    }
    Ok(())
}

/// G-O3: one SSH session, primary command + optional extra `--step` commands.
pub async fn run_exec_with_client_steps(
    vps: &VpsRecord,
    command: &str,
    steps: &[crate::domain::RemoteCommand],
    client: Box<dyn SshClientTrait>,
    format: OutputFormat,
    json: bool,
    target: &crate::json_wire::ExecTarget,
) -> Result<()> {
    let labels = step_labels(command, steps);
    run_steps(vps, labels, Elevation::None, client, format, json, target).await
}
