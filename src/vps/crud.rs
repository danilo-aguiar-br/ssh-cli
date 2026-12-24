// SPDX-License-Identifier: MIT OR Apache-2.0
// G-COMP: VPS CRUD dispatcher extracted from vps/mod (SRP; line budget).
#![forbid(unsafe_code)]
//! Dispatcher for `ssh-cli vps …` subcommands.

use super::active::clear_active_if_name;
use super::config_io::{load, lock_config, resolve_config_path, validate_key_path_exists};
use super::doctor::run_doctor_with_optional_probe;
use super::health::run_health_check;
use super::import_export::{run_export, run_import};
use super::model::{self, VpsRecord};
use super::secrets_cmd::take_auto_key_meta;
use super::selection::HostSelection;
use super::{ensure_single_stdin_secret, read_secret_stdin, use_json};
use crate::cli::{OutputFormat, VpsAction};
use crate::errors::SshCliError;
use anyhow::Result;
use secrecy::SecretString;
use std::path::PathBuf;

/// Path of a flag as the text the registry stores.
fn owned_utf8(
    path: Option<PathBuf>,
    field: &'static str,
) -> Result<Option<String>, crate::domain::DomainError> {
    path.map(|p| crate::domain::utf8_path(&p, field).map(str::to_owned))
        .transpose()
}

