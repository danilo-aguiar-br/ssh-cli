# JSON Schemas Index


## English
- This directory versions machine-readable JSON contracts for ssh-cli stdout/stderr payloads (0.5.7)
- It holds 25 schema files, and `ssh-cli schema` lists the same 25 names (the file name without `.schema.json`)
- Runtime discovery: `ssh-cli schema` lists the embedded catalog
- `ssh-cli schema <name>` emits one schema body (G-E2E-02)
- The schemas are embedded in the binary, so `ssh-cli schema <name>` always matches the installed release
- Root `ssh-cli doctor` is an alias of `ssh-cli vps doctor` (G-E2E-03)
- Wire format: one classic single-root JSON document per event (RFC 8259 object or array), not a JSONL stream
- The first exception is `ssh-cli tunnel --json`, which writes two documents, one per line: `tunnel_listening` and then `tunnel_closed`
- The second exception is `ssh-cli exec`, `ssh-cli sudo-exec` and `ssh-cli su-exec` with `--step`, which print one document per step, each with the extra fields `step` and `command`
- The third exception is `ssh-cli vps add --check`, which prints the `health-check` object and then `vps-added` when the probe succeeds
- Emit is compact (one line + trailing LF), UTF-8 without BOM, except `ssh-cli schema <name>`, which prints the schema file as stored, indented
- Pretty-print is not part of the agent contract
- The schemas describe the default output, and the global shaping flags change it on request
- `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only` and `--max-output-bytes` reduce collections only: the bare array of `ssh-cli vps list`, the `results` array of the batch envelopes and the `entries` array of `ssh-cli sftp ls`
- `--select` and `--truncate-content` reduce collections and also a single object such as `ssh-cli vps show` or `ssh-cli doctor`, and a collection flag passed to a single object is named under `agent_shape.ignored`
- A reduced envelope gains `agent_shape` with `input_count`, `output_count` and `dropped`, plus `content_truncated` or `output_truncated` when they apply
- On a single object `agent_shape` holds `selected`, `content_truncated` and `ignored` instead, each one only when it applies
- The JSON body of `ssh-cli vps export` ignores the shaping flags, and only the summary printed with `-o` follows them
- `--count-only` replaces the array by `count`, the number of items left after the other flags, and `ssh-cli vps list --count-only` prints `{"count":N}`
- `--select` drops fields and `--count-only` drops the array, so a reduced document can lack fields that the schema requires
- `agent_shape` and `count` are optional properties of `health-check-batch`, `exec-batch`, `scp-batch`, `sftp-batch`, `sftp-list` and `dry-run`
- In `dry-run` only the `ssh-cli vps import` plan has an array to reduce, `hosts`, and every other plan gets the `agent_shape` of a single object
- Read `replaces_existing` from an unshaped `ssh-cli vps import --dry-run` plan, because `--limit`, `--filter` or `--count-only` can hide the host that would be overwritten

### Commands and their output
- The table lists the 48 commands with what each one prints on stdout when it works, and the schema name is the one to pass to `ssh-cli schema <name>`
- JSON comes with `--json`, with `--output-format json` or by itself when stdout is not a terminal, and no schema describes the text mode
- `ssh-cli commands`, `ssh-cli schema <name>` and every `--dry-run` plan print JSON in text mode too, while `ssh-cli completions` prints a script even with `--json`
- With `--dry-run` the eight commands that accept it print `dry-run` instead of their own document
- A failure of any command prints `error-envelope` on stderr, with the exceptions listed under `error-envelope.schema.json` below
- The fleet column is for `--all`, `--hosts` and, in `ssh-cli exec`, `ssh-cli sudo-exec` and `ssh-cli su-exec`, also `--tags`, and a selection of one host prints the batch document too
- `ssh-cli scp` with several files prints `scp-batch` even for one host, with one row per file
- `ssh-cli sftp` with several files prints one `sftp-transfer` for one host, and one row per host in a fleet
- In that `sftp-transfer` an upload has the first file in `local` and the folder in `remote`, a download has the folder in `local` and the first file in `remote`, and `bytes` is the total of all files

| Command | `event` on stdout | Schema | Fleet schema |
|---|---|---|---|
| `ssh-cli vps add` | `vps-added` | none in the catalog | no fleet |
| `ssh-cli vps list` | array, no `event` | `vps-list` | no fleet |
| `ssh-cli vps remove` | `vps-removed` | none in the catalog | no fleet |
| `ssh-cli vps rename` | `vps-renamed` | `vps-rename` | no fleet |
| `ssh-cli vps edit` | `vps-edited`, or `vps-renamed` with `--name` | `vps-edit` | no fleet |
| `ssh-cli vps show` | object, no `event` | `vps-show` | no fleet |
| `ssh-cli vps path` | `vps-path` | none in the catalog | no fleet |
| `ssh-cli vps doctor` | `vps-doctor` | `vps-doctor` | `ssh_probe` of the same document, with `--probe-ssh` |
| `ssh-cli vps export` | `vps-export` | `vps-export` | no fleet |
| `ssh-cli vps import` | `vps-import` | `vps-import` | no fleet |
| `ssh-cli connect` | `vps-connected` | none in the catalog | no fleet |
| `ssh-cli exec` | object, no `event` | `exec` | `exec-batch` |
| `ssh-cli sudo-exec` | object, no `event` | `sudo-exec` | `exec-batch` |
| `ssh-cli su-exec` | object, no `event` | `su-exec` | `exec-batch` |
| `ssh-cli scp upload` | `scp-transfer` | `scp-transfer` | `scp-batch` |
| `ssh-cli scp download` | `scp-transfer` | `scp-transfer` | `scp-batch` |
| `ssh-cli sftp upload` | `sftp-transfer` | `sftp-transfer` | `sftp-batch` |
| `ssh-cli sftp download` | `sftp-transfer` | `sftp-transfer` | `sftp-batch` |
| `ssh-cli sftp ls` | `sftp-list` | `sftp-list` | no fleet |
| `ssh-cli sftp mkdir` | `sftp-fs-op` | `sftp-fs-op` | no fleet |
| `ssh-cli sftp rmdir` | `sftp-fs-op` | `sftp-fs-op` | no fleet |
| `ssh-cli sftp rm` | `sftp-fs-op` | `sftp-fs-op` | no fleet |
| `ssh-cli sftp stat` | `sftp-fs-op` | `sftp-fs-op` | no fleet |
| `ssh-cli sftp rename` | `sftp-fs-op` | `sftp-fs-op` | no fleet |
| `ssh-cli tunnel` | `tunnel_listening`, then `tunnel_closed` | `tunnel-listening` and `tunnel-closed` | no fleet |
| `ssh-cli health-check` | object, no `event` | `health-check` | `health-check-batch` |
| `ssh-cli secrets status` | object, no `event` | none in the catalog | no fleet |
| `ssh-cli secrets init` | `secrets-init` | `secrets-init` | no fleet |
| `ssh-cli secrets reencrypt` | `secrets-reencrypt` | `secrets-reencrypt` | no fleet |
| `ssh-cli completions` | text, the script of the shell | none in the catalog | no fleet |
| `ssh-cli commands` | `commands` | none in the catalog | no fleet |
| `ssh-cli schema` | `schema-catalog`, or the schema itself with a name | none in the catalog | no fleet |
| `ssh-cli doctor` | `vps-doctor` | `vps-doctor` | `ssh_probe` of the same document, with `--probe-ssh` |
| `ssh-cli locale show` | object, no `event` | none in the catalog | no fleet |
| `ssh-cli locale set` | object, no `event` | none in the catalog | no fleet |
| `ssh-cli locale clear` | object, no `event` | none in the catalog | no fleet |
| `ssh-cli tls provider` | `tls-provider` | none in the catalog | no fleet |
| `ssh-cli tls paths` | `tls-paths` | none in the catalog | no fleet |
| `ssh-cli tls mtls list` | `tls-mtls-list` | none in the catalog | no fleet |
| `ssh-cli tls mtls import` | `tls-mtls-import` | none in the catalog | no fleet |
| `ssh-cli tls mtls show` | `tls-mtls-show` | none in the catalog | no fleet |
| `ssh-cli tls mtls remove` | `tls-mtls-remove` | none in the catalog | no fleet |
| `ssh-cli tls acme account create` | `tls-acme-account-create` | none in the catalog | no fleet |
| `ssh-cli tls acme account show` | `tls-acme-account-show` | none in the catalog | no fleet |
| `ssh-cli tls acme issue` | `tls-acme-challenge` | none in the catalog | no fleet |
| `ssh-cli tls acme complete` | `tls-acme-complete` | none in the catalog | no fleet |
| `ssh-cli tls acme status` | `tls-acme-status` | none in the catalog | no fleet |
| `ssh-cli tls acme list` | `tls-acme-list` | none in the catalog | no fleet |

### Fields of the outputs without a schema
- 23 of the 48 commands print something that no schema of the catalog describes, and the lines below give the fields that they print
- Every document with an `event` also has `ok` `true`, so the lines below name neither of the two
- `ssh-cli vps add`: `name` and `secrets_key_auto_created`, always present, plus `key_file` and `key_source` (`xdg_file`) when `secrets_key_auto_created` is `true`
- `ssh-cli vps remove` and `ssh-cli connect`: `name`
- `ssh-cli vps path`: `path`
- `ssh-cli secrets status`, with no `ok`: `encryption_active`, `key_source` (`none`, `file`, `keyring` or `xdg_file`), `key_file`, `plaintext_opt_out` and `at_rest` (`encrypted` or `plaintext`)
- `ssh-cli commands`: `bin`, `version` and `tree`, where each command has `name`, `about`, `aliases`, `args` and `subcommands`
- Each item of `args` in `ssh-cli commands` has `id`, `long`, `short`, `value_name`, `required`, `repeatable`, `takes_value` and `hidden`
- `ssh-cli schema`: `schemas`, an array of objects with `name` and `file`
- `ssh-cli locale show`, with no `ok`: `resolved`, `current`, `source` (`cli_flag`, `persisted`, `system` or `default`), `available`, `system_raw`, `persisted_raw`, `preference_path`, `direction` and `script`
- `system_raw` and `persisted_raw` of `ssh-cli locale show` are `null` when there is nothing to show
- `ssh-cli locale set`: `ok`, `lang`, `path` and `applies`, which is always `next_invocation_unless_overridden`
- `ssh-cli locale clear`: `ok` and `cleared`, both `true`
- `ssh-cli tls provider`: `provider`, `installed`, `min_rustls` and `stack`
- `ssh-cli tls paths`: `tls_root`, `mtls_dir`, `acme_dir` and `acme_account`
- `ssh-cli tls mtls list`: `identities`, an array of names
- `ssh-cli tls mtls import` and `ssh-cli tls mtls show`: `name`, `cert_path` and `key_path`
- `ssh-cli tls mtls remove`: `name`
- `ssh-cli tls acme account create` and `ssh-cli tls acme account show`: `present`, `path` and `directory` (`production` or `staging`, or `null` when it is not recorded)
- `ssh-cli tls acme issue`: `domain`, `directory`, `order_url`, `dns_name`, `dns_value`, `created_at` and `next_command`, the `ssh-cli tls acme complete` call to run next
- `dns_name` and `dns_value` of `ssh-cli tls acme issue` are empty strings when the CA asks for no challenge
- `ssh-cli tls acme complete`: `domain`, `has_cert`, `has_key`, `has_pending_order`, `cert_path` and `key_path`, the last two `null` when the file does not exist
- `ssh-cli tls acme status` and `ssh-cli tls acme list`: `domains`, an array of objects with the fields of `ssh-cli tls acme complete`

