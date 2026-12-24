// SPDX-License-Identifier: MIT OR Apache-2.0
// G-COMP-04: health-check fan-out extracted from `vps/mod` (SRP + parallelism).
#![forbid(unsafe_code)]
//! SSH health-check (single host + multi-host bounded fan-out).
//!
//! Workload: **I/O-bound** connect probe. Multi-host uses
//! [`crate::concurrency::map_bounded_with`] (Semaphore + JoinSet). Doctor reuses
//! [`collect_health_check_batch`] for `--probe-ssh`.

use super::exec_ops::connect_vps;
use super::model::VpsRecord;
use super::{
    apply_overrides, load, resolve_config_path, resolve_host_jobs, use_json, AuthOverrides,
    HostSelection,
};
use crate::cli::OutputFormat;
use crate::errors::{finish_batch, HostVerdict, SshCliError};
use crate::output;
use anyhow::Result;
use secrecy::SecretString;
use std::path::PathBuf;

/// Everything one `health-check` invocation needs.
///
/// # Why a struct (B3)
///
/// The single-host and fan-out entry points each took nine positional
/// parameters, four of them `Option<String>` / `Option<SecretString>` in a row.
/// A transposed key path and passphrase compiles and only fails against a live
/// host. `too_many_arguments` — the one lint that measures this — was suppressed
/// on both, so the coupling never showed up in a green gate.
pub struct HealthCheckRequest {
    /// Single host, explicit list, tag set or the whole registry.
    pub selection: HostSelection,
    /// Alternate config directory.
    pub config_override: Option<PathBuf>,
    /// Global output format.
    pub format: OutputFormat,
    /// Subcommand-local `--json`.
    pub json_local: bool,
    /// SSH password override.
    pub password_override: Option<SecretString>,
    /// Connect timeout override.
    pub timeout_override: Option<crate::domain::TimeoutMs>,
    /// Private key path override.
    pub key_override: Option<String>,
    /// Key passphrase override.
    pub key_passphrase_override: Option<SecretString>,
    /// Authenticate through ssh-agent.
    pub use_agent: bool,
    /// Agent socket (Unix) or named pipe (Windows).
    pub agent_socket: Option<String>,
    /// Replace a diverging host key in TOFU `known_hosts`.
    pub replace_host_key: bool,
    /// How the checked host was designated.
    ///
    /// Since the `--use-active` opt-in landed, a nameless `health-check` is a usage
    /// error rather than a silent fallback. Provenance is still reported: it is what
    /// separates "I checked the host you named" from "I checked whatever `connect`
    /// last wrote", and only the field distinguishes those after the run.
    pub host_source: crate::json_wire::TargetSource,
}

impl HealthCheckRequest {
    /// Moves the credential half of the request into an [`AuthOverrides`].
    fn take_auth_overrides(&mut self) -> AuthOverrides {
        AuthOverrides {
            password: self.password_override.take(),
            timeout: self.timeout_override,
            key_path: self.key_override.take(),
            key_passphrase: self.key_passphrase_override.take(),
            use_agent: self.use_agent,
            agent_socket: self.agent_socket.take(),
            ..Default::default()
        }
    }
}

/// Health-check SSH (single host or multi-host bounded fan-out).
///
/// Workload: **I/O-bound** connect probe. One-shot auth parity (GAP-SSH-CLI-006)
/// and TOFU (M1). Multi-host saturates sockets/auth — gated by concurrency budget.
/// Batch JSON when [`HostSelection::is_batch`] (G-PAR-36).
///
/// # Errors
/// Returns an error when a host cannot be resolved, a probe fails, or the result cannot be
/// written to stdout.
pub async fn run_health_check(mut req: HealthCheckRequest) -> Result<()> {
    let as_json = use_json(req.json_local, req.format);
    // M2: local --json or global format → JSON error envelope on failure.
    if as_json {
        crate::output::set_json_errors(true);
    }
    if crate::signals::should_stop() {
        return Err(SshCliError::Cancelled.into());
    }
    let overrides = req.take_auth_overrides();
    if req.selection.is_batch() {
        return run_health_check_all(req, overrides).await;
    }
    let HostSelection::Single(resolved_name) = req.selection else {
        // G-SEC-08: fail closed instead of panic on invariant slip.
        return Err(SshCliError::InvalidArgument(
            "internal: expected single-host selection for non-batch health-check".into(),
        )
        .into());
    };
    let resolved_key = resolved_name.as_str().to_owned();
    let path = resolve_config_path(req.config_override.as_deref())?;
    let mut file = load(&path)?;
    let mut vps = file
        .hosts
        .remove(&resolved_key)
        .ok_or_else(|| SshCliError::VpsNotFound(resolved_key.clone()))?;
    // Published only after the lookup, so a `VpsNotFound` never claims a resolved host.
    crate::json_wire::set_resolved_target(&crate::json_wire::ExecTarget::new(
        resolved_key.as_str(),
        req.host_source,
    ));

    apply_overrides(&mut vps, overrides);
    let start = std::time::Instant::now();
    let client = connect_vps(&vps, &path, req.replace_host_key).await?;
    let latency_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    // The login already worked, so a clumsy goodbye does not undo the result.
    let _ = client.disconnect().await;

    if as_json {
        output::print_health_check_json(&resolved_key, latency_ms, req.host_source)?;
    } else {
        output::print_health_check(&resolved_key, latency_ms)?;
    }
    Ok(())
}