/// Dispatcher dos subcomandos `vps`.
///
/// # Errors
/// Returns an error when the configuration path cannot be resolved, the action fails (invalid
/// input, unknown host, validation, I/O), or its output cannot be written.
pub async fn run_vps_command(
    action: VpsAction,
    config_override: Option<PathBuf>,
    format: OutputFormat,
) -> Result<()> {
    let path = resolve_config_path(config_override.as_deref())?;

    match action {
        VpsAction::Add {
            name,
            host,
            port,
            user,
            password,
            password_stdin,
            key,
            key_passphrase,
            key_passphrase_stdin,
            use_agent,
            agent_socket,
            timeout,
            max_command_chars,
            max_output_chars,
            max_chars,
            sudo_password,
            sudo_password_stdin,
            su_password,
            su_password_stdin,
            disable_sudo,
            tags,
            tls,
            tls_sni,
            tls_client_cert,
            tls_client_key,
            tls_ca,
            check,
        } => {
            // GAP-SSH-VAL-001: validate na fronteira de escrita.
            let name = crate::domain::VpsName::try_new(&name)
                .map_err(|e| SshCliError::InvalidArgument(format!("invalid VPS name: {e}")))?;
            let name_key = name.as_str().to_owned();
            // Early, advisory duplicate check: fails before any stdin prompt. The
            // authoritative check happens again under the config lock, below.
            if load(&path)?.hosts.contains_key(&name_key) {
                return Err(SshCliError::VpsDuplicate(name_key).into());
            }
            // Stdin can only be drained once, so ANY two `--*-stdin` flags conflict.
            // D13: the old guard was `password_stdin && (sudo || su)`, which let
            // `--sudo-password-stdin --su-password-stdin` through: the first read
            // consumed stdin and the second silently produced an empty secret.
            // Counting is the invariant; enumerating pairs is not.
            ensure_single_stdin_secret(&[
                password_stdin,
                key_passphrase_stdin,
                sudo_password_stdin,
                su_password_stdin,
            ])?;
            let key = owned_utf8(key, "key_path")?;
            let agent_socket = owned_utf8(agent_socket, "agent_socket")?;
            let tls_client_cert = owned_utf8(tls_client_cert, "tls_client_cert")?;
            let tls_client_key = owned_utf8(tls_client_key, "tls_client_key")?;
            let password = if password_stdin {
                read_secret_stdin()?
            } else {
                SecretString::from(password.unwrap_or_default())
            };
            let key_passphrase = if key_passphrase_stdin {
                Some(read_secret_stdin()?)
            } else {
                key_passphrase.map(SecretString::from)
            };
            let sudo_s = if sudo_password_stdin {
                Some(read_secret_stdin()?)
            } else {
                sudo_password.map(SecretString::from)
            };
            let su_s = if su_password_stdin {
                Some(read_secret_stdin()?)
            } else {
                su_password.map(SecretString::from)
            };
            if let Some(ref k) = key {
                validate_key_path_exists(k)?;
            }
            let tls_ca = tls_ca
                .map(|p| crate::vps::edit::checked_tls_ca(&p))
                .transpose()?;
            // legacy max_chars → command if max_command was not set explicitly
            // (clap already parses `none`/`0`/decimal via parse_cli_char_limit)
            let max_cmd = max_command_chars
                .or(max_chars)
                .unwrap_or(model::DEFAULT_MAX_COMMAND_CHARS);
            let max_out = max_output_chars.unwrap_or(model::DEFAULT_MAX_OUTPUT_CHARS);
            // GAP-AUD-009: timeout is milliseconds; warn agents that use "5" meaning seconds.
            if timeout > 0 && timeout < 1000 {
                crate::output::print_warning(&crate::i18n::t(
                    crate::i18n::Message::TimeoutLooksLikeSeconds { timeout },
                ));
            }
            let mut record = VpsRecord::try_new(
                name.as_str(),
                host,
                port,
                user,
                password,
                key,
                key_passphrase,
                Some(timeout),
                Some(max_cmd),
                Some(max_out),
                sudo_s,
                su_s,
                disable_sudo,
            )
            .map_err(SshCliError::InvalidArgument)?;
            // G-E2E-19: registry auth triplo (password | key | agent).
            // A socket only makes sense for the agent, so it asks for the agent by itself.
            // Another method next to it is refused by the validation below.
            record.use_agent = use_agent || agent_socket.is_some();
            record.agent_socket = agent_socket;
            if record.use_agent {
                // Nothing would ever read it.
                record.key_passphrase = None;
            }
            // G-O2: tags for fleet selection (dedupe preserve order).
            let tag_list = crate::vps::selection::dedupe_host_names(tags);
            record
                .set_tags_from_raw(tag_list)
                .map_err(SshCliError::from)?;
            record.tls = tls;
            record.tls_sni = tls_sni;
            record.tls_client_cert = tls_client_cert;
            record.tls_client_key = tls_client_key;
            record.tls_ca = tls_ca;
            // Validate options early (SNI empty / partial mTLS).
            crate::vps::edit::validate_tls(&record)?;
            // GAP-SSH-VAL-002 / VAL-003: full domain validation on the write-path.
            record.validate().map_err(SshCliError::from)?;
            // Read-modify-write under one lock: a concurrent `vps add` that loaded the
            // same snapshot would otherwise overwrite this host on save.
            let guard = lock_config(&path)?;
            let mut file = load(&path)?;
            if file.hosts.contains_key(&name_key) {
                return Err(SshCliError::VpsDuplicate(name_key).into());
            }
            file.hosts.insert(name_key.clone(), record);
            file.schema_version = model::CURRENT_SCHEMA_VERSION;
            guard.save(&path, &file)?;
            // Release before `--check`: the lock must never span an SSH round trip.
            drop(guard);
            // G-E2E-04 / one-shot: single stdout document (fold auto-key into vps-added).
            // Workload: local single-file CRUD — sequential justified (≪ SSH RTT).
            let auto_key = take_auto_key_meta();
            let mut data = serde_json::json!({ "name": name_key });
            if let Some(ref meta) = auto_key {
                data["secrets_key_auto_created"] = serde_json::Value::Bool(true);
                data["key_file"] = serde_json::Value::String(meta.key_file.clone());
                data["key_source"] = serde_json::Value::String(meta.key_source.to_owned());
            } else {
                data["secrets_key_auto_created"] = serde_json::Value::Bool(false);
            }
            let msg = crate::i18n::t(match auto_key {
                Some(meta) => crate::i18n::Message::VpsAddedWithNewKey {
                    name: name_key,
                    key_file: meta.key_file,
                },
                None => crate::i18n::Message::VpsAdded { name: name_key },
            });
            if check {
                // The check runs first: `ok: true` before its error would say that all went
                // well. The host is saved already, so repeating the command cannot work.
                crate::json_wire::set_resolved_target(&crate::json_wire::ExecTarget::new(
                    name.as_str().to_owned(),
                    crate::json_wire::TargetSource::Argv,
                ));
                run_health_check(crate::vps::HealthCheckRequest {
                    selection: HostSelection::Single(name.clone()),
                    config_override,
                    format,
                    json_local: false,
                    password_override: None,
                    timeout_override: None,
                    key_override: None,
                    key_passphrase_override: None,
                    use_agent: false,
                    agent_socket: None,
                    replace_host_key: false,
                    // `vps add --check` probes the host the caller just registered,
                    // so the name came from this invocation's argv.
                    host_source: crate::json_wire::TargetSource::Argv,
                })
                .await
                .inspect_err(|_| {
                    crate::json_wire::set_remote_work_done();
                    if format != OutputFormat::Json {
                        crate::output::print_warning(&msg);
                    }
                })?;
            }
            crate::output::emit_success("vps-added", data, &msg, format == OutputFormat::Json)?;
        }
        VpsAction::List { json, tags } => {
            let file = load(&path)?;
            let records: Vec<_> = if tags.is_empty() {
                file.hosts.values().cloned().collect()
            } else {
                {
                    let wanted = crate::domain::try_tags(&tags)
                        .map_err(|e| SshCliError::InvalidArgument(e.to_string()))?;
                    file.hosts
                        .values()
                        .filter(|r| r.has_any_tag(&wanted))
                        .cloned()
                        .collect()
                }
            };
            // GAP-SSH-IO-001: respeitar format global.
            if use_json(json, format) {
                crate::output::print_list_json(&records)?;
            } else {
                crate::output::print_list_text(&records)?;
            }
        }
        VpsAction::Remove { name } => {
            crate::vps::edit::require_registry(&path, &name)?;
            // Lock spans load → mutate → save so a concurrent edit is not resurrected.
            let guard = lock_config(&path)?;
            let mut file = load(&path)?;
            if !file.hosts.contains_key(&name) {
                return Err(SshCliError::VpsNotFound(name).into());
            }
            // C2: previewed *after* the existence check, so the plan never promises
            // a removal that the real run would reject with exit 66. A dry-run that
            // reports success for a host that does not exist is worse than no
            // preview, because the agent then treats the failure as a regression.
            // The plan echoes the audit fields the real events carry for edit/rename.
            let echo = crate::vps::edit::echo_object(&crate::json_wire::TargetEcho::from_parts(
                name.clone(),
                crate::json_wire::TargetSource::Argv,
            ));
            let mut plan: Vec<(&str, serde_json::Value)> = vec![
                ("name", serde_json::json!(name)),
                ("config_path", serde_json::json!(path.display().to_string())),
            ];
            plan.extend(echo.iter().map(|(k, v)| (k.as_str(), v.clone())));
            if crate::cli::dry_run_stop("vps-remove", &plan)? {
                return Ok(());
            }
            file.hosts.remove(&name);
            guard.save(&path, &file)?;
            drop(guard);
            // GAP-SSH-STATE-001: clear orphan active marker.
            clear_active_if_name(&path, &name)?;
            crate::output::emit_success(
                "vps-removed",
                serde_json::json!({ "name": name }),
                &crate::i18n::t(crate::i18n::Message::VpsRemoved { name: name.clone() }),
                format == OutputFormat::Json,
            )?;
        }
        VpsAction::Rename { name, new_name } => {
            crate::vps::edit::run_rename(&name, &new_name, &path, format)?;
        }
        VpsAction::Edit {
            name,
            new_name,
            host,
            port,
            user,
            password,
            password_stdin,
            key,
            key_passphrase,
            key_passphrase_stdin,
            use_agent,
            agent_socket,
            timeout,
            max_command_chars,
            max_output_chars,
            max_chars,
            sudo_password,
            sudo_password_stdin,
            su_password,
            su_password_stdin,
            disable_sudo,
            enable_sudo,
            tls,
            no_tls,
            tls_sni,
            tls_client_cert,
            tls_client_key,
            tls_ca,
            tags,
            clear_tags,
            no_key,
            no_agent_socket,
            clear_sudo_password,
            clear_su_password,
            no_tls_sni,
            no_tls_client_cert,
            no_tls_client_key,
            no_tls_ca,
        } => {
            // `max_chars` is the legacy maxChars alias and feeds the same field;
            // collapsing it here keeps the precedence rule in one place.
            crate::vps::edit::run_edit(
                crate::vps::edit::EditRequest {
                    name,
                    new_name,
                    host,
                    port,
                    user,
                    password,
                    password_stdin,
                    key,
                    key_passphrase,
                    key_passphrase_stdin,
                    use_agent,
                    agent_socket,
                    timeout,
                    max_command_chars: max_command_chars.or(max_chars),
                    max_output_chars,
                    sudo_password,
                    sudo_password_stdin,
                    su_password,
                    su_password_stdin,
                    disable_sudo,
                    enable_sudo,
                    tls,
                    no_tls,
                    tls_sni,
                    tls_client_cert,
                    tls_client_key,
                    tls_ca,
                    tags,
                    clear_tags,
                    no_key,
                    no_agent_socket,
                    clear_sudo_password,
                    clear_su_password,
                    no_tls_sni,
                    no_tls_client_cert,
                    no_tls_client_key,
                    no_tls_ca,
                },
                &path,
                format,
            )?;
        }
        VpsAction::Show { name, json } => {
            let file = load(&path)?;
            let record = file
                .hosts
                .get(&name)
                .ok_or(SshCliError::VpsNotFound(name.clone()))?;
            if use_json(json, format) {
                crate::output::print_details_json(record)?;
            } else {
                crate::output::print_details_text(record)?;
            }
        }
        VpsAction::Path => {
            // G-AUD-02: JSON envelope when format is Json; plain path in Text.
            if use_json(false, format) {
                let path_s = path.display().to_string();
                crate::output::emit_success(
                    "vps-path",
                    serde_json::json!({ "path": path_s }),
                    &path_s,
                    true,
                )?;
            } else {
                // G-MAC-01: format_args + write_fmt — no intermediate String for Display.
                crate::output::write_line_fmt(format_args!("{}", path.display()))?;
            }
        }
        VpsAction::Doctor {
            json,
            probe_ssh,
            hosts,
        } => {
            // G-PAR-38/42: single envelope (local + optional ssh_probe); no dual JSON roots.
            let as_json = use_json(json, format);
            if hosts.is_some() && !probe_ssh {
                return Err(SshCliError::InvalidArgument(
                    "--hosts on vps doctor requires --probe-ssh".into(),
                )
                .into());
            }
            let selection = if probe_ssh {
                match hosts {
                    None => HostSelection::All,
                    Some(raw) => {
                        let names = crate::cli::parse_hosts_list(&raw);
                        if names.is_empty() {
                            return Err(SshCliError::InvalidArgument(
                                "--hosts requires at least one host name".into(),
                            )
                            .into());
                        }
                        let names = names
                            .into_iter()
                            .map(crate::domain::VpsName::from_stored)
                            .collect::<Result<Vec<_>, _>>()
                            .map_err(|e| SshCliError::InvalidArgument(e.to_string()))?;
                        HostSelection::Named(names)
                    }
                }
            } else {
                // unused when !probe_ssh
                HostSelection::All
            };
            run_doctor_with_optional_probe(
                config_override.as_deref(),
                as_json,
                probe_ssh,
                if probe_ssh { Some(selection) } else { None },
            )
            .await?;
        }
        VpsAction::Export {
            include_secrets,
            output,
            json,
            i_understand_secrets_on_stdout,
        } => {
            // G-AUD-03: export body JSON when local --json or global format Json.
            run_export(
                &path,
                include_secrets,
                output.as_deref(),
                json,
                i_understand_secrets_on_stdout,
                format,
            )?;
        }
        VpsAction::Import {
            file,
            allow_incomplete,
        } => {
            run_import(&path, &file, allow_incomplete, format)?;
        }
    }
    Ok(())
}