### Details of each document
- The host registry on disk uses schema v3, which writes English names and still reads the old Portuguese ones
- The schemas here describe what the CLI prints on stdout and stderr, not the full TOML host file
- Validate agent parsers against these schemas before treating fields as stable
- Unknown fields on import follow Must-Ignore (serde default)
- `tests/gaps_v072_schema_conformance.rs` validates real envelopes printed by the binary against these files
- `vps-list.schema.json` contracts `ssh-cli vps list --json`
- `vps-edit.schema.json` contracts `ssh-cli vps edit <name> --json` (`event: "vps-edited"`, or `vps-renamed` when `--name` renames)
- `updated` is always present and names the fields whose stored value changed, in application order, each at most once, so a mention and an effect are distinguishable
- Its items come from 20 names: `host`, `port`, `user`, `password`, `key_path`, `key_passphrase`, `use_agent`, `agent_socket`, `timeout_ms`, `max_command_chars`, `max_output_chars`, `sudo_password`, `su_password`, `disable_sudo`, `tls`, `tls_sni`, `tls_client_cert`, `tls_client_key`, `tls_ca` and `tags`
- It is empty when every requested value already matched or when the invocation only renamed the host
- An edit that changes nothing exits 0 with `vps-edited` and `updated: []`, and an invocation with no field, rename or clear flag exits 64
- `previous_name` appears only when `--name` renamed the host
- Switching the primary auth method (`--key`, `--password`, `--use-agent`) also lists each field it cleared that held a value, such as `key_path` or `password`
- `--no-tls` clears `tls_sni`, `tls_client_cert`, `tls_client_key` and `tls_ca`, and lists each one that held a value
- `vps-rename.schema.json` contracts `ssh-cli vps rename <name> <new-name> --json` (`event: "vps-renamed"`)
- Its `updated` uses the same 20 names
- `active_rewritten` says whether the `ssh-cli connect` marker followed the rename, and `target_source` is always `argv` because the verb never reads the marker
- `target_resolved` is the name the host had before the invocation in `vps-edited`, `vps-renamed` and the dry-run plan alike, so after a rename it equals `previous_name`, never the new `name`
- `ssh-cli vps rename` is not idempotent: repeating it after a success exits 66, so confirm with `ssh-cli vps show <new-name>`
- `vps-import.schema.json` contracts `ssh-cli vps import --file <FILE> --json` (`event: "vps-import"`)
- `imported` counts every host written, and `replaced` is the sorted array of pre-existing host names the import overwrote, always present and empty when none (since 0.5.6)
- An import that would lose a stored credential or the TLS settings of a host, or allow sudo again where `disable_sudo` is on, exits 64 and prints no `vps-import`
- A file that brings another login method is accepted and replaces the old password or key of that host, and the JSON shows only the name of the host in `replaced`
- The `--dry-run` plan stays the `dry-run` event with `operation: "vps-import"` and `replaces_existing`, documented in `dry-run.schema.json`
- `vps-show.schema.json` contracts `ssh-cli vps show <name> --json`
- `vps-show.schema.json` publishes two shapes with `anyOf`: the full record, and a record carrying `agent_shape` when `--select`, `--truncate-content` or a collection-only flag was passed, with `anyOf` rather than `oneOf` because the latter two keep the record whole and a `--truncate-content` alone would match both variants
- `vps-list.schema.json` publishes two item shapes with `anyOf`: the full record through `items.anyOf[0].$ref` → `vps-show.schema.json`, and the reduced record produced by `--select`, which keeps only the projected top-level keys through `items.anyOf[1]`
- The reduced list item carries no `agent_shape`, because `vps list` returns a bare array and its reduction report goes to stderr as `{"event":"agent-shape"}`
- A projected key that does not resolve is omitted rather than emitted as `null`, so an item may be an empty object and still conform
- `vps-show` / `vps-list` schemas allow `password` as JSON `null` or the masked string (GAP-SSH-JSON-001 / 0.4.0), where empty/key-only hosts serialize as `null`
- Non-empty is never a raw credential
- `max_command_chars` and `max_output_chars` equal to 0 mean no limit, in `vps-show`, `vps-list` and `vps-export`
- `vps-doctor.schema.json` contracts `ssh-cli vps doctor --json` and root `ssh-cli doctor --json` (same payload)
- Under `local` it carries `secrets_at_rest`, `secrets_key_source`, `secrets_key_file`, `secrets_plaintext_opt_out`, `telemetry: false` and `active_vps` (the name `ssh-cli connect` last marked, `null` when there is none)
- `secrets_at_rest`, and `at_rest` of `ssh-cli secrets status`, say `plaintext` while any stored secret is in clear text, even when a key exists, and `ssh-cli secrets reencrypt` fixes it, and with no stored secret they say how the next one would be stored
- It also carries `config_dir_exposed` (boolean, always present), `invalid_host_names` (array of escaped strings, always present, empty when every name is valid) and `config_dir_permissions` (a four-digit octal string such as `0700`, absent off Unix)
- The `local.runtime` object, always present, holds `os`/`arch`/WSL/container/CI/Termux/sandbox, and `ssh_probe` is `null` unless `--probe-ssh` ran
- The `ssh_probe` object is not a `health-check-batch` document: it carries `event`, `max_concurrency`, `hosts`, `failures` and `results`, and no `batch_run_id`
- `permissions` is the mode of `config.toml` as a string without a leading zero, such as `600`, or `missing` when the file does not exist and `n/a` off Unix
- Read them with `ssh-cli doctor --json --select local.config_dir_exposed`
- The global `--select` projects the doctor object directly, and the reduced envelope carries `agent_shape`
- Bind to `local.telemetry`, not `telemetry`: the flat spelling reads `null`
- `exec.schema.json` contracts `ssh-cli exec ... --json`
- `sudo-exec.schema.json` contracts `ssh-cli sudo-exec ... --json`
- `su-exec.schema.json` contracts `ssh-cli su-exec ... --json`
- `ssh-cli exec`, `ssh-cli sudo-exec` and `ssh-cli su-exec` always carry `exit_code`, which is `null` when the remote side reported none
- A command ended by a signal has `exit_code` 128 plus the signal number (137 for KILL, 143 for TERM), or 255 when the signal has no portable number, and the CLI exits 1
- `truncated_stdout` and `truncated_stderr` are `true` when the output passed the cap, and also when a timeout, a dropped session or a signal came before the output finished arriving
- Partial output: an `ssh-cli exec`, `ssh-cli sudo-exec` or `ssh-cli su-exec` interrupted by a timeout, a dropped session or a signal still prints this object when it had produced output, before the error on stderr, and `exit_code` `null` identifies it
- In partial output both truncation flags are `true` unless the server had already reported the end of the output, as for a command that closes its own output and keeps running
- The object alone does not mean success, so read the process exit code first: it decides the result, such as 74 for a timeout or a dropped session and 129, 130 or 143 for a signal
- With `--step` the partial output is one more document, with the `step` and `command` of the interrupted step
- `stdout_base64` and `stderr_base64` are optional and appear only when the delivered excerpt has bytes that are not valid UTF-8, holding those exact bytes, while `stdout` and `stderr` carry replacement characters in their place
- A character cut in half by the output cap does not count as a loss, so it does not bring the base64 fields
- `--truncate-content` removes a base64 field longer than the cap instead of cutting it
- `health-check.schema.json` contracts `ssh-cli health-check --json` (single host)
- `health-check-batch.schema.json` contracts `ssh-cli health-check --all --json` (`event: "health-check-batch"`)
- `exec-batch.schema.json` contracts `ssh-cli exec --all --json`, `ssh-cli sudo-exec --all --json` and `ssh-cli su-exec --all --json` (`event: "exec-batch"`)
- With `--step` on a fleet run, the `stdout` of each host joins the steps behind `--- step <i>: <command> ---` header lines, and `exit_code` is the first non-zero code, or 0 when every step succeeded
- When step zero exits 127 on a host, the remaining steps of that host do not run and its `error` says so
- Each fleet result may also carry `stdout_base64`, `stderr_base64` and `remote_process_may_be_running`, which is `true` or absent, never `false`
- The `stdout` and `stderr` of an interrupted host carry the partial output of the interrupted step, beside its `error` with the reason
- With a forced command on the server, exit 0 of `ssh-cli exec`, or of `ssh-cli sudo-exec` with no password, does not prove that the requested command ran, because the code is the one of the forced command
- A fleet result omits `exit_code` when the host reported none, which includes an interrupted host with no earlier non-zero step, so treat the absent field as `null`
- Each fleet result carries `truncated_stdout` and `truncated_stderr` only when they are `true`, while a single-host object always carries both
- `scp-batch.schema.json` contracts `ssh-cli scp upload --all --json` and `ssh-cli scp download --all --json` (`event: "scp-batch"`)
- `target_source` in `scp-batch` is `selector` in a fleet and `argv` when one host receives or sends several files
- In a fleet with several files each row is named `host:path`, and a host that did not start or did not connect has a single row with only its name
- In the four batch documents and in `ssh_probe` of `vps-doctor`, each failed host carries `error_code` and `retryable` next to `error`, and when the host succeeded both are absent in the batch documents and `null` in `ssh_probe`
- `error_code` of a host uses the values of the error envelope plus `not_attempted`, a host that `--fail-fast` never started, with `retryable` `true`
- A host stopped by a signal has `error_code` `cancelled` and `retryable` `false`, even with `--fail-fast`
- Optional CLI `--timeout` on `ssh-cli health-check` does not change response schema fields
- Global `--max-concurrency N` (CLI-only, auto formula when omitted) bounds multi-host fan-out and tunnel forwards (not a JSON field except `max_concurrency` inside batch envelopes)
- `scp-transfer.schema.json` contracts `ssh-cli scp upload --json` / `ssh-cli scp download --json` success on stdout (regular files only, no directories / no `-r`)
- Required field `event: "scp-transfer"` (IO-009 from 0.4.x retained in product line 0.5.4)
- Carries additive `mtime_preserved` and `durable` since the 0.5.4 line (G-SCP-R01/R02): metadata preservation and parent-directory fsync are best-effort, and these booleans report the real outcome instead of leaving an unqualified exit 0
- Both speak only of the local file of a download, so in an upload they are always `true` and say nothing about the server
- `sftp-transfer.schema.json` contracts `ssh-cli sftp upload --json` / `ssh-cli sftp download --json` (`event: "sftp-transfer"`, optional `recursive`)
- `skipped` in `sftp-transfer`, and in each successful result of `sftp-batch`, is the number of links, FIFOs and devices that a tree left out, so a value above 0 is not a full copy
- Prefer product line 0.5.3+ (G1 upload integrity)
- Runtime notes not encoded as schema fields: SETSTAT sends atime+mtime together (G3)
- A failure of the `set_metadata` that writes the metadata on the server fails the upload (G4)
- Permission bits are masked directionally: named `SFTP_PERM_MASK` `0o7777` outbound on upload (G12/G19), `SFTP_PERM_MASK_UNTRUSTED` `0o0777` inbound on download since 0.5.4 (A3), so server-sent setuid/setgid/sticky never reach the local file
- A failure of the local `set_permissions` fails the SFTP download (G18)
- `sftp-list.schema.json` contracts `ssh-cli sftp ls --json` (`event: "sftp-list"`)
- `sftp-fs-op.schema.json` contracts `ssh-cli sftp mkdir --json`, `ssh-cli sftp rmdir --json`, `ssh-cli sftp rm --json`, `ssh-cli sftp rename --json` and `ssh-cli sftp stat --json` (`event: "sftp-fs-op"`)
- `sftp-batch.schema.json` contracts `ssh-cli sftp upload --all --json` and `ssh-cli sftp download --hosts a,b --json` (`event: "sftp-batch"`)
- On cancel every requested host keeps at least one row in `results` (G5/G17), `health-check-batch` included, and the rest is filled as cancelled or `not attempted`
- `ssh-cli scp` with several files on one host also keeps one row per file on cancel
- `tunnel-listening.schema.json` contracts the post-bind stdout event for `ssh-cli tunnel ... --json` (`event: "tunnel_listening"`)
- After `tunnel_listening`, one-shot post-bind deadline is process exit 0 (not a schema field, see AGENTS / TUN-002)
- Pre-bind timeout remains 74
- `tunnel-closed.schema.json` contracts the shutdown stdout event (`event: "tunnel_closed"`), emitted on every ending after `tunnel_listening`
- A tunnel that ends before the port opens prints neither of the two documents
- `reason` separates `deadline` / `signal` / `accept_error` / `session_closed`, the last one new in 0.5.7 for a connection that died with the tunnel open
- `accept_error` and `session_closed` come with `ok` `false`, and the process exits 74 after the event
- A signal prints `tunnel_closed` and then ends the process with exit 143 after SIGTERM, 130 after SIGINT or 129 after SIGHUP
- `forwards_served` and `capacity_waits` report whether anything connected and whether `--max-concurrency` throttled it
- `forwards_failed`, new in 0.5.7, counts those of `forwards_served` that never reached the destination, and it is optional in the schema so that older events still validate
- Both tunnel schemas carry `mode` since 0.5.4 (`local` / `socks5` / `streamlocal` / `reverse`)
- It is the discriminator that tells a consumer how to read the sibling fields: under `reverse` the listener is on the SSH server, and under `socks5` there is no single destination
- It defaults to `local` so events written before 0.5.4 still validate
- `dry-run.schema.json` contracts the plan emitted instead of executing a destructive operation under `--dry-run` (`event: "dry-run"`)
- It is emitted as JSON even in text mode, because a preview exists to be diffed
- It covers exactly eight operations: `ssh-cli vps remove`, `ssh-cli vps import`, `ssh-cli vps edit`, `ssh-cli vps rename`, `ssh-cli sftp rm`, `ssh-cli sftp rmdir`, `ssh-cli secrets init` and `ssh-cli secrets reencrypt`, and the `operation` enum lists them all
- `--dry-run` on a command that does not implement it is rejected with exit 64 rather than accepted and ignored
- For `vps-remove`, `vps-edit` and `vps-rename` the plan also echoes `target_resolved`, `target_source` (`argv`), `host_resolved` and `host_source` after a successful lookup
- `hosts_to_reencrypt` is always present on the `secrets-init` plan and is 0 without `--force`
- `vps-export.schema.json` contracts `ssh-cli vps export --json` (`event: "vps-export"`, redacted by default, GAP-SSH-UX-001 / 0.5.4)
- The `ssh-cli vps export` body follows the resolved output format, so on any non-TTY stdout it matches this schema even without `--json`
- Only `--output-format text` yields a TOML body, which this schema does not cover
- With `--include-secrets` the JSON body carries `password`, `key_passphrase`, `sudo_password` and `su_password` in clear text
- With `-o`/`--output` the file receives the export and stdout carries only a summary with `ok`, `event`, `format`, `include_secrets` and `path`, and no `hosts`
- The schema accepts exactly one of two shapes through `oneOf`: the body (`schema_version` and `hosts`) or the summary (`path` and `format`)
- In text mode `-o` prints a plain message instead of JSON
- The user field is `user` in the JSON export and `username` in the TOML body, and TOML import also reads the legacy `usuario`
- `secrets-init.schema.json` contracts `ssh-cli secrets init --json` (`event: "secrets-init"`)
- `key_source` `file` in `secrets-init` appears only with `--secrets-key-file` and without `--force`, and the key that the call created is then in `key_file` or in the OS keyring, not in the file you passed
- `secrets-reencrypt.schema.json` contracts `ssh-cli secrets reencrypt --json` (`event: "secrets-reencrypt"`)
- `error-envelope.schema.json` contracts stderr failure payloads when JSON errors mode is active (`--json` / global `--output-format json` / effective JSON on scp and tunnel): fields `exit_code`, `error_code`, `error_class`, `retryable`, `message`, optional `remote_exit_code`, `suggestion` and `remote_process_may_be_running`, plus the optional provenance trio `target_resolved`, `target_source` and `active_fallback` with the read aliases `host_resolved` and `host_source`
- Log lines can come before the envelope on stderr, so read as the envelope the last line that parses as a JSON object
- `remote_process_may_be_running` is `true` or absent, and `true` means the server did not confirm the end of the remote command after a timeout, a signal or a lost session
- Its absence does not prove the end in every case: a process that lost its parent and moved to a session of its own can stay alive without the field
- `ssh-cli scp` and `ssh-cli sftp` never carry it, so check the server after an `ssh-cli scp upload` that stopped on a FIFO that nobody reads, because the remote `scp` can stay waiting there with no sign in the JSON
- Usage errors carry no envelope: the exit 2 of the argument parser and the exit 64 of a malformed `--filter` print plain text on stderr even with `--json`, so only execution errors match `error-envelope.schema.json`
- Exit 141 (broken pipe on stdout) also carries no envelope, stderr is empty or has only plain text, and the document on stdout is then incomplete
- The trio is absent, never empty, when the failure predates target resolution: `None` says no host was chosen, while `""` would assert that one was chosen and is nameless, and only one of those is true
- `target_resolved` and `target_source` are the canonical names, and `host_resolved` and `host_source` are 0.5.5 read aliases written from the same value
- The aliases are never in `required`, so bind new consumers to the canonical names
- The trio appears on one-host failures of `ssh-cli exec`, `ssh-cli sudo-exec`, `ssh-cli su-exec`, `ssh-cli health-check`, `ssh-cli tunnel`, `scp` and `sftp`, and on `ssh-cli vps edit`, `ssh-cli vps rename` and `ssh-cli vps add --check` failures raised after the host was found or saved
- It never appears on `ssh-cli vps remove`, on a fleet or on `ssh-cli scp` with several files, and so `target_source` in the envelope is `argv` or `active_marker`
- When the remote command exits non-zero, `ssh-cli exec` still prints its own JSON on stdout (with `exit_code`) and the process exits 1, while stderr carries the error envelope with `error_code` `command_failed` and `remote_exit_code`
- `error_code` of a connection or a transfer: `connection_failed`, `ssh_connection`, `ssh_timeout`, `channel_failed`, `remote_refused`, `tls`, `timeout`, `io` and `file_not_found`
- `error_code` of a login or a host key: `authentication_failed`, `ssh_authentication`, `host_key_changed`, `sudo_disabled` and `su_password_missing`
- `error_code` of a command or a signal: `command_failed`, `exit_status_missing`, `command_too_long`, `cancelled` and `partial_failure`
- `error_code` of an argument or the registry: `invalid_argument`, `domain_validation`, `vps_not_found`, `vps_duplicate`, `no_active_vps`, `config`, `json`, `toml_read`, `toml_write`, `crypto`, `xdg_directory`, `unavailable` and `software`
- `error_code` `unexpected` is a failure with no code of its own, with exit 1 and `retryable` `false`
- `error_class` is one of `transient`, `permanent`, `cancelled` and `partial`
- `error_class` includes `partial` (A2): it shipped with G-ERR-R02 and was missing from the enum, so a strict validator rejected the exact envelope the CLI emits for a partial fan-out
- Exit codes 69 (service unavailable, transient) and 70 (internal software failure, permanent) were added by G-ERR-R01
- `retryable` can be true only on exit 74 and exit 69, so a partial fan-out (exit 1), usage (64) and auth (77) failures never ask for a retry
- Exit 74 alone does not make it true: a full disk, a denied permission, a refused TLS certificate, `remote_refused` and `exit_status_missing` exit 74 with `retryable` `false`
- `remote_refused` means that the server refused the path, the permission, the space, the command, the subsystem or the reverse tunnel, or ended `sudo-exec` or `su-exec` without the marker
- A `sudo-exec` or `su-exec` that never prints the marker and keeps waiting ends in `ssh_timeout`, and without the marker the password is never sent
- `exit_status_missing` means that the command ended with no exit code, so it may have run
- On a `partial_failure` read `retryable` of each host in the batch document instead of the one of the envelope
- `retryable` is also false when part of the remote work already happened, such as a finished `--step`
- A command that started and was cut by the deadline or a signal always has `retryable` false, even with a confirmed end, because part of its work may be done
- An `ssh-cli sftp rm`, `ssh-cli sftp rmdir`, `ssh-cli sftp mkdir` or `ssh-cli sftp rename` whose answer was lost also has it false, because the change may have happened
- A signal after the request of those four verbs exits 129, 130 or 143 with no envelope, although the change may have happened too
- `retryable` is false on any exit, 74 included, when `remote_process_may_be_running` is `true`, and `suggestion` says to check the server before repeating
- A timeout after the command started keeps `error_class` `transient`, so decide a retry by `retryable` and never by `error_class`
- `error_code` `cancelled` is new in 0.5.7: SIGHUP, SIGINT or SIGTERM on one host, with an unconfirmed end, prints this envelope with `error_class` `cancelled`, `exit_code` 129 for SIGHUP, 130 for SIGINT or 143 for SIGTERM, `remote_process_may_be_running` `true` and `retryable` `false`
- Its `message` is `operation cancelled by signal`, always in English, and text mode prints instead a localized warning that the remote command may still be running
- A signal on one host whose end the server confirmed prints no envelope, only the partial output on stdout if there is any
- An upload on one host that a signal cut after it may have changed the file on the server prints the `cancelled` envelope too, without `remote_process_may_be_running`, and its `message` ends with `the file on the server may already have changed`
- That same ending appears in the `message` of an upload cut by the deadline or refused midway, which keeps its own `error_code`, such as `ssh_timeout`
- A fleet stopped by a signal never prints the `cancelled` envelope, it prints the `exec-batch` document with `remote_process_may_be_running` on each host whose end was not confirmed
- `message` is stable English by contract (B2): the human text mode localizes the same failure through `i18n::localized_error_text`, but the JSON payload must never change with the host locale, so `error_code` is the only stable discriminator and agents branch on it
- Secrets in list/show payloads: empty password is JSON `null` (key-only hosts)
- Non-empty password is the masked string (`FIXED_MASK`) in `ssh-cli vps show` and `ssh-cli vps list`, never raw credentials
- A redacted `ssh-cli vps export --json` does not mask: `password` is `""`, and `sudo_password`, `su_password` and `key_passphrase` are `null` (G-E2E-10)
- There is no schema for `ssh-cli secrets status` key material (command never emits the primary key)
- Treat status JSON as non-sensitive metadata only
- Keyring may still accept the legacy `secrets-master-key` read alias
- CRUD success events are not uniformly schematized: `vps-edited` and `vps-renamed` have dedicated documents (`vps-edit.schema.json`, `vps-rename.schema.json`) since 0.5.6, `vps-import` has `vps-import.schema.json` since 0.5.6 too, while `vps-added`, `vps-removed` and `vps-connected` have none
- `secrets_key_auto_created` of `vps-added` is `true` when that call created the primary key and `false` otherwise, always inside that document (never a second stdout event)
- Parsers should treat the `event` field as discriminator
- Not every payload carries `event`: `ssh-cli exec`, `ssh-cli sudo-exec`, `ssh-cli su-exec`, the single-host `ssh-cli health-check`, `ssh-cli vps show`, `ssh-cli secrets status` and the three `ssh-cli locale` commands emit an object with no `event` key at all, and `ssh-cli vps list` emits a bare JSON array with no envelope around it
- A parser that branches on `event` first, and treats its absence as a malformed document, rejects the output of those ten commands
- Branch on the invoked command
- Use `event` only where the schema lists it
- Discovery envelopes: `ssh-cli commands` emits `event: "commands"` and `ssh-cli schema` emits `event: "schema-catalog"` (catalog list)
- No dedicated `.schema.json` files are required for those discovery envelopes, parse via the `event` discriminator
- `telemetry` in doctor output is always false
- Names from the registry or the server stay unescaped in JSON, so a control character arrives as the JSON escape `\u001b`, while the text modes and `local.invalid_host_names` print it as `\u{1b}`

