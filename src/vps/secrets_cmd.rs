// SPDX-License-Identifier: MIT OR Apache-2.0
// G-COMP: secrets command dispatcher extracted from vps/mod (SRP; line budget).
#![forbid(unsafe_code)]
//! One-shot `secrets status|init|reencrypt` local crypto workload.

use super::config_io::{load, lock_config, resolve_config_path};
use super::config_load::read;
use super::key_rotation::{read_for_rotation, rotate};
use crate::cli::{OutputFormat, SecretsAction};
use crate::constants::APP_NAME;
use crate::errors::{SshCliError, SshCliResult};
use crate::secrets::{KeyHome, KeySource, SecretsStatus};
use anyhow::Result;
use std::path::{Path, PathBuf};

/// Dispatcher one-shot de `secrets status|init|reencrypt`.
/// Secrets primary-key status/init/reencrypt.
///
/// Workload: **local crypto + disk** (not multi-host SSH). Sequential justified:
/// single key file / single config rewrite; Mutex in secrets layer.
///
/// # Errors
/// Returns an error when the selected `secrets` action fails or its result cannot be written
/// to stdout.
pub async fn run_secrets_command(
    action: SecretsAction,
    config_override: Option<PathBuf>,
    format: OutputFormat,
) -> Result<()> {
    // Keep secrets.key aligned with --config-dir (owned copy for process static).
    crate::secrets::set_config_dir(config_override.clone());
    match action {
        SecretsAction::Status { json } => {
            let path = resolve_config_path(config_override.as_deref())?;
            // Only to learn which key opens it: a registry that does not open has a state too.
            if let Err(e) = load(&path) {
                tracing::debug!(err = %e, "the registry did not open");
            }
            let (seg, at_rest) = describe_secrets(&path)?;
            let use_json = json || format == OutputFormat::Json;
            if use_json {
                let v = serde_json::json!({
                    "encryption_active": seg.encryption_active,
                    "key_source": seg.source.as_str(),
                    "key_file": seg.key_file_path.display().to_string(),
                    "plaintext_opt_out": seg.plaintext_opt_out,
                    "at_rest": at_rest,
                });
                crate::output::print_json_value(&v)?;
            } else {
                crate::output::try_print_success_fmt(format_args!(
                    "at-rest: {at_rest} | source: {} | key_file: {} | plaintext_opt_out: {}",
                    seg.source.as_str(),
                    seg.key_file_path.display(),
                    seg.plaintext_opt_out
                ))?;
            }
            Ok(())
        }
        SecretsAction::Init {
            keyring,
            force,
            json,
        } => {
            let path = resolve_config_path(config_override.as_deref())?;
            // GAP-AUD-SEC-001: a rotation seals every host again, so a registry that does
            // not open stops it here, before anything changes and in the preview too.
            let hosts_to_reencrypt = if force {
                read_for_rotation(&path)?.0.hosts.len()
            } else {
                refuse_sealed_registry(&path)?;
                0
            };

            // Both flags reach the store: the leaf `--keyring` and the global
            // `--use-keyring`. Passing only the leaf one meant `--use-keyring
            // secrets init` wrote the key file while the caller asked for the store.
            let use_keyring = keyring || crate::secrets::keyring_requested();

            // C2: `--force` rotates the primary key, which invalidates every stored
            // secret that is not re-encrypted in the same run. The plan states how
            // many hosts that is, because "0" and "12" call for very different
            // amounts of care before pressing enter.
            if crate::cli::dry_run_stop(
                "secrets-init",
                &[
                    ("force", serde_json::json!(force)),
                    ("keyring", serde_json::json!(use_keyring)),
                    ("hosts_to_reencrypt", serde_json::json!(hosts_to_reencrypt)),
                    ("config_path", serde_json::json!(path.display().to_string())),
                ],
            )? {
                return Ok(());
            }

            // Held for the whole change: a `vps add` in between could seal a host with a
            // key that is about to go away.
            let guard = lock_config(&path)?;
            let (key_source, reencrypted_hosts) = if force {
                let (home, source) = if use_keyring {
                    (KeyHome::Store, KeySource::Keyring)
                } else {
                    (KeyHome::File, KeySource::XdgFile)
                };
                (source, rotate(&guard, &path, home)?)
            } else {
                // Again under the lock: another process may have sealed it meanwhile.
                refuse_sealed_registry(&path)?;
                (crate::secrets::init_primary_key(use_keyring)?.source, 0)
            };
            drop(guard);
            let key_file = crate::secrets::secrets_key_path()?.display().to_string();

            let use_json = json || format == OutputFormat::Json;
            crate::output::emit_success(
                "secrets-init",
                serde_json::json!({
                    "key_source": key_source.as_str(),
                    "key_file": key_file,
                    "reencrypted_hosts": reencrypted_hosts,
                    "force": force,
                }),
                &crate::i18n::t(crate::i18n::Message::PrimaryKeyReady {
                    source: key_source.as_str().to_string(),
                    key_file,
                }),
                use_json,
            )?;
            Ok(())
        }
        SecretsAction::Reencrypt { json } => {
            let path = resolve_config_path(config_override.as_deref())?;
            // C2: rewrites every secret in `config.toml` under the current key.
            if crate::cli::dry_run_stop(
                "secrets-reencrypt",
                &[
                    ("config_path", serde_json::json!(path.display().to_string())),
                    ("hosts", serde_json::json!(load(&path)?.hosts.len())),
                ],
            )? {
                return Ok(());
            }
            run_reencrypt(&path, json || format == OutputFormat::Json)?;
            Ok(())
        }
    }
}

