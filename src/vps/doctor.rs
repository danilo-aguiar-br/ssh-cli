// SPDX-License-Identifier: MIT OR Apache-2.0
// G-COMP-02: doctor diagnostics extracted from `vps/mod` (SRP).
#![forbid(unsafe_code)]
//! Local XDG/schema doctor + optional multi-host SSH probe (G-PAR-29 / G-PAR-42).
//!
//! Workload: local disk/metadata by default; with `--probe-ssh` fans out via
//! [`super::collect_health_check_batch`] (I/O-bound, bounded concurrency).

use super::health::{collect_health_check_batch, HostHealthResult};
use super::{load, winning_layer, HostSelection};
use crate::errors::finish_batch;
use crate::ssh::known_hosts::KnownHosts;
use anyhow::Result;
use std::path::Path;

/// Local XDG/schema diagnostics as a JSON object (no print).
///
/// Workload: **local disk / metadata**. Sequential justified: no multi-host SSH
/// unless caller adds `--probe-ssh` (G-PAR-29) which fans out via health-check.
pub(super) fn collect_doctor_local(config_override: Option<&Path>) -> Result<serde_json::Value> {
    let layer = winning_layer(config_override)?;
    let path = layer.path.clone();
    let exists = path.exists();
    let file = load(&path)?;
    let kh = KnownHosts::path_beside_config(&path);
    let active = crate::vps::active_path(&path);
    let perms = if exists {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            format!(
                "{:o}",
                std::fs::metadata(&path)?.permissions().mode() & 0o777
            )
        }
        #[cfg(not(unix))]
        {
            "n/a".to_string()
        }
    } else {
        "missing".to_string()
    };

    // The directory is judged by its own mode, apart from `permissions` (config.toml):
    // 0600 files inside a 0755 directory still leak names and file sizes.
    let config_dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let config_dir_mode = crate::fs_perm::path_mode_bits(config_dir);
    // Registry keys that fail the strict charset (legacy `config.toml`); escaped so a
    // hostile name cannot drive the terminal.
    let invalid_host_names: Vec<String> = file
        .hosts
        .keys()
        .filter(|name| crate::domain::VpsName::try_new(name).is_err())
        .map(|name| crate::output::sanitize::escape_untrusted(name).into_owned())
        .collect();

    let (seg, at_rest) = super::secrets_cmd::describe_secrets(&path)?;
    let runtime = crate::platform::detect_runtime();
    // Soft guard: warn when config path would break on Windows MAX_PATH (or is
    // already over limit on this host). Non-fatal — doctor must still report.
    if let Err(e) = crate::paths::validate_local_path_length(&path) {
        tracing::warn!(error = %e, path = %path.display(), "config path length warning");
    }
    let mut local = serde_json::json!({
        "layer": layer.name,
        "config_path": path.display().to_string(),
        "exists": exists,
        "permissions": perms,
        "config_dir_exposed": config_dir_mode.is_some_and(crate::fs_perm::mode_is_exposed),
        "invalid_host_names": invalid_host_names,
        "schema_version": file.schema_version,
        "hosts": file.hosts.len(),
        "known_hosts": kh.display().to_string(),
        "active_file": active.display().to_string(),
        // GAP-SSH-DOCTOR-ACTIVE: `active_file` is the *path* of the marker, never its
        // contents, so no command in the CLI could report which host `connect` last
        // selected. An agent had to read the file itself — outside the tool contract —
        // to answer the one question that decides where an ambient-target command
        // would land. `null` means no marker is set.
        "active_vps": crate::vps::read_active_vps(config_override)?,
        "secrets_at_rest": at_rest,
        "secrets_key_source": seg.source.as_str(),
        "secrets_key_file": seg.key_file_path.display().to_string(),
        "secrets_plaintext_opt_out": seg.plaintext_opt_out,
        "telemetry": false,
        "runtime": {
            "os": runtime.os,
            "arch": runtime.arch,
            "is_wsl": runtime.is_wsl,
            "is_container": runtime.is_container,
            "is_ci": runtime.is_ci,
            "is_termux": runtime.is_termux,
            "sandbox": runtime.sandbox,
        },
    });
    // Omitted (not null) where the platform has no POSIX mode bits or the dir is missing.
    if let (Some(mode), Some(fields)) = (config_dir_mode, local.as_object_mut()) {
        fields.insert(
            "config_dir_permissions".to_owned(),
            serde_json::Value::String(format!("{mode:04o}")),
        );
    }
    Ok(local)
}