### Release notes 0.5.7 — remote process and raw bytes
- Each failed host in the batch documents gains the optional `error_code` and `retryable`
- `sftp-transfer` and `sftp-batch` gain `skipped`
- `tunnel-closed` gains the `reason` `session_closed` and the optional `forwards_failed`
- `vps-show`, `vps-list` and `vps-export` gain the optional `tls_ca`, and `updated` of `vps-edit` and `vps-rename` gains that same name
- `tls-acme-challenge` gains `next_command`, and its `dns_name` and `dns_value` can be empty
- `error_code` gains `remote_refused`, `exit_status_missing` and `cancelled`, and `not_attempted` appears only per host
- `retryable` can now be `false` with exit 74, as for a full disk or a refusal by the server, so that exit alone no longer asks for a repetition
- `exit_code` of a command ended by a signal is now 128 plus the number of the signal, or 255, where 0.5.6 printed `null` and exited 0
- A command that ends without an exit code now also prints the `exit_status_missing` envelope and exits 74, where 0.5.6 exited 0
- `truncated_stdout` and `truncated_stderr` are now also `true` when the run was cut before the end of the output
- `secrets_at_rest` and `at_rest` now say `plaintext` while any stored secret is in clear text, and `encrypted` in a profile with no key and no secret, unless `--allow-plaintext-secrets` is on
- `exec`, `sudo-exec`, `su-exec` and `exec-batch` gain the optional `stdout_base64` and `stderr_base64`
- `error-envelope` and each `exec-batch` result gain the optional `remote_process_may_be_running`
- Each `exec-batch` result gains the optional `truncated_stdout` and `truncated_stderr`
- An interrupted `exec`, `sudo-exec` or `su-exec` now prints its partial output on stdout, with `exit_code` `null`, where 0.5.6 printed only the error
- No required field changed, so a reader of the 0.5.6 documents that ignores unknown fields keeps working
### Release notes 0.5.6 — audit closure
- `vps-show.schema.json` now publishes two shapes through `anyOf`: the full body, and the body that carries `agent_shape`, and only `--select` drops the fields outside the selection, so `anyOf` is the correct keyword and `oneOf` would reject `--truncate-content` alone
- `vps-doctor.schema.json` publishes the same two shapes through `anyOf`: the full envelope requires `event`, `ok`, `local` and `ssh_probe`, while the second carries `agent_shape`, and only `--select` drops the fields outside the selection, and `--truncate-content` or a collection-only flag keep the envelope whole
- The reduced shape exists because a single record became reducible in 0.5.6: `--select` and `--truncate-content` reach it, while the collection flags stay inert and are named under `agent_shape.ignored`
- An unshaped run keeps the full shape byte for byte
### Release notes 0.5.6 — edit and rename
- `ssh-cli vps rename <NAME> <NEW_NAME>` and `ssh-cli vps edit <NAME> --name <NEW>` change a host name natively, and every credential stays readable under the new name
- Eight clear flags remove a field instead of overwriting it: `--clear-tags`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-key`, `--no-agent-socket`
- `--dry-run` now covers eight operations
- Three new documents, `vps-edit.schema.json`, `vps-rename.schema.json` and `vps-import.schema.json`, replace the old assumption that these CRUD events had no schema

### Release notes 0.5.5 — target-designation security release
- Fixes GAP-SSH-EXEC-ARGC-001: `ssh-cli exec`/`ssh-cli sudo-exec`/`ssh-cli su-exec` decided the target host by positional count
- So `ssh-cli exec <HOST> --step <CMD>` executed the host name as a remote binary on whatever host `ssh-cli connect` last selected
- BREAKING: a lone positional is now a usage error
- Reach the active marker with the new `--use-active <COMMAND>`
- The single-host envelope gained `target_resolved` and `target_source`, so bind new consumers to those
- `host_resolved` and `host_source` are the 0.5.5 read aliases
- The envelope also gained `active_fallback`, and `ssh-cli doctor` now reports `local.active_vps`

### Release notes 0.5.4 — security and agent-native release
- Fixes a remote pre-auth DoS in the SSH banner path (A1)
- Stops server-sent setuid bits landing on downloaded files (A3)
- Closes the world-readable window on ACME/mTLS private keys (A2)
- Adds payload-shaping flags applied before serialization: `--select`, `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only`, `--truncate-content`, `--max-output-bytes`
- BREAKING: partial multi-host failure now exits 1 (was 65)
- BREAKING: a non-loopback `--bind` requires `--i-accept-network-exposure`
- New `tunnel_closed` event


## Português Brasileiro
- Este diretório versiona contratos JSON legíveis por máquina para payloads stdout/stderr do ssh-cli (0.5.7)
- Ele guarda 25 arquivos de schema, e `ssh-cli schema` lista os mesmos 25 nomes (o nome do arquivo sem `.schema.json`)
- Descoberta em tempo de execução: `ssh-cli schema` lista o catálogo embarcado
- `ssh-cli schema <name>` emite um schema (G-E2E-02)
- Os schemas são embarcados no binário, então `ssh-cli schema <name>` sempre bate com a release instalada
- O `ssh-cli doctor` da raiz é um alias de `ssh-cli vps doctor` (G-E2E-03)
- Formato da saída: um documento JSON clássico de raiz única por evento (objeto ou array da RFC 8259), e não um fluxo JSONL
- A primeira exceção é `ssh-cli tunnel --json`, que escreve dois documentos, um por linha: `tunnel_listening` e depois `tunnel_closed`
- A segunda exceção é `ssh-cli exec`, `ssh-cli sudo-exec` e `ssh-cli su-exec` com `--step`, que imprimem um documento por passo, cada um com os campos extras `step` e `command`
- A terceira exceção é `ssh-cli vps add --check`, que imprime o objeto do `health-check` e depois `vps-added` quando a sonda dá certo
- A saída é compacta (uma linha e um LF no final), em UTF-8 sem BOM, exceto a de `ssh-cli schema <name>`, que imprime o arquivo de schema como está guardado, indentado
- JSON indentado não faz parte do contrato com o agente
- Os schemas descrevem a saída padrão, e as flags globais de redução a alteram sob pedido
- `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only` e `--max-output-bytes` reduzem só coleções: o array puro de `ssh-cli vps list`, o array `results` dos envelopes batch e o array `entries` do `ssh-cli sftp ls`
- `--select` e `--truncate-content` reduzem coleções e também um objeto único como `ssh-cli vps show` ou `ssh-cli doctor`, e uma flag de coleção passada a um objeto único é nomeada em `agent_shape.ignored`
- Um envelope reduzido ganha `agent_shape` com `input_count`, `output_count` e `dropped`, mais `content_truncated` ou `output_truncated` quando se aplicam
- Em um objeto único o `agent_shape` guarda `selected`, `content_truncated` e `ignored` no lugar deles, cada um só quando se aplica
- O corpo JSON do `ssh-cli vps export` ignora as flags de redução, e só o resumo impresso com `-o` as segue
- `--count-only` troca o array por `count`, o número de itens que sobram depois das outras flags, e `ssh-cli vps list --count-only` imprime `{"count":N}`
- `--select` remove campos e `--count-only` remove o array, então um documento reduzido pode não ter campos que o schema exige
- `agent_shape` e `count` são propriedades opcionais de `health-check-batch`, `exec-batch`, `scp-batch`, `sftp-batch`, `sftp-list` e `dry-run`
- No `dry-run` só o plano do `ssh-cli vps import` tem um array para reduzir, o `hosts`, e todo outro plano recebe o `agent_shape` de objeto único
- Leia `replaces_existing` de um plano `ssh-cli vps import --dry-run` sem redução, porque `--limit`, `--filter` ou `--count-only` podem esconder o host que seria sobrescrito

### Comandos e o que cada um imprime
- A tabela lista os 48 comandos com o que cada um imprime em stdout quando dá certo, e o nome do schema é o que se passa ao `ssh-cli schema <name>`
- O JSON vem com `--json`, com `--output-format json` ou sozinho quando stdout não é um terminal, e nenhum schema descreve o modo texto
- `ssh-cli commands`, `ssh-cli schema <name>` e todo plano de `--dry-run` imprimem JSON também no modo texto, enquanto o `ssh-cli completions` imprime um script mesmo com `--json`
- Com `--dry-run` os oito comandos que o aceitam imprimem `dry-run` no lugar do próprio documento
- Uma falha de qualquer comando imprime o `error-envelope` em stderr, com as exceções listadas abaixo no `error-envelope.schema.json`
- A coluna da frota vale para `--all`, `--hosts` e, em `ssh-cli exec`, `ssh-cli sudo-exec` e `ssh-cli su-exec`, também `--tags`, e uma seleção de um host só imprime o documento de lote do mesmo jeito
- O `ssh-cli scp` com vários arquivos imprime `scp-batch` mesmo para um host só, com uma linha por arquivo
- O `ssh-cli sftp` com vários arquivos imprime um único `sftp-transfer` para um host só, e uma linha por host na frota
- Nesse `sftp-transfer` um envio traz o primeiro arquivo em `local` e a pasta em `remote`, um download traz a pasta em `local` e o primeiro arquivo em `remote`, e `bytes` é o total de todos os arquivos

| Comando | `event` em stdout | Schema | Schema da frota |
|---|---|---|---|
| `ssh-cli vps add` | `vps-added` | nenhum no catálogo | sem frota |
| `ssh-cli vps list` | array, sem `event` | `vps-list` | sem frota |
| `ssh-cli vps remove` | `vps-removed` | nenhum no catálogo | sem frota |
| `ssh-cli vps rename` | `vps-renamed` | `vps-rename` | sem frota |
| `ssh-cli vps edit` | `vps-edited`, ou `vps-renamed` com `--name` | `vps-edit` | sem frota |
| `ssh-cli vps show` | objeto, sem `event` | `vps-show` | sem frota |
| `ssh-cli vps path` | `vps-path` | nenhum no catálogo | sem frota |
| `ssh-cli vps doctor` | `vps-doctor` | `vps-doctor` | `ssh_probe` do mesmo documento, com `--probe-ssh` |
| `ssh-cli vps export` | `vps-export` | `vps-export` | sem frota |
| `ssh-cli vps import` | `vps-import` | `vps-import` | sem frota |
| `ssh-cli connect` | `vps-connected` | nenhum no catálogo | sem frota |
| `ssh-cli exec` | objeto, sem `event` | `exec` | `exec-batch` |
| `ssh-cli sudo-exec` | objeto, sem `event` | `sudo-exec` | `exec-batch` |
| `ssh-cli su-exec` | objeto, sem `event` | `su-exec` | `exec-batch` |
| `ssh-cli scp upload` | `scp-transfer` | `scp-transfer` | `scp-batch` |
| `ssh-cli scp download` | `scp-transfer` | `scp-transfer` | `scp-batch` |
| `ssh-cli sftp upload` | `sftp-transfer` | `sftp-transfer` | `sftp-batch` |
| `ssh-cli sftp download` | `sftp-transfer` | `sftp-transfer` | `sftp-batch` |
| `ssh-cli sftp ls` | `sftp-list` | `sftp-list` | sem frota |
| `ssh-cli sftp mkdir` | `sftp-fs-op` | `sftp-fs-op` | sem frota |
| `ssh-cli sftp rmdir` | `sftp-fs-op` | `sftp-fs-op` | sem frota |
| `ssh-cli sftp rm` | `sftp-fs-op` | `sftp-fs-op` | sem frota |
| `ssh-cli sftp stat` | `sftp-fs-op` | `sftp-fs-op` | sem frota |
| `ssh-cli sftp rename` | `sftp-fs-op` | `sftp-fs-op` | sem frota |
| `ssh-cli tunnel` | `tunnel_listening`, depois `tunnel_closed` | `tunnel-listening` e `tunnel-closed` | sem frota |
| `ssh-cli health-check` | objeto, sem `event` | `health-check` | `health-check-batch` |
| `ssh-cli secrets status` | objeto, sem `event` | nenhum no catálogo | sem frota |
| `ssh-cli secrets init` | `secrets-init` | `secrets-init` | sem frota |
| `ssh-cli secrets reencrypt` | `secrets-reencrypt` | `secrets-reencrypt` | sem frota |
| `ssh-cli completions` | texto, o script do shell | nenhum no catálogo | sem frota |
| `ssh-cli commands` | `commands` | nenhum no catálogo | sem frota |
| `ssh-cli schema` | `schema-catalog`, ou o próprio schema quando se passa um nome | nenhum no catálogo | sem frota |
| `ssh-cli doctor` | `vps-doctor` | `vps-doctor` | `ssh_probe` do mesmo documento, com `--probe-ssh` |
| `ssh-cli locale show` | objeto, sem `event` | nenhum no catálogo | sem frota |
| `ssh-cli locale set` | objeto, sem `event` | nenhum no catálogo | sem frota |
| `ssh-cli locale clear` | objeto, sem `event` | nenhum no catálogo | sem frota |
| `ssh-cli tls provider` | `tls-provider` | nenhum no catálogo | sem frota |
| `ssh-cli tls paths` | `tls-paths` | nenhum no catálogo | sem frota |
| `ssh-cli tls mtls list` | `tls-mtls-list` | nenhum no catálogo | sem frota |
| `ssh-cli tls mtls import` | `tls-mtls-import` | nenhum no catálogo | sem frota |
| `ssh-cli tls mtls show` | `tls-mtls-show` | nenhum no catálogo | sem frota |
| `ssh-cli tls mtls remove` | `tls-mtls-remove` | nenhum no catálogo | sem frota |
| `ssh-cli tls acme account create` | `tls-acme-account-create` | nenhum no catálogo | sem frota |
| `ssh-cli tls acme account show` | `tls-acme-account-show` | nenhum no catálogo | sem frota |
| `ssh-cli tls acme issue` | `tls-acme-challenge` | nenhum no catálogo | sem frota |
| `ssh-cli tls acme complete` | `tls-acme-complete` | nenhum no catálogo | sem frota |
| `ssh-cli tls acme status` | `tls-acme-status` | nenhum no catálogo | sem frota |
| `ssh-cli tls acme list` | `tls-acme-list` | nenhum no catálogo | sem frota |

### Campos das saídas sem schema
- 23 dos 48 comandos imprimem algo que nenhum schema do catálogo descreve, e as linhas abaixo dão os campos que eles imprimem
- Todo documento com `event` também tem `ok` `true`, então as linhas abaixo não citam nenhum dos dois
- `ssh-cli vps add`: `name` e `secrets_key_auto_created`, sempre presentes, mais `key_file` e `key_source` (`xdg_file`) quando `secrets_key_auto_created` é `true`
- `ssh-cli vps remove` e `ssh-cli connect`: `name`
- `ssh-cli vps path`: `path`
- `ssh-cli secrets status`, sem `ok`: `encryption_active`, `key_source` (`none`, `file`, `keyring` ou `xdg_file`), `key_file`, `plaintext_opt_out` e `at_rest` (`encrypted` ou `plaintext`)
- `ssh-cli commands`: `bin`, `version` e `tree`, onde cada comando tem `name`, `about`, `aliases`, `args` e `subcommands`
- Cada item de `args` no `ssh-cli commands` tem `id`, `long`, `short`, `value_name`, `required`, `repeatable`, `takes_value` e `hidden`
- `ssh-cli schema`: `schemas`, um array de objetos com `name` e `file`
- `ssh-cli locale show`, sem `ok`: `resolved`, `current`, `source` (`cli_flag`, `persisted`, `system` ou `default`), `available`, `system_raw`, `persisted_raw`, `preference_path`, `direction` e `script`
- `system_raw` e `persisted_raw` do `ssh-cli locale show` valem `null` quando não há nada a mostrar
- `ssh-cli locale set`: `ok`, `lang`, `path` e `applies`, que é sempre `next_invocation_unless_overridden`
- `ssh-cli locale clear`: `ok` e `cleared`, os dois `true`
- `ssh-cli tls provider`: `provider`, `installed`, `min_rustls` e `stack`
- `ssh-cli tls paths`: `tls_root`, `mtls_dir`, `acme_dir` e `acme_account`
- `ssh-cli tls mtls list`: `identities`, um array de nomes
- `ssh-cli tls mtls import` e `ssh-cli tls mtls show`: `name`, `cert_path` e `key_path`
- `ssh-cli tls mtls remove`: `name`
- `ssh-cli tls acme account create` e `ssh-cli tls acme account show`: `present`, `path` e `directory` (`production` ou `staging`, ou `null` quando não está registrado)
- `ssh-cli tls acme issue`: `domain`, `directory`, `order_url`, `dns_name`, `dns_value`, `created_at` e `next_command`, a chamada do `ssh-cli tls acme complete` a rodar em seguida
- `dns_name` e `dns_value` do `ssh-cli tls acme issue` são textos vazios quando a CA não pede desafio
- `ssh-cli tls acme complete`: `domain`, `has_cert`, `has_key`, `has_pending_order`, `cert_path` e `key_path`, os dois últimos `null` quando o arquivo não existe
- `ssh-cli tls acme status` e `ssh-cli tls acme list`: `domains`, um array de objetos com os campos do `ssh-cli tls acme complete`

### Detalhes de cada documento
- O cadastro de hosts em disco usa o schema v3, que grava os nomes em inglês e ainda lê os antigos em português
- Os schemas daqui descrevem o que a CLI imprime em stdout e stderr, não o arquivo TOML completo de hosts
- Valide os parsers dos agentes contra estes schemas antes de tratar um campo como estável
- Um campo desconhecido no import é ignorado (Must-Ignore, o padrão do serde)
- `tests/gaps_v072_schema_conformance.rs` valida envelopes reais impressos pelo binário contra estes arquivos
- `vps-list.schema.json` cobre `ssh-cli vps list --json`
- `vps-edit.schema.json` cobre `ssh-cli vps edit <name> --json` (`event: "vps-edited"`, ou `vps-renamed` quando `--name` renomeia)
- `updated` está sempre presente e nomeia os campos cujo valor armazenado mudou, na ordem de aplicação, cada um no máximo uma vez, então dá para separar o que foi pedido do que mudou de fato
- Os itens vêm de 20 nomes: `host`, `port`, `user`, `password`, `key_path`, `key_passphrase`, `use_agent`, `agent_socket`, `timeout_ms`, `max_command_chars`, `max_output_chars`, `sudo_password`, `su_password`, `disable_sudo`, `tls`, `tls_sni`, `tls_client_cert`, `tls_client_key`, `tls_ca` e `tags`
- Fica vazio quando todo valor pedido já coincidia ou quando a invocação só renomeou o host
- Edição que não muda nada sai 0 com `vps-edited` e `updated: []`, e invocação sem nenhuma flag de campo, rename ou limpeza sai 64
- `previous_name` só aparece quando `--name` renomeou o host
- Trocar o método de autenticação primário (`--key`, `--password`, `--use-agent`) também lista cada campo limpo que tinha valor, como `key_path` ou `password`
- `--no-tls` limpa `tls_sni`, `tls_client_cert`, `tls_client_key` e `tls_ca`, e lista cada um que tinha valor
- `vps-rename.schema.json` cobre `ssh-cli vps rename <name> <new-name> --json` (`event: "vps-renamed"`)
- O `updated` dele usa os mesmos 20 nomes
- `active_rewritten` diz se o marcador do `ssh-cli connect` acompanhou o rename, e `target_source` é sempre `argv` porque o verbo nunca lê o marcador
- `target_resolved` é o nome que o host tinha antes da invocação em `vps-edited`, `vps-renamed` e no plano de dry-run, então depois de um rename ele vale `previous_name`, nunca o `name` novo
- `ssh-cli vps rename` não é idempotente: repeti-lo depois de um sucesso sai 66, então confirme com `ssh-cli vps show <new-name>`
- `vps-import.schema.json` cobre `ssh-cli vps import --file <FILE> --json` (`event: "vps-import"`)
- `imported` conta todo host gravado, e `replaced` é o array ordenado dos nomes de hosts preexistentes que o import sobrescreveu, sempre presente e vazio quando não há nenhum (desde a 0.5.6)
- Um import que perderia uma credencial guardada ou as configurações de TLS de um host, ou liberaria de novo o sudo onde `disable_sudo` está ligado, sai 64 e não imprime `vps-import`
- Um arquivo que traz outra forma de login é aceito e troca a senha ou a chave antiga daquele host, e o JSON mostra só o nome do host em `replaced`
- O plano de `--dry-run` continua o evento `dry-run` com `operation: "vps-import"` e `replaces_existing`, documentado no `dry-run.schema.json`
- `vps-show.schema.json` cobre `ssh-cli vps show <name> --json`
- `vps-show.schema.json` publica duas formas com `anyOf`: o registro completo, e o registro que carrega `agent_shape` quando `--select`, `--truncate-content` ou uma flag de coleção foi passada, com `anyOf` e não `oneOf` porque as duas últimas mantêm o registro inteiro e um `--truncate-content` sozinho casaria com as duas variantes
- `vps-list.schema.json` publica duas formas de item com `anyOf`: o registro completo por `items.anyOf[0].$ref` → `vps-show.schema.json`, e o registro reduzido produzido por `--select`, que mantém só as chaves de topo projetadas por `items.anyOf[1]`
- O item reduzido da lista não carrega `agent_shape`, porque `vps list` devolve array puro e o relatório de redução vai para o stderr como `{"event":"agent-shape"}`
- Uma chave projetada que não existe é omitida e nunca vira `null`, então um item pode ser um objeto vazio e ainda seguir o schema
- Os schemas `vps-show` / `vps-list` aceitam `password` como JSON `null` ou como a string mascarada (GAP-SSH-JSON-001 / 0.4.0), e um host sem senha, que entra só por chave, aparece com `null`
- Um valor não vazio nunca é a credencial real
- `max_command_chars` e `max_output_chars` iguais a 0 querem dizer sem limite, em `vps-show`, `vps-list` e `vps-export`
- `vps-doctor.schema.json` cobre `ssh-cli vps doctor --json` e o `ssh-cli doctor --json` da raiz (mesmo payload)
- Sob `local` ele carrega `secrets_at_rest`, `secrets_key_source`, `secrets_key_file`, `secrets_plaintext_opt_out`, `telemetry: false` e `active_vps` (o nome que o `ssh-cli connect` marcou por último, `null` quando não há nenhum)
- `secrets_at_rest`, e o `at_rest` do `ssh-cli secrets status`, dizem `plaintext` enquanto houver um segredo guardado em claro, mesmo quando existe chave, e o `ssh-cli secrets reencrypt` conserta, e sem nenhum segredo guardado dizem como o próximo seria guardado
- Ele também carrega `config_dir_exposed` (booleano, sempre presente), `invalid_host_names` (array de strings escapadas, sempre presente, vazio quando todo nome é válido) e `config_dir_permissions` (string octal de quatro dígitos como `0700`, ausente fora do Unix)
- O objeto `local.runtime`, sempre presente, guarda `os`/`arch`/WSL/container/CI/Termux/sandbox, e `ssh_probe` é `null` a menos que `--probe-ssh` tenha rodado
- O objeto `ssh_probe` não é um documento `health-check-batch`: ele carrega `event`, `max_concurrency`, `hosts`, `failures` e `results`, e não tem `batch_run_id`
- `permissions` é o modo do `config.toml` como string sem zero à esquerda, como `600`, ou `missing` quando o arquivo não existe e `n/a` fora do Unix
- Leia com `ssh-cli doctor --json --select local.config_dir_exposed`
- O `--select` global projeta o objeto do doctor diretamente, e o envelope reduzido carrega `agent_shape`
- Leia `local.telemetry`, e não `telemetry`: o nome solto dá `null`
- `exec.schema.json` cobre `ssh-cli exec ... --json`
- `sudo-exec.schema.json` cobre `ssh-cli sudo-exec ... --json`
- `su-exec.schema.json` cobre `ssh-cli su-exec ... --json`
- `ssh-cli exec`, `ssh-cli sudo-exec` e `ssh-cli su-exec` sempre carregam `exit_code`, que vale `null` quando o lado remoto não informou nenhum
- Um comando encerrado por sinal tem `exit_code` 128 mais o número do sinal (137 para KILL, 143 para TERM), ou 255 quando o sinal não tem número portável, e a CLI sai com 1
- `truncated_stdout` e `truncated_stderr` valem `true` quando a saída passou do limite, e também quando um timeout, uma sessão que caiu ou um sinal veio antes de a saída terminar de chegar
- Saída parcial: um `ssh-cli exec`, `ssh-cli sudo-exec` ou `ssh-cli su-exec` interrompido por timeout, sessão que caiu ou sinal ainda imprime este objeto quando já tinha produzido saída, antes do erro no stderr, e o `exit_code` `null` a identifica
- Na saída parcial as duas flags de truncamento valem `true` a menos que o servidor já tivesse avisado o fim da saída, como em um comando que fecha a própria saída e continua rodando
- O objeto sozinho não significa sucesso, então leia primeiro o código de saída do processo: ele decide o resultado, como 74 para timeout ou sessão que caiu e 129, 130 ou 143 para sinal
- Com `--step` a saída parcial é um documento a mais, com o `step` e o `command` do passo interrompido
- `stdout_base64` e `stderr_base64` são opcionais e só aparecem quando o trecho entregue tem bytes que não são UTF-8 válido, guardando esses bytes exatos, enquanto `stdout` e `stderr` trazem caracteres de substituição no lugar deles
- Um caractere partido ao meio pelo limite de saída não conta como perda, então ele não traz os campos base64
- `--truncate-content` remove um campo base64 maior que o limite em vez de cortá-lo
- `health-check.schema.json` cobre `ssh-cli health-check --json` (host único)
- `health-check-batch.schema.json` cobre `ssh-cli health-check --all --json` (`event: "health-check-batch"`)
- `exec-batch.schema.json` cobre `ssh-cli exec --all --json`, `ssh-cli sudo-exec --all --json` e `ssh-cli su-exec --all --json` (`event: "exec-batch"`)
- Com `--step` numa frota, o `stdout` de cada host junta os passos atrás de linhas de cabeçalho `--- step <i>: <command> ---`, e `exit_code` é o primeiro código diferente de zero, ou 0 quando todo passo teve sucesso
- Quando o passo zero sai 127 em um host, os passos restantes daquele host não rodam e o `error` dele diz isso
- Cada resultado da frota também pode trazer `stdout_base64`, `stderr_base64` e `remote_process_may_be_running`, que vale `true` ou fica ausente, nunca `false`
- O `stdout` e o `stderr` de um host interrompido trazem a saída parcial do passo interrompido, ao lado do `error` dele com o motivo
- Com um comando forçado no servidor, o exit 0 do `ssh-cli exec`, ou do `ssh-cli sudo-exec` sem senha, não prova que o comando pedido rodou, porque o código é o do comando forçado
- Um resultado da frota omite `exit_code` quando o host não informou nenhum, o que inclui um host interrompido sem passo anterior diferente de zero, então trate o campo ausente como `null`
- Cada resultado da frota traz `truncated_stdout` e `truncated_stderr` só quando valem `true`, enquanto o objeto de um host só sempre traz os dois
- `scp-batch.schema.json` cobre `ssh-cli scp upload --all --json` e `ssh-cli scp download --all --json` (`event: "scp-batch"`)
- `target_source` no `scp-batch` vale `selector` na frota e `argv` quando um host só recebe ou envia vários arquivos
- Na frota com vários arquivos cada linha se chama `host:path`, e um host que não começou ou não conectou tem uma linha só, apenas com o nome dele
- Nos quatro documentos de lote e no `ssh_probe` do `vps-doctor`, cada host que falha traz `error_code` e `retryable` ao lado de `error`, e quando o host teve sucesso os dois ficam ausentes nos documentos de lote e `null` no `ssh_probe`
- O `error_code` de um host usa os valores do envelope de erro mais `not_attempted`, um host que o `--fail-fast` nem iniciou, com `retryable` `true`
- Um host parado por sinal tem `error_code` `cancelled` e `retryable` `false`, mesmo com `--fail-fast`
- A opção `--timeout` do `ssh-cli health-check` não altera os campos do schema de resposta
- A opção global `--max-concurrency N` (só na linha de comando, com fórmula automática quando omitida) limita quantos hosts e quantas conexões de túnel correm ao mesmo tempo (no JSON ela só aparece como `max_concurrency` dentro dos envelopes de lote)
- `scp-transfer.schema.json` cobre o sucesso em stdout de `ssh-cli scp upload --json` / `ssh-cli scp download --json` (somente arquivos regulares, sem diretórios / sem `-r`)
- O campo `event: "scp-transfer"` é obrigatório (IO-009, que vem da 0.4.x e foi mantido na linha 0.5.4)
- Desde a linha 0.5.4 ele também traz `mtime_preserved` e `durable` (G-SCP-R01/R02): manter a data e fazer o fsync da pasta são tentativas sem garantia, e esses booleanos dizem o que aconteceu de fato, em vez de deixar um exit 0 sem ressalva
- Os dois só falam do arquivo local de um download, então num envio são sempre `true` e nada dizem sobre o servidor
- `sftp-transfer.schema.json` cobre `ssh-cli sftp upload --json` / `ssh-cli sftp download --json` (`event: "sftp-transfer"`, `recursive` opcional)
- `skipped` no `sftp-transfer`, e em cada resultado com sucesso do `sftp-batch`, é o número de links, FIFOs e dispositivos que uma árvore deixou de fora, então um valor acima de 0 não é uma cópia inteira
- Prefira a versão 0.5.3 ou mais nova (integridade do upload, G1)
- O que acontece na execução e não vira campo do schema: o SETSTAT envia atime e mtime juntos (G3)
- Uma falha do `set_metadata` que grava os metadados no servidor faz o envio falhar (G4)
- Os bits de permissão são mascarados por direção: `SFTP_PERM_MASK` `0o7777` na saída, no upload (G12/G19), e `SFTP_PERM_MASK_UNTRUSTED` `0o0777` na entrada, no download, desde a 0.5.4 (A3), então setuid/setgid/sticky enviados pelo servidor nunca chegam ao arquivo local
- Uma falha do `set_permissions` local faz o download SFTP falhar (G18)
- `sftp-list.schema.json` cobre `ssh-cli sftp ls --json` (`event: "sftp-list"`)
- `sftp-fs-op.schema.json` cobre `ssh-cli sftp mkdir --json`, `ssh-cli sftp rmdir --json`, `ssh-cli sftp rm --json`, `ssh-cli sftp rename --json` e `ssh-cli sftp stat --json` (`event: "sftp-fs-op"`)
- `sftp-batch.schema.json` cobre `ssh-cli sftp upload --all --json` e `ssh-cli sftp download --hosts a,b --json` (`event: "sftp-batch"`)
- Num cancelamento todo host pedido mantém ao menos uma linha em `results` (G5/G17), inclusive no `health-check-batch`, e o resto é preenchido como cancelado ou `not attempted`
- O `ssh-cli scp` com vários arquivos em um host só também mantém uma linha por arquivo no cancelamento
- `tunnel-listening.schema.json` cobre o evento que o `ssh-cli tunnel ... --json` imprime em stdout depois de abrir a porta (`event: "tunnel_listening"`)
- Depois do `tunnel_listening`, o prazo que vence encerra o processo com exit 0 (não é campo do schema, veja AGENTS / TUN-002)
- O prazo que vence antes de a porta abrir continua saindo 74
- `tunnel-closed.schema.json` cobre o evento de encerramento em stdout (`event: "tunnel_closed"`), emitido em todos os finais depois do `tunnel_listening`
- Um túnel que termina antes de a porta abrir não imprime nenhum dos dois documentos
- `reason` separa `deadline` / `signal` / `accept_error` / `session_closed`, o último novo na 0.5.7 para uma conexão que morreu com o túnel aberto
- `accept_error` e `session_closed` vêm com `ok` `false`, e o processo sai 74 depois do evento
- Um sinal imprime `tunnel_closed` e depois encerra o processo com exit 143 após SIGTERM, 130 após SIGINT ou 129 após SIGHUP
- `forwards_served` e `capacity_waits` informam se algo conectou e se `--max-concurrency` foi o gargalo
- `forwards_failed`, novo na 0.5.7, conta as de `forwards_served` que nunca chegaram ao destino, e é opcional no schema para os eventos antigos continuarem válidos
- Os dois schemas de tunnel carregam `mode` desde a 0.5.4 (`local` / `socks5` / `streamlocal` / `reverse`)
- Ele é o discriminador que diz como ler os campos vizinhos: sob `reverse` quem escuta é o servidor SSH, e sob `socks5` não existe destino único
- O default é `local`, então eventos anteriores à 0.5.4 continuam válidos
- `dry-run.schema.json` cobre o plano emitido no lugar da execução de uma operação destrutiva sob `--dry-run` (`event: "dry-run"`)
- É emitido em JSON mesmo no modo texto, porque prévia existe para ser comparada
- Ele cobre exatamente oito operações: `ssh-cli vps remove`, `ssh-cli vps import`, `ssh-cli vps edit`, `ssh-cli vps rename`, `ssh-cli sftp rm`, `ssh-cli sftp rmdir`, `ssh-cli secrets init` e `ssh-cli secrets reencrypt`, e o enum de `operation` lista todas
- `--dry-run` em comando que não o implementa é recusado com exit 64, nunca aceito e ignorado
- Em `vps-remove`, `vps-edit` e `vps-rename` o plano também ecoa `target_resolved`, `target_source` (`argv`), `host_resolved` e `host_source` depois de uma busca bem-sucedida
- `hosts_to_reencrypt` está sempre presente no plano de `secrets-init` e vale 0 sem `--force`
- `vps-export.schema.json` cobre `ssh-cli vps export --json` (`event: "vps-export"`, redacted por omissão, GAP-SSH-UX-001 / 0.5.4)
- O corpo de `ssh-cli vps export` segue o formato de saída resolvido, então em qualquer stdout que não é um terminal ele casa com este schema mesmo sem `--json`
- Somente `--output-format text` produz corpo TOML, que este schema não cobre
- Com `--include-secrets` o corpo JSON traz `password`, `key_passphrase`, `sudo_password` e `su_password` em texto claro
- Com `-o`/`--output` o arquivo recebe o export e o stdout leva só um resumo com `ok`, `event`, `format`, `include_secrets` e `path`, sem `hosts`
- O schema aceita exatamente um de dois formatos por `oneOf`: o corpo (`schema_version` e `hosts`) ou o resumo (`path` e `format`)
- No modo texto o `-o` imprime uma mensagem simples em vez de JSON
- O campo de usuário é `user` no export JSON e `username` no corpo TOML, e o import TOML também lê o legado `usuario`
- `secrets-init.schema.json` cobre `ssh-cli secrets init --json` (`event: "secrets-init"`)
- `key_source` `file` no `secrets-init` só aparece com `--secrets-key-file` e sem `--force`, e a chave que a chamada criou fica então em `key_file` ou no keyring do sistema, não no arquivo que você passou
- `secrets-reencrypt.schema.json` cobre `ssh-cli secrets reencrypt --json` (`event: "secrets-reencrypt"`)
- `error-envelope.schema.json` cobre payloads de falha em stderr quando o modo de erros JSON está ativo (`--json` / `--output-format json` global / JSON efetivo em scp e tunnel): campos `exit_code`, `error_code`, `error_class`, `retryable`, `message`, opcionais `remote_exit_code`, `suggestion` e `remote_process_may_be_running`, mais o trio opcional de proveniência `target_resolved`, `target_source` e `active_fallback` com os aliases de leitura `host_resolved` e `host_source`
- Linhas de log podem vir antes do envelope em stderr, então leia como envelope a última linha que é um objeto JSON válido
- `remote_process_may_be_running` vale `true` ou fica ausente, e `true` diz que o servidor não confirmou o fim do comando remoto depois de um timeout, um sinal ou uma sessão que caiu
- A ausência dele não prova o fim em todos os casos: um processo que perdeu o pai e foi para uma sessão própria pode continuar vivo sem o campo
- `ssh-cli scp` e `ssh-cli sftp` nunca o trazem, então confira o servidor depois de um `ssh-cli scp upload` que parou em um FIFO que ninguém lê, porque o `scp` remoto pode ficar esperando lá sem nenhum sinal no JSON
- Erros de uso não trazem envelope: o exit 2 do parser de argumentos e o exit 64 de um `--filter` malformado saem em texto puro no stderr mesmo com `--json`, então só erros de execução casam com `error-envelope.schema.json`
- O exit 141 (pipe quebrado no stdout) também não traz envelope, o stderr fica vazio ou só com texto puro, e o documento no stdout fica incompleto
- O trio fica ausente, nunca vazio, quando a falha antecede a resolução do alvo: `None` diz que nenhum host foi escolhido, enquanto `""` afirmaria que um host foi escolhido e não tem nome, e só uma das duas coisas é verdade
- `target_resolved` e `target_source` são os nomes canônicos, e `host_resolved` e `host_source` são aliases de leitura da 0.5.5 escritos a partir do mesmo valor
- Os aliases nunca estão em `required`, então use os nomes canônicos em código novo
- O trio aparece nas falhas de um host só de `ssh-cli exec`, `ssh-cli sudo-exec`, `ssh-cli su-exec`, `ssh-cli health-check`, `ssh-cli tunnel`, `scp` e `sftp`, e nas falhas de `ssh-cli vps edit`, `ssh-cli vps rename` e `ssh-cli vps add --check` que vêm depois de o host ser achado ou gravado
- Ele nunca aparece em `ssh-cli vps remove`, na frota nem no `ssh-cli scp` com vários arquivos, e por isso o `target_source` do envelope vale `argv` ou `active_marker`
- Quando o comando remoto sai com código diferente de zero, o `ssh-cli exec` ainda imprime o próprio JSON em stdout (com `exit_code`) e o processo sai 1, enquanto o stderr carrega o envelope de erro com `error_code` `command_failed` e `remote_exit_code`
- `error_code` de conexão ou transferência: `connection_failed`, `ssh_connection`, `ssh_timeout`, `channel_failed`, `remote_refused`, `tls`, `timeout`, `io` e `file_not_found`
- `error_code` de login ou chave do servidor: `authentication_failed`, `ssh_authentication`, `host_key_changed`, `sudo_disabled` e `su_password_missing`
- `error_code` de comando ou sinal: `command_failed`, `exit_status_missing`, `command_too_long`, `cancelled` e `partial_failure`
- `error_code` de argumento ou cadastro: `invalid_argument`, `domain_validation`, `vps_not_found`, `vps_duplicate`, `no_active_vps`, `config`, `json`, `toml_read`, `toml_write`, `crypto`, `xdg_directory`, `unavailable` e `software`
- `error_code` `unexpected` é uma falha sem código próprio, com exit 1 e `retryable` `false`
- `error_class` vale `transient`, `permanent`, `cancelled` ou `partial`
- `error_class` inclui `partial` (A2): ele nasceu com o G-ERR-R02 e faltava no enum, então um validador estrito rejeitava o envelope exato que a CLI emite num fan-out parcial
- Os exit codes 69 (serviço indisponível, transitório) e 70 (falha interna de software, permanente) foram acrescentados pelo G-ERR-R01
- `retryable` só pode valer true no exit 74 e no exit 69, então falha parcial de frota (exit 1), de uso (64) e de autenticação (77) nunca pedem nova tentativa
- O exit 74 sozinho não o torna true: disco cheio, permissão negada, certificado TLS recusado, `remote_refused` e `exit_status_missing` saem 74 com `retryable` `false`
- `remote_refused` quer dizer que o servidor recusou o caminho, a permissão, o espaço, o comando, o subsistema ou o túnel reverso, ou terminou o `sudo-exec` ou o `su-exec` sem a marca
- Um `sudo-exec` ou `su-exec` que nunca imprime a marca e continua esperando termina em `ssh_timeout`, e sem a marca a senha nunca é enviada
- `exit_status_missing` quer dizer que o comando terminou sem código de saída, então ele pode ter rodado
- Em um `partial_failure` leia o `retryable` de cada host no documento do lote em vez do que está no envelope
- `retryable` também é false quando parte do trabalho remoto já aconteceu, como um `--step` concluído
- Um comando que começou e foi cortado pelo prazo ou por um sinal sai sempre com `retryable` false, mesmo com o fim confirmado, porque parte do trabalho pode estar feita
- Um `ssh-cli sftp rm`, `ssh-cli sftp rmdir`, `ssh-cli sftp mkdir` ou `ssh-cli sftp rename` com a resposta perdida também o traz false, porque a mudança pode ter acontecido
- Um sinal depois do pedido desses quatro verbos sai 129, 130 ou 143 sem envelope, embora a mudança também possa ter acontecido
- `retryable` vale false em qualquer exit, inclusive 74, quando `remote_process_may_be_running` é `true`, e `suggestion` manda conferir o servidor antes de repetir
- Um timeout depois que o comando começou mantém `error_class` `transient`, então decida uma repetição por `retryable` e nunca por `error_class`
- O `error_code` `cancelled` é novo na 0.5.7: SIGHUP, SIGINT ou SIGTERM em um host, com fim não confirmado, imprime este envelope com `error_class` `cancelled`, `exit_code` 129 para SIGHUP, 130 para SIGINT ou 143 para SIGTERM, `remote_process_may_be_running` `true` e `retryable` `false`
- O `message` dele é `operation cancelled by signal`, sempre em inglês, e o modo texto imprime no lugar um aviso localizado de que o comando remoto pode continuar em execução
- Um sinal em um host cujo fim o servidor confirmou não imprime envelope, só a saída parcial no stdout se houver
- Um envio em um host que um sinal cortou depois de poder ter mudado o arquivo no servidor também imprime o envelope `cancelled`, sem `remote_process_may_be_running`, e o `message` dele termina com `the file on the server may already have changed`
- Esse mesmo final aparece no `message` de um envio cortado pelo prazo ou recusado no meio, que mantém o próprio `error_code`, como `ssh_timeout`
- Uma frota parada por sinal nunca imprime o envelope `cancelled`, ela imprime o documento `exec-batch` com `remote_process_may_be_running` em cada host cujo fim não foi confirmado
- `message` é inglês estável por contrato (B2): o modo texto humano localiza a mesma falha por `i18n::localized_error_text`, mas o payload JSON nunca pode mudar com o locale do host, então `error_code` é o único discriminador estável e agentes ramificam por ele
- Segredos em list/show: senha vazia é JSON `null` (hosts só-chave)
- Senha não vazia é a string mascarada (`FIXED_MASK`) em `ssh-cli vps show` e `ssh-cli vps list`, nunca credenciais cruas
- Um `ssh-cli vps export --json` sem segredos não mascara: `password` vale `""`, e `sudo_password`, `su_password` e `key_passphrase` valem `null` (G-E2E-10)
- Não há schema para o material da chave no `ssh-cli secrets status` (o comando nunca mostra a chave primária)
- Trate o JSON de status só como metadado não sensível
- O keyring ainda pode aceitar o nome antigo `secrets-master-key` na leitura
- Nem todo evento de sucesso do cadastro tem schema: `vps-edited` e `vps-renamed` têm documentos dedicados (`vps-edit.schema.json`, `vps-rename.schema.json`) desde a 0.5.6, `vps-import` também tem o `vps-import.schema.json` desde a 0.5.6, enquanto `vps-added`, `vps-removed` e `vps-connected` não têm nenhum
- `secrets_key_auto_created` do `vps-added` vale `true` quando aquela chamada criou a chave primária e `false` nos outros casos, sempre dentro desse documento (nunca um segundo evento em stdout)
- Parsers devem tratar o campo `event` como discriminador
- Nem todo payload carrega `event`: `ssh-cli exec`, `ssh-cli sudo-exec`, `ssh-cli su-exec`, o `ssh-cli health-check` de um host só, `ssh-cli vps show`, `ssh-cli secrets status` e os três comandos `ssh-cli locale` emitem um objeto sem nenhuma chave `event`, e `ssh-cli vps list` emite um array JSON puro, sem envelope em volta
- Um parser que olha primeiro o `event` e trata a ausência como documento malformado rejeita a saída desses dez comandos
- Ramifique pelo comando invocado
- Use `event` apenas onde o schema o lista
- Envelopes de descoberta: `ssh-cli commands` emite `event: "commands"` e `ssh-cli schema` emite `event: "schema-catalog"` (lista do catálogo)
- Esses envelopes de descoberta não precisam de arquivos `.schema.json` dedicados, leia-os pelo discriminador `event`
- `telemetry` no doctor é sempre false
- Nomes do registro ou do servidor ficam sem escape de terminal no JSON, então um caractere de controle chega como o escape JSON `\u001b`, enquanto os modos texto e `local.invalid_host_names` o imprimem como `\u{1b}`

### Notas de release 0.5.7 — processo remoto e bytes crus
- Cada host que falha nos documentos de lote ganha os opcionais `error_code` e `retryable`
- `sftp-transfer` e `sftp-batch` ganham `skipped`
- `tunnel-closed` ganha o `reason` `session_closed` e o opcional `forwards_failed`
- `vps-show`, `vps-list` e `vps-export` ganham o opcional `tls_ca`, e o `updated` do `vps-edit` e do `vps-rename` ganha esse mesmo nome
- `tls-acme-challenge` ganha `next_command`, e o `dns_name` e o `dns_value` dele podem vir vazios
- `error_code` ganha `remote_refused`, `exit_status_missing` e `cancelled`, e `not_attempted` só aparece por host
- `retryable` agora pode ser `false` com exit 74, como em disco cheio ou recusa do servidor, então esse exit sozinho não pede mais uma repetição
- O `exit_code` de um comando encerrado por sinal agora é 128 mais o número do sinal, ou 255, onde a 0.5.6 imprimia `null` e saía 0
- Um comando que termina sem código de saída agora também imprime o envelope `exit_status_missing` e sai 74, onde a 0.5.6 saía 0
- `truncated_stdout` e `truncated_stderr` agora também valem `true` quando a execução foi cortada antes do fim da saída
- `secrets_at_rest` e `at_rest` agora dizem `plaintext` enquanto houver um segredo guardado em texto claro, e `encrypted` em um perfil sem chave e sem segredo, a menos que `--allow-plaintext-secrets` esteja ligado
- `exec`, `sudo-exec`, `su-exec` e `exec-batch` ganham os opcionais `stdout_base64` e `stderr_base64`
- O `error-envelope` e cada resultado do `exec-batch` ganham o opcional `remote_process_may_be_running`
- Cada resultado do `exec-batch` ganha os opcionais `truncated_stdout` e `truncated_stderr`
- Um `exec`, `sudo-exec` ou `su-exec` interrompido agora imprime a saída parcial no stdout, com `exit_code` `null`, onde a 0.5.6 imprimia só o erro
- Nenhum campo obrigatório mudou, então um leitor dos documentos da 0.5.6 que ignora campo desconhecido continua funcionando
### Notas de release 0.5.6 — fechamento da auditoria
- O `vps-show.schema.json` agora publica duas formas por `anyOf`: o corpo completo, e o corpo que carrega `agent_shape`, e só o `--select` descarta os campos fora da seleção, então `anyOf` é a palavra-chave correta e `oneOf` recusaria `--truncate-content` sozinho
- O `vps-doctor.schema.json` publica as mesmas duas formas por `anyOf`: o envelope completo exige `event`, `ok`, `local` e `ssh_probe`, enquanto o segundo carrega `agent_shape`, e só o `--select` descarta os campos fora da seleção, e o `--truncate-content` ou uma flag de coleção mantêm o envelope inteiro
- A forma reduzida existe porque um objeto único se tornou redutível na 0.5.6: `--select` e `--truncate-content` o alcançam, enquanto as flags de coleção seguem inertes e são nomeadas em `agent_shape.ignored`
- Uma execução sem redução mantém a forma completa byte a byte
### Notas de release 0.5.6 — edição e rename
- `ssh-cli vps rename <NAME> <NEW_NAME>` e `ssh-cli vps edit <NAME> --name <NEW>` mudam o nome do host nativamente, e toda credencial continua legível sob o nome novo
- Oito flags de limpeza removem o campo em vez de sobrescrevê-lo: `--clear-tags`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-key`, `--no-agent-socket`
- `--dry-run` agora cobre oito operações
- Três documentos novos, `vps-edit.schema.json`, `vps-rename.schema.json` e `vps-import.schema.json`, substituem a antiga suposição de que esses eventos CRUD não tinham schema