/// Refuses to create a key for a registry that is already sealed, whatever key opens it.
///
/// A new key would not open it. Only a rotation, which seals it again, may replace the key.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] naming the source of the key, or the errors of [`load`].
fn refuse_sealed_registry(path: &Path) -> SshCliResult<()> {
    load(path)?;
    match crate::secrets::opened_source(path) {
        None => Ok(()),
        Some(source) => Err(SshCliError::InvalidArgument(format!(
            "profile already has a primary-key: the stored secrets open with the one from `{}`; \
             run `{APP_NAME} secrets init --force` to replace it",
            source.as_str()
        ))),
    }
}

/// Key and protection of the registry at `path`, for `secrets status` and `vps doctor`.
///
/// The caller has already tried to [`load`] it. The text says `plaintext` when any stored
/// secret is, and tells what the next save would do when none is stored.
///
/// # Errors
/// Returns the errors of reading the registry and of resolving the key.
pub(super) fn describe_secrets(path: &Path) -> SshCliResult<(SecretsStatus, &'static str)> {
    // The key that opened the registry is the one to keep, whatever the flags select.
    let status = match crate::secrets::opened_source(path) {
        Some(source) => crate::secrets::status_with(source)?,
        None => crate::secrets::secrets_status()?,
    };
    // The first secret of a profile without a key creates one, unless clear text is allowed.
    let next_is_sealed = status.encryption_active || !status.plaintext_opt_out;
    let sealed = crate::secrets::all_sealed(|| read(path))?.unwrap_or(next_is_sealed);
    Ok((status, if sealed { "encrypted" } else { "plaintext" }))
}

/// Reloads and rewrites config, re-encrypting secrets with the current key.
/// Re-encrypt all secrets in `config.toml` with the current primary key.
///
/// Workload: **local AEAD** over one file. Sequential justified: single atomic
/// save; host count is small vs coordination overhead.
fn run_reencrypt(path: &Path, json: bool) -> Result<()> {
    let guard = lock_config(path)?;
    // Read first: a registry that is already sealed needs the key that opens it, and
    // creating another one would only hide that.
    let file = load(path)?;
    if crate::secrets::opened_key(path)?.is_none()
        && crate::secrets::ensure_key_for_write()?.0.is_none()
    {
        return Err(SshCliError::InvalidArgument(format!(
            "no primary-key; run `{APP_NAME} secrets init` or drop --allow-plaintext-secrets"
        ))
        .into());
    }
    let hosts = file.hosts.len();
    guard.save(path, &file)?;
    drop(guard);
    crate::output::emit_success(
        "secrets-reencrypt",
        serde_json::json!({ "hosts": hosts }),
        &crate::i18n::t(crate::i18n::Message::ReencryptCompleted { hosts }),
        json,
    )?;
    Ok(())
}

/// Side-effect metadata when `secrets.key` was auto-created in this process.
///
/// G-E2E-04: callers **fold** this into the primary success event (one JSON
/// document per one-shot). Do **not** emit a second stdout root.
#[derive(Debug, Clone)]
pub(crate) struct AutoKeyMeta {
    /// Absolute path to the primary-key file.
    pub key_file: String,
    /// Always `xdg_file` for auto-create.
    pub key_source: &'static str,
}

/// Consumes the auto-key-created flag without writing to stdout (G-E2E-04).
#[must_use]
pub(crate) fn take_auto_key_meta() -> Option<AutoKeyMeta> {
    if crate::secrets::take_auto_key_created() {
        let path = crate::secrets::secrets_key_path().unwrap_or_default();
        Some(AutoKeyMeta {
            key_file: path.display().to_string(),
            key_source: "xdg_file",
        })
    } else {
        None
    }
}