/// Doctor local report + optional bounded SSH probe in **one** stdout root (G-PAR-42).
///
/// When `probe_selection` is `Some`, runs health fan-out and embeds results under
/// `ssh_probe` (JSON) or prints a second human section (text). Never emits two
/// independent JSON roots.
pub(super) async fn run_doctor_with_optional_probe(
    config_override: Option<&Path>,
    json: bool,
    probe_ssh: bool,
    probe_selection: Option<HostSelection>,
) -> Result<()> {
    let local = collect_doctor_local(config_override)?;

    let probe_data: Option<(Vec<HostHealthResult>, usize)> = if probe_ssh {
        let selection = probe_selection.unwrap_or(HostSelection::All);
        let (results, limit) =
            collect_health_check_batch(&selection, config_override.map(Path::to_path_buf)).await?;
        Some((results, limit))
    } else {
        None
    };

    if json {
        let ssh_probe = match &probe_data {
            None => serde_json::Value::Null,
            Some((results, limit)) => {
                let failures = results.iter().filter(|h| !h.ok).count();
                serde_json::json!({
                    "event": "health-check-batch",
                    "max_concurrency": u32::try_from(*limit).unwrap_or(u32::MAX),
                    "hosts": results.len(),
                    "failures": failures,
                    "results": results.iter().map(|h| serde_json::json!({
                        "name": h.name,
                        "status": if h.ok { "ok" } else { "error" },
                        "latency_ms": h.latency_ms,
                        "error": h.error,
                        "error_code": h.verdict.map(|v| v.error_code),
                        "retryable": h.verdict.map(|v| v.retryable),
                    })).collect::<Vec<_>>(),
                })
            }
        };
        let probe_ok = probe_data
            .as_ref()
            .is_none_or(|(r, _)| r.iter().all(|h| h.ok));
        let envelope = serde_json::json!({
            "event": "vps-doctor",
            "ok": probe_ok,
            "local": local,
            "ssh_probe": ssh_probe,
        });
        crate::output::print_json_value(&envelope)?;
        if let Some((results, _)) = probe_data {
            let failures = results.iter().filter(|h| !h.ok).count();
            finish_batch(failures, results.len(), "health-check")?;
        }
        return Ok(());
    }

    // Text mode: local doctor fields + optional probe section.
    let layer = local.get("layer").and_then(|v| v.as_str()).unwrap_or("?");
    let config_path_s = local
        .get("config_path")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let exists = local
        .get("exists")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let perms = local
        .get("permissions")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    // G-CLOSE-01: no truncating `as` on JSON numbers — TryFrom + saturate.
    let schema_version = local
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0);
    let hosts = local
        .get("hosts")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
        .unwrap_or(0);
    let kh_s = local
        .get("known_hosts")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let active_s = local
        .get("active_file")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let secrets_at_rest = local
        .get("secrets_at_rest")
        .and_then(|v| v.as_str())
        .unwrap_or("?");
    let secrets_key_source = local
        .get("secrets_key_source")
        .and_then(|v| v.as_str())
        .unwrap_or("?");
    let key_file_s = local
        .get("secrets_key_file")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let plaintext_opt_out = local
        .get("secrets_plaintext_opt_out")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    crate::output::print_doctor_text(
        layer,
        config_path_s,
        exists,
        perms,
        schema_version,
        hosts,
        kh_s,
        active_s,
        secrets_at_rest,
        secrets_key_source,
        key_file_s,
        plaintext_opt_out,
    )?;
    crate::output::print_doctor_dir_text(&local)?;
    if let Some(rt) = local.get("runtime") {
        crate::output::write_stderr_fmt(format_args!(
            "runtime: os={} arch={} wsl={} container={} ci={} termux={} sandbox={}",
            rt.get("os").and_then(|v| v.as_str()).unwrap_or("?"),
            rt.get("arch").and_then(|v| v.as_str()).unwrap_or("?"),
            rt.get("is_wsl")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            rt.get("is_container")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            rt.get("is_ci")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            rt.get("is_termux")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            rt.get("sandbox").and_then(|v| v.as_str()).unwrap_or("none"),
        ))?;
    }
    if let Some((results, limit)) = probe_data {
        crate::output::print_health_batch(&results, limit, false)?;
        let failures = results.iter().filter(|h| !h.ok).count();
        finish_batch(failures, results.len(), "health-check")?;
    }
    Ok(())
}