### Notas de release 0.5.5 — release de segurança de designação de alvo
- Corrige GAP-SSH-EXEC-ARGC-001: `ssh-cli exec`/`ssh-cli sudo-exec`/`ssh-cli su-exec` decidiam o host alvo pela contagem de posicionais
- Assim `ssh-cli exec <HOST> --step <CMD>` executava o nome do host como binário remoto no host que `ssh-cli connect` selecionara por último
- BREAKING: um único posicional agora é erro de uso
- Alcance o marcador ativo com a nova `--use-active <COMMAND>`
- O envelope de um host só ganhou `target_resolved` e `target_source`, então use esses dois em código novo
- `host_resolved` e `host_source` são os aliases de leitura da 0.5.5
- O envelope também ganhou `active_fallback`, e o `ssh-cli doctor` passa a reportar `local.active_vps`

### Notas de release 0.5.4 — release de segurança e agent-native
- Corrige um DoS remoto no banner SSH, antes da autenticação (A1)
- Impede que bits setuid enviados pelo servidor caiam no arquivo baixado (A3)
- Fecha a janela de leitura pública em chaves privadas ACME/mTLS (A2)
- Adiciona flags de redução de payload aplicadas antes da serialização: `--select`, `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only`, `--truncate-content`, `--max-output-bytes`
- BREAKING: falha parcial multi-host agora sai com exit 1 (era 65)
- BREAKING: `--bind` fora do loopback exige `--i-accept-network-exposure`
- Novo evento `tunnel_closed`