/// Collect multi-host health results without printing (doctor envelope + health-check).
pub(super) async fn collect_health_check_batch(
    selection: &HostSelection,
    config_override: Option<PathBuf>,
) -> Result<(Vec<HostHealthResult>, usize)> {
    collect_health_check_batch_with_opts(
        selection,
        config_override,
        AuthOverrides::default(),
        false,
    )
    .await
}

/// Parallel health-check fan-out (I/O-bound, bounded); returns results + limit.
async fn collect_health_check_batch_with_opts(
    selection: &HostSelection,
    config_override: Option<PathBuf>,
    overrides: AuthOverrides,
    replace_host_key: bool,
) -> Result<(Vec<HostHealthResult>, usize)> {
    let path = resolve_config_path(config_override.as_deref())?;
    let file = load(&path)?;
    let jobs = resolve_host_jobs(selection, &file)?;
    let names: Vec<String> = jobs.iter().map(|(n, _)| n.clone()).collect();
    let limit = crate::concurrency::effective_limit();
    let path_c = path.clone();

    tracing::info!(
        hosts = jobs.len(),
        max_concurrency = limit,
        "multi-host health-check fan-out"
    );

    let work = move |(name, mut vps): (String, VpsRecord)| {
        let path_c = path_c.clone();
        let overrides = overrides.clone();
        async move {
            if crate::signals::should_stop() {
                return HostHealthResult::failed(name, None, &SshCliError::Cancelled);
            }
            apply_overrides(&mut vps, overrides);
            let start = std::time::Instant::now();
            let connected = connect_vps(&vps, &path_c, replace_host_key).await;
            let latency_ms = Some(u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX));
            match connected {
                Ok(client) => {
                    let _ = client.disconnect().await;
                    HostHealthResult {
                        name,
                        ok: true,
                        latency_ms,
                        error: None,
                        verdict: None,
                    }
                }
                Err(e) => HostHealthResult::failed(name, latency_ms, &e),
            }
        }
    };
    let results = crate::concurrency::map_bounded_with(jobs, limit, work, |h| !h.ok).await;

    // One row per requested host: the fan-out returns nothing for a host it never admitted.
    let mut host_results: Vec<HostHealthResult> = names
        .into_iter()
        .map(HostHealthResult::not_attempted)
        .collect();
    for r in results {
        let Some(slot) = host_results.get_mut(r.index) else {
            continue;
        };
        match r.outcome {
            Ok(h) => *slot = h,
            Err(e) if e.is_panic() => std::panic::resume_unwind(e.into_panic()),
            // Not a panic, so a second signal aborted the task.
            Err(_) => {
                let name = std::mem::take(&mut slot.name);
                *slot = HostHealthResult::failed(name, None, &SshCliError::Cancelled);
            }
        }
    }
    Ok((host_results, limit))
}

/// Parallel health-check for `--all` / `--hosts` (I/O-bound, bounded).
///
/// The batch envelope names every host per entry, so `host_source` is not used here.
async fn run_health_check_all(req: HealthCheckRequest, overrides: AuthOverrides) -> Result<()> {
    let (host_results, limit) = collect_health_check_batch_with_opts(
        &req.selection,
        req.config_override,
        overrides,
        req.replace_host_key,
    )
    .await?;

    let failures = host_results.iter().filter(|h| !h.ok).count();
    let as_json = use_json(req.json_local, req.format);
    output::print_health_batch(&host_results, limit, as_json)?;
    finish_batch(failures, host_results.len(), "health-check")?;
    Ok(())
}

/// Per-host health-check outcome for batch output.
#[derive(Debug, Clone)]
pub struct HostHealthResult {
    /// VPS name.
    pub name: String,
    /// Whether connect+auth succeeded.
    pub ok: bool,
    /// Latency when measured.
    pub latency_ms: Option<u64>,
    /// Error text when not ok.
    pub error: Option<String>,
    /// Code and repeatability of the failure; `None` when `ok`.
    pub verdict: Option<HostVerdict>,
}

impl HostHealthResult {
    /// Row of a host that failed: the only place that fills `error` and `verdict`.
    fn failed(name: String, latency_ms: Option<u64>, err: &SshCliError) -> Self {
        Self {
            name,
            ok: false,
            latency_ms,
            error: Some(crate::i18n::host_error_text(err)),
            verdict: Some(HostVerdict::of(err)),
        }
    }

    /// Row of a host the fan-out never started (`--fail-fast` or a signal).
    ///
    /// A signal outranks `--fail-fast`: whoever sent it does not want a repetition.
    fn not_attempted(name: String) -> Self {
        let verdict = if crate::signals::should_stop() {
            HostVerdict::CANCELLED
        } else {
            HostVerdict::NOT_ATTEMPTED
        };
        Self {
            error: Some(crate::i18n::host_phrase(
                "not attempted (fan-out admission stopped)",
                crate::i18n::Message::HostNotAttempted,
            )),
            verdict: Some(verdict),
            ..Self::failed(name, None, &SshCliError::Cancelled)
        }
    }
}
