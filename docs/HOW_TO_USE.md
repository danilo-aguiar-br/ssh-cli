# How to Use ssh-cli


> Go from install to your first remote command.

- Read this document in [Portuguese (pt-BR)](HOW_TO_USE.pt-BR.md)
- Return to [README.md](../README.md) for the full command map
- Product line documented here: 0.5.7
- This page covers all 48 leaf commands and all 91 distinct flags: the 27 global flags and the 64 flags that exist only after a subcommand
- `-h, --help` and `-V, --version` sit outside that count, and `ssh-cli --version` prints `ssh-cli 0.5.7` followed by the build commit in parentheses
- The outputs in "Expected output without a host" and "Host-bound commands" were measured on the 0.5.7 binary, with a throwaway config directory and a throwaway local `sshd`, and only the `sudo-exec` one still comes from 0.5.6
- The `su-exec` success output and the three Automatic Certificate Management Environment (ACME) network commands were not run, so they list schema or source fields
- Host names, addresses and `duration_ms` in the other examples are illustrative, and their shapes match the measured runs


## Prerequisites
- Install Rust 1.89 or newer via rustup, the minimum supported Rust version (MSRV)
- Keep a C compiler on the build machine, because the `aws-lc-sys` crate behind the `aws_lc_rs` Transport Layer Security (TLS) provider compiles C
- Ensure network reachability to the target SSH host
- Hold either a password or a private key for that host, in the OpenSSH or PKCS#8 format, and an RSA key needs at least 2048 bits
- Prefer a writable XDG Base Directory (XDG) config home for multi-host storage
- Run on Linux, the validated system, while macOS and Windows were not validated by execution, see [CROSS_PLATFORM.md](CROSS_PLATFORM.md)
- Install with `cargo install ssh-cli --locked` and use 0.5.3 or newer, that is the floor for Secure Copy Protocol (SCP) and SSH File Transfer Protocol (SFTP) integrity and this page documents 0.5.7
- Do not rely on crates.io 0.3.9 for SCP, that release advertised transfer but the wire protocol was broken
- Prefer 0.5.3 or newer for SFTP, earlier builds could truncate remote files to zero bytes on upload (G1)
- Verify with `sha256sum` after every transfer


## What Is New in 0.5.7
- `exec` sends the command text as you wrote it, with no `sh -c` wrapper, and the shell of the server interprets it
- A timeout, SIGHUP, SIGINT or SIGTERM ends the remote command, first with TERM and then with KILL, and on an OpenSSH server on Unix it also reaches the processes of `sudo-exec` and `su-exec`
- A timeout, a dropped session or a signal no longer loses the text already produced: it goes to stdout before the error, with `exit_code` `null`, and with `truncated_stdout` and `truncated_stderr` `true` unless the server had already reported the end of the output
- A command that started and was cut by the deadline or a signal always has `retryable: false`, even with a confirmed end, because part of its work may be done
- When the server does not confirm the end, the error envelope carries `remote_process_may_be_running: true` and `retryable: false`, and text mode prints a warning after the error, in the system language
- After SIGHUP, SIGINT or SIGTERM on one host that envelope has the new `error_code` `cancelled` and `exit_code` 129, 130 or 143, and no error is printed when the end is confirmed
- The section "When a command is cut by a timeout or a signal" covers a fleet, a second signal and what can stay alive on the server
- `sudo-exec` and `su-exec` send the password only after a marker that the server prints, so a forced command that ignores the requested one does not receive it and the call exits 74
- `--timeout` now also limits the opening of the SFTP session, so a server that stops answering there ends in `ssh_timeout`
- Exit 74 alone no longer means that a repetition helps, so decide by `retryable`, also for each host of a fleet, where a failed host carries `error_code` and `retryable`
- The new codes are `remote_refused` (the server refused), `exit_status_missing` (the command ended with no exit code) and `not_attempted` (a host that `--fail-fast` never started)
- `--password`, `--key` or `--use-agent` on the command line replaces the stored credentials and never falls back to them
- An RSA key of 2048 bits or more now logs in, from a file or from the agent, and a server that has only an RSA host key is accepted
- `secrets init --force` can be interrupted at any moment without losing a stored password, but never delete `secrets.key.next`, because it can be the only key that opens the registry
- On Linux and macOS a `config.toml` that is a link of your own stays a link, and a save goes to the file it points to
- `vps import` exits 64 when it would lose a stored credential or the TLS settings of a host, or allow sudo again
- `sftp upload` of a new file uses a temporary name, a tree is checked whole before the first write and `skipped` counts what it left out
- `sftp download` of a file that grows stops at the size it had at the start, and `scp upload` of a file that announces 0 bytes and has content, as in `/proc`, exits 64 and leaves the file on the server as it was
- A download and `vps export -o` refuse with exit 64 to write over a file of the profile in use, such as `secrets.key`
- A tunnel whose connection died ends with `reason` `session_closed` and exit 74, and `forwards_failed` counts the connections that never reached the destination
- `vps add` and `vps edit` accept `--tls-ca <PATH>`, the PEM file of your own CA, and `vps edit --no-tls-ca` removes it
- The ACME commands that use the network obey `--timeout` and end at the first signal
- A fleet in text mode shows the error of each host in the chosen language, while the JSON stays in English
- `stdout_base64` and `stderr_base64` appear in the `exec` JSON when the output has bytes that are not valid UTF-8
- The exit 127 guard of `--step` now also works in a fleet, host by host
- A server that identifies itself as OpenSSH for Windows is recognized: `sudo-exec` and `su-exec` exit 64, `--description` is not sent and a download ignores the received mode
- Windows and macOS: NOT VALIDATED


## What Is New in 0.5.6
- `russh` 0.65.1 closes RUSTSEC-2026-0492, RUSTSEC-2026-0495 and two GHSA advisories
- `secrets init --keyring` now writes to the operating system store instead of an in-process mock, so the following `secrets status` reports `key_source: keyring` and `encryption_active: true`
- The store entry is scoped by the resolved config directory, so a profile created with `--config-dir` never reads or overwrites the key of the real profile
- `--use-keyring` and `--keyring` both reach the write path, and an unavailable store exits 69 instead of reporting success
- A profile owns exactly one primary key, so `secrets init` refuses with exit 64 when one already exists in either store, and `--force` retires the other source so the rotation leaves one key and the inventory readable
- The minimum Rust version is 1.89, which russh 0.65 requires
- `--select` and `--truncate-content` now reduce a single record, so `ssh-cli doctor --select local.config_dir_exposed` returns that field
- A reduced bare array writes one `{"event":"agent-shape",...}` line to stderr with `input_count`, `output_count` and `dropped`, and `--quiet` suppresses it
- A collection flag passed on a single record is named in `agent_shape.ignored`
- A reduced `vps list` item still validates against `ssh-cli schema vps-list`, which publishes the full item and the reduced item
- `vps list` in text mode sizes each column from its widest cell, and `vps show` in text mode aligns its 22 labels
- Every leaf shows an `Examples:` block in `--help`
- `vps rename <NAME> <NEW_NAME>` and `vps edit <NAME> --name <NEW>` rename natively and every credential stays readable
- `vps edit` switches the authentication method in one call with `--key`, `--password-stdin` or `--use-agent`
- Eight clear flags remove a field instead of overwriting it
- `--dry-run` covers eight operations and the plan of `vps edit`, `vps rename` and `vps remove` echoes the target
- New host names use the strict charset `[A-Za-z0-9._-]`, an older `config.toml` still loads
- `vps doctor` reports `config_dir_exposed`, `config_dir_permissions` and `invalid_host_names` under `local`
- Text mode escapes control and bidi characters as `\u{1b}`, JSON stays unchanged
- `--lock-wait-ms` bounds the config lock and a stuck lock exits 69 instead of hanging
- `commands --json` publishes every argument with `id`, `long`, `short`, `value_name`, `required`, `repeatable`, `takes_value` and `hidden`


## First Command in 60 Seconds

### Install, register, execute

```bash
cargo install ssh-cli --locked
ssh-cli vps add --name demo --host 203.0.113.10 --user ubuntu --key ~/.ssh/id_ed25519 --json
ssh-cli exec demo "echo hi" --json
```

- `vps add` prints one document and registers the host

```json
{"ok":true,"event":"vps-added","name":"demo","secrets_key_auto_created":false}
```

- `exec` prints one JSON object, `duration_ms` varies between runs

```json
{"target_resolved":"demo","target_source":"argv","host_resolved":"demo","host_source":"argv","active_fallback":false,"stdout":"hi\n","stderr":"","exit_code":0,"truncated_stdout":false,"truncated_stderr":false,"duration_ms":112}
```

- Confirm exit code 0 and read `stdout`, `stderr`, `exit_code` and `duration_ms`
- Read `target_resolved`, `target_source` and `active_fallback` to know which host answered, `active_fallback` is true when the host came from the active marker
- `target_source` says where the host came from: `argv`, `active_marker` (from `--use-active`) or `selector` (from `--all`, `--hosts` or `--tags`)
- `host_resolved` and `host_source` repeat the same values as read aliases kept for compatibility, so bind new parsers to `target_resolved` and `target_source`
- A success without `--step` parses as exactly one JSON object on stdout (G8), `--step` prints one object per step
- An empty remote command fails with the technical message `empty command` (always English) and exit 64
- Register a password host with `--password-stdin` so the secret never lands on argv
- The first password write creates `secrets.key` and prints `secrets_key_auto_created: true` on the same `vps-added` document, together with `key_file` and `key_source`
- Expected output for the first password host, `CONFIG_DIR` stands for your config directory

```bash
printf '%s' "$PASS" | ssh-cli vps add --name web1 --host 203.0.113.11 --user ubuntu --password-stdin --json
```

```json
{"ok":true,"event":"vps-added","key_file":"CONFIG_DIR/secrets.key","key_source":"xdg_file","name":"web1","secrets_key_auto_created":true}
```

- Register an agent host with `vps add --use-agent --agent-socket "$SSH_AUTH_SOCK"`, because on Linux and macOS the CLI does not read that variable by itself
- An agent host stored there without the socket is accepted, but every connection to it exits 64
- Run `ssh-cli secrets status --json` and `ssh-cli doctor --json` when paths or encryption mode are unclear
- Discover contracts with `ssh-cli schema` and `ssh-cli commands`


## Core Commands

### Complete command inventory
- The table lists all 48 leaves with the shape of the JSON they print
- `object` means a plain object without an `event` field, `array` means a JSON array of records

| Command | Purpose | Prints |
| --- | --- | --- |
| `ssh-cli vps add` | Register a host with a password, a key or the agent | `vps-added` |
| `ssh-cli vps list` | List registered hosts with secrets masked | array |
| `ssh-cli vps remove` | Remove a host from the registry | `vps-removed` |
| `ssh-cli vps rename` | Rename a host without touching its credentials | `vps-renamed` |
| `ssh-cli vps edit` | Patch, switch or clear host fields | `vps-edited` |
| `ssh-cli vps show` | Show one host with secrets masked | object |
| `ssh-cli vps path` | Print the resolved config path | `vps-path` |
| `ssh-cli vps doctor` | Diagnose paths, schema, secrets mode and the config directory | `vps-doctor` |
| `ssh-cli vps export` | Export the inventory, redacted by default | `vps-export` |
| `ssh-cli vps import` | Import a TOML file or a JSON `vps-export` envelope | `vps-import` |
| `ssh-cli connect` | Mark the active host | `vps-connected` |
| `ssh-cli exec` | Run a remote command | object or `exec-batch` |
| `ssh-cli sudo-exec` | Run a remote command through `sudo` with safe `sh -c` packing, refused on an OpenSSH for Windows server | object or `exec-batch` |
| `ssh-cli su-exec` | Run a remote command through `su` when its password is stored, refused on an OpenSSH for Windows server | object or `exec-batch` |
| `ssh-cli scp upload` | Upload regular files, no directories | `scp-transfer` |
| `ssh-cli scp download` | Download regular files with partial file and atomic rename | `scp-transfer` |
| `ssh-cli sftp upload` | Upload a file or a tree with `--recursive` | `sftp-transfer` |
| `ssh-cli sftp download` | Download a file or a tree with `--recursive` | `sftp-transfer` |
| `ssh-cli sftp ls` | List a remote directory | `sftp-list` |
| `ssh-cli sftp mkdir` | Create a remote directory | `sftp-fs-op` |
| `ssh-cli sftp rmdir` | Remove an empty remote directory | `sftp-fs-op` |
| `ssh-cli sftp rm` | Remove a remote file | `sftp-fs-op` |
| `ssh-cli sftp stat` | Stat a remote path | `sftp-fs-op` |
| `ssh-cli sftp rename` | Rename or move a remote path | `sftp-fs-op` |
| `ssh-cli tunnel` | Port-forward with a mandatory deadline, four modes | `tunnel_listening` then `tunnel_closed` |
| `ssh-cli health-check` | Probe connectivity and latency | object or `health-check-batch` |
| `ssh-cli secrets status` | Show the encryption mode without the key | object |
| `ssh-cli secrets init` | Create the primary-key and never print it | `secrets-init` |
| `ssh-cli secrets reencrypt` | Re-cipher the inventory under the current primary-key | `secrets-reencrypt` |
| `ssh-cli completions` | Print shell completion scripts | script text |
| `ssh-cli commands` | Print the command tree with every argument | `commands` |
| `ssh-cli schema` | List the schema catalog or print one schema | `schema-catalog` or schema body |
| `ssh-cli doctor` | Root alias of `vps doctor` | `vps-doctor` |
| `ssh-cli locale show` | Show the resolved language and the winning layer | object |
| `ssh-cli locale set` | Persist the language preference under XDG | object |
| `ssh-cli locale clear` | Clear the stored language preference | object |
| `ssh-cli tls provider` | Show the rustls `CryptoProvider` status | `tls-provider` |
| `ssh-cli tls paths` | Show the XDG TLS layout | `tls-paths` |
| `ssh-cli tls mtls list` | List imported mutual TLS (mTLS) identities | `tls-mtls-list` |
| `ssh-cli tls mtls import` | Import a client certificate and key under a valid name | `tls-mtls-import` |
| `ssh-cli tls mtls show` | Show one identity without private key material | `tls-mtls-show` |
| `ssh-cli tls mtls remove` | Remove an mTLS identity | `tls-mtls-remove` |
| `ssh-cli tls acme account create` | Create an ACME account with `--contact` | `tls-acme-account-create` |
| `ssh-cli tls acme account show` | Show ACME account metadata | `tls-acme-account-show` |
| `ssh-cli tls acme issue` | Start an ACME order with `--domain` and print the challenge | `tls-acme-challenge` |
| `ssh-cli tls acme complete` | Complete the ACME order after the challenge | `tls-acme-complete` |
| `ssh-cli tls acme status` | Show order and certificate status | `tls-acme-status` |
| `ssh-cli tls acme list` | List ACME domains under XDG | `tls-acme-list` |

### Global flags: 27 flags that go before the subcommand
- Write global flags before the subcommand, as in `ssh-cli --config-dir DIR --json vps list`
- The binary also accepts them after the subcommand, so older examples keep working
- The alias `--disableSudo` is accepted wherever the global is, before or after the subcommand, and refused by `vps add` and `vps edit`, which take `--disable-sudo`
- `--timeout` and `--disable-sudo` also exist as local flags and the local one wins
- Shaping flags reduce record collections (the array of `vps list`, `results` of batch envelopes, `entries` of `sftp ls`)
- On a single object such as `vps show`, `exec` on one host, `commands` or `doctor`, only `--select` and `--truncate-content` reduce it, and the report lands under `agent_shape`
- The other six, `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only` and `--max-output-bytes`, leave a single object whole and are named in `agent_shape.ignored`
- `--select` names fields inside each record, so `--select results` returns empty objects and the right call is `--select name,stdout`

| Global flag | Effect |
| --- | --- |
| `--lang LOCALE` | One-shot UI language, `en` or `pt-BR` |
| `-v, --verbose` | Log level `-v` info, `-vv` debug, `-vvv` trace |
| `-q, --quiet` | Silence human success output |
| `--config-dir DIR` | Isolate the config directory, a `.toml` path uses its parent |
| `--no-color` | Disable ANSI colors |
| `--output-format FORMAT` | Pick the output format, JSON when stdout is not a TTY |
| `--json` | Force JSON, alias of `--output-format json` |
| `--select PATHS` | Keep only these dotted paths in each record, alias `--fields` |
| `--filter EXPR` | Keep records matching `key=value`, `key!=value` or `key~substring` |
| `--limit N` | Emit at most N records |
| `--sort PATH` | Sort records ascending by a dotted path |
| `--dedupe-by PATH` | Drop later records that repeat a path value |
| `--count-only` | Replace the records with a count |
| `--truncate-content CHARS` | Shorten long strings by characters |
| `--max-output-bytes BYTES` | Cap the envelope by dropping trailing records |
| `--no-input` | Refuse to read stdin and fail fast, a stdin flag such as `--password-stdin` then exits 64 |
| `--dry-run` | Print the plan of a destructive operation and stop |
| `--lock-wait-ms MS` | Bound the config lock wait in milliseconds, default 5000, range 1 to 300000, then exit 69 |
| `--disable-sudo` | Block `sudo-exec` and `su-exec` for this call, written before `vps add` or `vps edit` it is stored in the record and `--enable-sudo` undoes it |
| `--replace-host-key` | Replace a diverging host key after human review |
| `--allow-plaintext-secrets` | Tests only: allow plaintext secrets at rest |
| `--secrets-key-file PATH` | Use this 64-hex primary-key file for one call |
| `--use-keyring` | Prefer the OS keyring for the primary-key, and `secrets init` writes the new key there |
| `--timeout MS` | Default timeout in milliseconds, 60000 for SSH and 120000 for the ACME commands that use the network, a local `--timeout` wins |
| `--max-concurrency N` | Cap fleet fan-out and tunnel forwards, 1 to 64, automatic when omitted, any other value exits 2 |
| `--fail-fast` | Stop admitting new hosts after the first failure |
| `--scp-file-concurrency N` | Concurrent SCP files on one session, never above the `MaxSessions` of the server |

### Local flags: after the subcommand
- Write local flags after the subcommand, positionals first when the usage line says so
- `[X]` marks an optional positional and `<X>` a required one
- Every command also accepts the 27 global flags above
- A flag marked `(required)` makes the command exit 2 when it is missing, and the positionals in angle brackets are required too
- `--bind`, `--i-accept-network-exposure`, `--timeout-ms` and `--probe-ssh` look global but are local, written before the subcommand they exit 2
- `--max-chars` is the legacy alias of `--max-command-chars`, prefer `--max-command-chars` and `--max-output-chars` on `vps add` and `vps edit`

| Command | Positionals and local flags |
| --- | --- |
| `ssh-cli vps add` | `--name <NAME>` (required) `--host <HOST>` (required) `--port <PORT>` `--user <USER>` (required) `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` `--max-command-chars <N>` `--max-output-chars <N>` `--max-chars <N>` `--sudo-password <SUDO_PASSWORD>` `--sudo-password-stdin` `--su-password <SU_PASSWORD>` `--su-password-stdin` `--disable-sudo` `--tag <TAG>` `--tls` `--tls-sni <NAME>` `--tls-client-cert <PATH>` `--tls-client-key <PATH>` `--tls-ca <PATH>` `--check` |
| `ssh-cli vps list` | `--tag <TAG>` |
| `ssh-cli vps remove` | `<NAME>` |
| `ssh-cli vps rename` | `<NAME>` `<NEW_NAME>` |
| `ssh-cli vps edit` | `<NAME>` `--name <NEW>` `--host <HOST>` `--port <PORT>` `--user <USER>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` `--max-command-chars <N>` `--max-output-chars <N>` `--max-chars <N>` `--sudo-password <SUDO_PASSWORD>` `--sudo-password-stdin` `--su-password <SU_PASSWORD>` `--su-password-stdin` `--disable-sudo` `--enable-sudo` `--tls` `--no-tls` `--tls-sni <NAME>` `--tls-client-cert <PATH>` `--tls-client-key <PATH>` `--tls-ca <PATH>` `--tag <TAG>` `--clear-tags` `--no-key` `--no-agent-socket` `--clear-sudo-password` `--clear-su-password` `--no-tls-sni` `--no-tls-client-cert` `--no-tls-client-key` `--no-tls-ca` |
| `ssh-cli vps show` | `<NAME>` |
| `ssh-cli vps path` | none |
| `ssh-cli vps doctor` | `--probe-ssh` `--hosts <LIST>` |
| `ssh-cli vps export` | `--include-secrets` `-o, --output <PATH>` `--i-understand-secrets-on-stdout` |
| `ssh-cli vps import` | `--file <PATH>` (required) `--allow-incomplete` |
| `ssh-cli connect` | `<NAME>` |
| `ssh-cli exec` | `<VPS> <COMMAND>` `--all` `--hosts <LIST>` `--tags <LIST>` `--use-active` `--step <CMD>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` `--description <DESCRIPTION>` |
| `ssh-cli sudo-exec` | `<VPS> <COMMAND>` `--all` `--hosts <LIST>` `--tags <LIST>` `--use-active` `--step <CMD>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--sudo-password <SUDO_PASSWORD>` `--sudo-password-stdin` `--timeout <MS>` `--description <DESCRIPTION>` |
| `ssh-cli su-exec` | `<VPS> <COMMAND>` `--all` `--hosts <LIST>` `--tags <LIST>` `--use-active` `--step <CMD>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--su-password <SU_PASSWORD>` `--su-password-stdin` `--timeout <MS>` `--description <DESCRIPTION>` |
| `ssh-cli scp upload` | `[VPS] [LOCAL] [REMOTE]...` `--all` `--hosts <LIST>` `--src <PATH>` `--dest <DIR>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli scp download` | `[VPS] [REMOTE] [LOCAL]...` `--all` `--hosts <LIST>` `--src <PATH>` `--dest <DIR>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp upload` | `[VPS] [LOCAL] [REMOTE]...` `--all` `--hosts <LIST>` `--src <PATH>` `--dest <DIR>` `-r, --recursive` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp download` | `[VPS] [REMOTE] [LOCAL]...` `--all` `--hosts <LIST>` `--src <PATH>` `--dest <DIR>` `-r, --recursive` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp ls` | `<VPS_NAME>` `<REMOTE>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp mkdir` | `<VPS_NAME>` `<REMOTE>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp rmdir` | `<VPS_NAME>` `<REMOTE>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp rm` | `<VPS_NAME>` `<REMOTE>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp stat` | `<VPS_NAME>` `<REMOTE>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli sftp rename` | `<VPS_NAME>` `<FROM>` `<TO>` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli tunnel` | `<VPS_NAME>` `<LOCAL_PORT>` `[REMOTE_HOST]` `[REMOTE_PORT]` `--socks5` `--remote-socket <PATH>` `--reverse` `--timeout-ms <MS>` (required) `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--bind <ADDR>` `--i-accept-network-exposure` |
| `ssh-cli health-check` | `[VPS_NAME]` `--all` `--hosts <LIST>` `--use-active` `--password <PASSWORD>` `--password-stdin` `--key <PATH>` `--key-passphrase <KEY_PASSPHRASE>` `--key-passphrase-stdin` `--use-agent` `--agent-socket <PATH>` `--timeout <MS>` |
| `ssh-cli secrets status` | none |
| `ssh-cli secrets init` | `--keyring` `--force` |
| `ssh-cli secrets reencrypt` | none |
| `ssh-cli completions` | `<SHELL>` |
| `ssh-cli commands` | none |
| `ssh-cli schema` | `[NAME]` |
| `ssh-cli doctor` | `--probe-ssh` `--hosts <LIST>` |
| `ssh-cli locale show` | none |
| `ssh-cli locale set` | `<LOCALE>` |
| `ssh-cli locale clear` | none |
| `ssh-cli tls provider` | none |
| `ssh-cli tls paths` | none |
| `ssh-cli tls mtls list` | none |
| `ssh-cli tls mtls import` | `--name <NAME>` (required) `--cert <PATH>` (required) `--key <PATH>` (required) |
| `ssh-cli tls mtls show` | `<NAME>` |
| `ssh-cli tls mtls remove` | `<NAME>` |
| `ssh-cli tls acme account create` | `--staging` `--contact <URL>...` (required) `--force` |
| `ssh-cli tls acme account show` | none |
| `ssh-cli tls acme issue` | `--domain <DOMAIN>` (required) `--staging` `--print-challenge` |
| `ssh-cli tls acme complete` | `--domain <DOMAIN>` (required) |
| `ssh-cli tls acme status` | `--domain <DOMAIN>` |
| `ssh-cli tls acme list` | none |

### Daily operator loop
- List hosts with `ssh-cli vps list --json`
- Show one host with `ssh-cli vps show demo --json`, secrets stay masked
- Patch fields with `ssh-cli vps edit demo --timeout 90000`
- Switch the auth method with `ssh-cli vps edit demo --key ~/.ssh/id_ed25519`, `--password-stdin` or `--use-agent`, each clears the other methods
- Mark the active host with `ssh-cli connect demo`, reach it only with `--use-active`, as in `ssh-cli exec --use-active "uptime" --json`
- Never pipe data into `exec`, which does not forward stdin: give `</dev/null` to a command that reads its input and send the data as a file
- Run privileged work with `ssh-cli sudo-exec demo "systemctl status nginx" --json`
- Elevate with `ssh-cli su-exec` when the `su` password is stored on the host record
- Transfer regular files with `ssh-cli scp upload demo ./app.tgz /tmp/app.tgz`, no directories and no `-r`
- Move directory trees with `ssh-cli sftp upload --recursive demo ./dir /tmp/dir`
- Download with `ssh-cli scp download demo /var/log/app.log ./app.log`
- Parse the transfer with `--json`, the event is `scp-transfer` (`docs/schemas/scp-transfer.schema.json`)
- SCP flags match `exec`: `--timeout`, `--password-stdin`, `--key`, `--key-passphrase` and `--key-passphrase-stdin`
- A missing local or remote file exits 66 with `file not found: <path>` and no stacked `SCP:` prefix
- A failed download leaves the final path untouched, it writes `<random>.ssh-cli.partial` in the destination folder and renames it atomically
- SCP download propagates a `sync_data` failure before the rename (G9)
- Upload streams in 32 KiB chunks and never loads the whole file into RAM
- Preserving mtime and mode is best effort, so read `mtime_preserved` and `durable` on the `scp-transfer` event instead of guessing
- A download from an OpenSSH for Windows server ignores the received mode, over `scp` and `sftp`, and keeps the mode of the existing local file or the system default
- An upload of a read-only local file to a Windows server is expected to leave the file read-only there
- Manage the primary-key with `ssh-cli secrets status`, `ssh-cli secrets init` and `ssh-cli secrets reencrypt`, none prints the key
- The keyring may still accept the legacy `secrets-master-key` alias on read
- Success events when JSON is effective: `vps-added`, `vps-edited` (or `vps-renamed` when `--name` renames), `vps-removed`, `vps-connected` and `vps-import`
- The schema catalog lives in [docs/schemas/README.md](schemas/README.md)

### Expected output without a host
- These commands need no SSH server, so every output below was measured on the 0.5.7 binary with a throwaway `--config-dir`
- `CONFIG_DIR` stands for that directory
- The outputs are JSON because stdout is not a TTY, add `--json` on a terminal
- `vps list` prints an array, `vps show` prints one object, and `vps path`, `connect` and `vps remove` print one event document

```bash
ssh-cli vps list --json --select name,host,user
ssh-cli vps show web1 --json
ssh-cli vps path --json
ssh-cli connect demo --json
ssh-cli vps remove web1 --json
```

```json
[{"host":"203.0.113.10","name":"demo","user":"ubuntu"},{"host":"203.0.113.11","name":"web1","user":"ubuntu"}]
{"name":"web1","host":"203.0.113.11","port":22,"user":"ubuntu","password":"***","key_path":null,"key_passphrase":null,"sudo_password":null,"su_password":null,"timeout_ms":60000,"max_command_chars":1000,"max_output_chars":100000,"disable_sudo":false,"schema_version":3,"added_at":"2026-12-24T05:18:23.700448051+00:00","tags":["prod"]}
{"ok":true,"event":"vps-path","path":"CONFIG_DIR/config.toml"}
{"ok":true,"event":"vps-connected","name":"demo"}
{"ok":true,"event":"vps-removed","name":"web1"}
```

- `vps show` masks a stored secret with three asterisks and prints an absent one as `null`, `added_at` varies
- With `--output-format text`, `vps list` fills the `PASSWORD` column with three asterisks for a host that stores a password and with `(not set)` for a host that uses only a key or the agent
- `vps show` in text mode prints `(not set)` for every empty field, such as `Key path`, `Key passphrase` and `Agent socket`, and the label is not translated
- `doctor` and `vps doctor` print the same `vps-doctor` document, `ssh_probe` stays null until `--probe-ssh` runs, and `--select` reduces it to the requested paths plus `agent_shape`, which is the second shape the schema publishes
- `--hosts` on those two commands picks the hosts to probe, and it exits 64 without `--probe-ssh`

```bash
ssh-cli doctor --json
```

```json
{"event":"vps-doctor","local":{"active_file":"CONFIG_DIR/active","active_vps":null,"config_dir_exposed":false,"config_dir_permissions":"0700","config_path":"CONFIG_DIR/config.toml","exists":true,"hosts":2,"invalid_host_names":[],"known_hosts":"CONFIG_DIR/known_hosts","layer":"--config-dir","permissions":"600","runtime":{"arch":"x86_64","is_ci":false,"is_container":false,"is_termux":false,"is_wsl":false,"os":"linux","sandbox":null},"schema_version":3,"secrets_at_rest":"encrypted","secrets_key_file":"CONFIG_DIR/secrets.key","secrets_key_source":"xdg_file","secrets_plaintext_opt_out":false,"telemetry":false},"ok":true,"ssh_probe":null}
```

- A fresh directory shows `config_dir_exposed` false, `config_dir_permissions` `0700` and an empty `invalid_host_names`
- `secrets status` prints an object without `event`, `secrets init` and `secrets reencrypt` print an event, and none prints the key

```bash
ssh-cli secrets status --json
ssh-cli secrets init --json
ssh-cli secrets reencrypt --json
```

```json
{"at_rest":"encrypted","encryption_active":true,"key_file":"CONFIG_DIR/secrets.key","key_source":"xdg_file","plaintext_opt_out":false}
{"ok":true,"event":"secrets-init","force":false,"key_file":"CONFIG_DIR/secrets.key","key_source":"xdg_file","reencrypted_hosts":0}
{"ok":true,"event":"secrets-reencrypt","hosts":2}
```

- `secrets init` ran in a new directory with no hosts, so `reencrypted_hosts` is 0
- `secrets init` refuses to overwrite an existing key with exit 64 until `--force` is passed, and so it does when the registry already has encrypted secrets
- `at_rest` and the `secrets_at_rest` of `doctor` say `plaintext` while any stored secret is in clear text, even when a key exists, and `secrets reencrypt` fixes it, and with no stored secret they say how the next one would be stored
- `commands` lists the whole tree, `schema` lists the 25 embedded schemas and `locale` prints objects without `event`
- `locale show` names the winning layer in `source`, for example `cli_flag`, `persisted` or `system`
- `completions <SHELL>` prints the script as plain text for `bash`, `elvish`, `fish`, `powershell` or `zsh`, any other shell exits 2

```bash
ssh-cli commands | jaq -c '{bin,event,ok,version,top:(.tree.subcommands|map(.name))}'
ssh-cli schema | jaq -c '{event,ok,count:(.schemas|length)}'
ssh-cli locale show --json
ssh-cli locale set pt-BR --json
ssh-cli locale clear --json
```

```json
{"bin":"ssh-cli","event":"commands","ok":true,"version":"0.5.7","top":["vps","connect","exec","sudo-exec","su-exec","scp","sftp","tunnel","health-check","secrets","completions","commands","schema","doctor","locale","tls"]}
{"event":"schema-catalog","ok":true,"count":25}
{"available":["en","pt-BR"],"current":"en","direction":"ltr","persisted_raw":null,"preference_path":"CONFIG_DIR/lang","resolved":"en","script":"Latn","source":"cli_flag","system_raw":"pt-BR"}
{"applies":"next_invocation_unless_overridden","lang":"pt-BR","ok":true,"path":"CONFIG_DIR/lang"}
{"cleared":true,"ok":true}
```

- The TLS commands read and write the `tls/` tree under the config directory and never touch the network, except `tls acme account create`, `tls acme issue` and `tls acme complete`

```bash
ssh-cli tls provider --json
ssh-cli tls paths --json
ssh-cli tls mtls list --json
ssh-cli tls mtls show edge --json
ssh-cli tls mtls remove edge --json
ssh-cli tls acme account show --json
ssh-cli tls acme list --json
ssh-cli tls acme status --json
```

```json
{"ok":true,"event":"tls-provider","installed":true,"min_rustls":"0.23.18","provider":"aws_lc_rs","stack":"rustls+aws_lc_rs"}
{"ok":true,"event":"tls-paths","acme_account":"CONFIG_DIR/tls/acme/account.json","acme_dir":"CONFIG_DIR/tls/acme","mtls_dir":"CONFIG_DIR/tls/mtls","tls_root":"CONFIG_DIR/tls"}
{"ok":true,"event":"tls-mtls-list","identities":[]}
{"ok":true,"event":"tls-mtls-show","cert_path":"CONFIG_DIR/tls/mtls/edge/cert.pem","key_path":"CONFIG_DIR/tls/mtls/edge/key.pem","name":"edge"}
{"ok":true,"event":"tls-mtls-remove","name":"edge"}
{"ok":true,"event":"tls-acme-account-show","directory":null,"path":"CONFIG_DIR/tls/acme/account.json","present":false}
{"ok":true,"event":"tls-acme-list","domains":[]}
{"ok":true,"event":"tls-acme-status","domains":[]}
```

- `tls mtls show` and `tls mtls remove` ran after `tls mtls import --name edge`, whose output is in the TLS section
- `tls acme status` without `--domain` lists every domain, and with `--domain example.com` it prints one entry with `has_cert`, `has_key` and `has_pending_order`

### Host-bound commands: what they print
- These commands need an SSH server or the ACME server, so the table lists the fields of the published schemas and the blocks after it show the measured runs
- `object` means a plain object without an `event` field, and `Fields` names the fields that always appear
- Run `ssh-cli schema <NAME>` to read the full contract of any event

| Command | Prints | Fields |
| --- | --- | --- |
| `ssh-cli exec` | object or `exec-batch` | `target_resolved`, `target_source`, `active_fallback`, `stdout`, `stderr`, `truncated_stdout`, `truncated_stderr`, `duration_ms` and `exit_code`, plus `stdout_base64` and `stderr_base64` only when bytes are not valid UTF-8 |
| `ssh-cli sudo-exec` | object or `exec-batch` | the same fields as `exec` |
| `ssh-cli su-exec` | object or `exec-batch` | the same fields as `exec` |
| `ssh-cli scp upload` | `scp-transfer` or `scp-batch` | `ok`, `event`, `target_resolved`, `target_source`, `direction`, `vps`, `local`, `remote`, `bytes`, `duration_ms`, plus `mtime_preserved` and `durable` |
| `ssh-cli scp download` | `scp-transfer` or `scp-batch` | the same fields as `scp upload` |
| `ssh-cli sftp upload` | `sftp-transfer` or `sftp-batch` | `ok`, `event`, `target_resolved`, `target_source`, `direction`, `vps`, `local`, `remote`, `bytes`, `duration_ms` and `skipped`, plus `recursive` only with `--recursive` |
| `ssh-cli sftp download` | `sftp-transfer` or `sftp-batch` | the same fields as `sftp upload` |
| `ssh-cli sftp ls` | `sftp-list` | `ok`, `event`, `vps`, `path` and `entries` with `name`, `path`, `kind` and, when present, `size` and `mode` |
| `ssh-cli sftp mkdir` | `sftp-fs-op` | `ok`, `event`, `op`, `vps`, `path` and `duration_ms` |
| `ssh-cli sftp rmdir` | `sftp-fs-op` | the same fields as `sftp mkdir` |
| `ssh-cli sftp rm` | `sftp-fs-op` | the same fields as `sftp mkdir` |
| `ssh-cli sftp stat` | `sftp-fs-op` | the same fields as `sftp mkdir`, plus `kind` and, when present, `size`, `mode` and `mtime` |
| `ssh-cli sftp rename` | `sftp-fs-op` | the same fields as `sftp mkdir`, plus `to` |
| `ssh-cli tunnel` | `tunnel_listening` then `tunnel_closed` | `ok`, `event`, `vps`, `local_port`, `remote_host`, `remote_port`, `timeout_ms`, `bind` and `mode`, then `reason`, `forwards_served`, `forwards_failed`, `capacity_waits` and `duration_ms` |
| `ssh-cli health-check` | object or `health-check-batch` | `name`, `target_resolved`, `target_source`, `status` and `latency_ms` |
| `ssh-cli tls acme account create` | `tls-acme-account-create` | `present`, `path` and `directory` |
| `ssh-cli tls acme issue` | `tls-acme-challenge` | `domain`, `directory`, `order_url`, `dns_name`, `dns_value`, `created_at` and `next_command` |
| `ssh-cli tls acme complete` | `tls-acme-complete` | `domain`, `has_cert`, `has_key`, `has_pending_order`, `cert_path` and `key_path` |

- Batch envelopes carry `batch_run_id`, `max_concurrency` and `results`, and each result starts with `name` plus `ok` or `status`
- These rows ran against a throwaway `sshd` on 127.0.0.1 with a host named `lab`, local and remote paths share one disk under `/tmp/lab`, and `duration_ms` varies
- The `sudo-exec` output is from 0.5.6, where the test account had passwordless sudo and it printed uid 0, and `su-exec` without a stored su password exits 64 with `su_password_missing`
- The ACME rows come from the source structs, because no ACME server was contacted

```bash
ssh-cli sudo-exec lab "id -u" --json
ssh-cli exec lab "echo one" --step "echo two" --json
ssh-cli connect lab --json
ssh-cli exec --use-active "echo active" --json
ssh-cli health-check lab --json
ssh-cli health-check --use-active --json
```

```json
{"target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","active_fallback":false,"stdout":"0\n","stderr":"","exit_code":0,"truncated_stdout":false,"truncated_stderr":false,"duration_ms":195}
{"active_fallback":false,"command":"echo one","duration_ms":5,"exit_code":0,"host_resolved":"lab","host_source":"argv","stderr":"","stdout":"one\n","step":0,"target_resolved":"lab","target_source":"argv","truncated_stderr":false,"truncated_stdout":false}
{"active_fallback":false,"command":"echo two","duration_ms":2,"exit_code":0,"host_resolved":"lab","host_source":"argv","stderr":"","stdout":"two\n","step":1,"target_resolved":"lab","target_source":"argv","truncated_stderr":false,"truncated_stdout":false}
{"ok":true,"event":"vps-connected","name":"lab"}
{"target_resolved":"lab","target_source":"active_marker","host_resolved":"lab","host_source":"active_marker","active_fallback":true,"stdout":"active\n","stderr":"","exit_code":0,"truncated_stdout":false,"truncated_stderr":false,"duration_ms":4}
{"name":"lab","target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","status":"ok","latency_ms":37}
{"name":"lab","target_resolved":"lab","target_source":"active_marker","host_resolved":"lab","host_source":"active_marker","status":"ok","latency_ms":36}
```

- `--step` prints one object per step with `step` (0-based) and `command`, and the positional command is step 0
- `--use-active` shows `target_source` `active_marker` and, on `exec`, `active_fallback` true

```bash
ssh-cli scp upload lab /tmp/lab/payload.bin /tmp/lab/up.bin --json
ssh-cli scp download lab /tmp/lab/up.bin /tmp/lab/down.bin --json
ssh-cli scp upload --all /tmp/lab/payload.bin /tmp/lab/up_all.bin --json
ssh-cli --scp-file-concurrency 2 scp upload lab /tmp/lab/mm1 /tmp/lab/mm2 /tmp/lab/multi --json
```

```json
{"ok":true,"event":"scp-transfer","target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","direction":"upload","vps":"lab","local":"/tmp/lab/payload.bin","remote":"/tmp/lab/up.bin","bytes":14,"duration_ms":7,"mtime_preserved":true,"durable":true}
{"ok":true,"event":"scp-transfer","target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","direction":"download","vps":"lab","local":"/tmp/lab/down.bin","remote":"/tmp/lab/up.bin","bytes":14,"duration_ms":13,"mtime_preserved":true,"durable":true}
{"event":"scp-batch","target_source":"selector","host_source":"selector","batch_run_id":"01a2a681-7d2c-7b53-b349-678abb3fd6b7","direction":"upload","max_concurrency":64,"results":[{"name":"lab","ok":true,"bytes":14,"duration_ms":6,"local":"/tmp/lab/payload.bin"},{"name":"lab2","ok":true,"bytes":14,"duration_ms":7,"local":"/tmp/lab/payload.bin"}]}
{"event":"scp-batch","target_source":"argv","host_source":"argv","batch_run_id":"01a2a681-7d64-7362-a8c4-787980e8903f","direction":"upload","max_concurrency":64,"results":[{"name":"/tmp/lab/mm1","ok":true,"bytes":2,"duration_ms":6,"local":"/tmp/lab/mm1"},{"name":"/tmp/lab/mm2","ok":true,"bytes":2,"duration_ms":7,"local":"/tmp/lab/mm2"}]}
```

- A batch result names the host with `name`, except a multi-file SCP, where `name` is the local file and `target_source` is `argv`
- The target directory of a multi-file SCP must already exist, otherwise each result reports `file not found`
- `--scp-file-concurrency N` opens N parallel SCP channels on one session for a multi-file transfer, and the default is 1
- Keep N at or below the `MaxSessions` of the server, because the CLI asks again for a refused channel for about 1.5 seconds and then fails with `channel_failed`

```bash
ssh-cli sftp upload lab /tmp/lab/payload.bin /tmp/lab/sf.bin --json
ssh-cli sftp download lab /tmp/lab/sf.bin /tmp/lab/sf_down.bin --json
ssh-cli sftp upload --recursive lab /tmp/lab/tree /tmp/lab/tree2 --json
ssh-cli sftp ls lab /tmp/lab/tree2 --json
ssh-cli sftp mkdir lab /tmp/lab/newdir --json
ssh-cli sftp stat lab /tmp/lab/payload.bin --json
ssh-cli sftp rename lab /tmp/lab/newdir /tmp/lab/newdir2 --json
ssh-cli sftp rmdir lab /tmp/lab/newdir2 --json
ssh-cli sftp rm lab /tmp/lab/sf.bin --json
ssh-cli --max-concurrency 1 sftp upload --hosts lab,lab2 /tmp/lab/payload.bin /tmp/lab/hosts.bin --json
```

```json
{"ok":true,"event":"sftp-transfer","target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","direction":"upload","vps":"lab","local":"/tmp/lab/payload.bin","remote":"/tmp/lab/sf.bin","bytes":14,"duration_ms":3,"skipped":0}
{"ok":true,"event":"sftp-transfer","target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","direction":"download","vps":"lab","local":"/tmp/lab/sf_down.bin","remote":"/tmp/lab/sf.bin","bytes":14,"duration_ms":4,"skipped":0}
{"ok":true,"event":"sftp-transfer","target_resolved":"lab","target_source":"argv","host_resolved":"lab","host_source":"argv","direction":"upload","vps":"lab","local":"/tmp/lab/tree","remote":"/tmp/lab/tree2","bytes":4,"duration_ms":6,"recursive":true,"skipped":1}
{"ok":true,"event":"sftp-list","vps":"lab","path":"/tmp/lab/tree2","entries":[{"name":"a.txt","path":"/tmp/lab/tree2/a.txt","kind":"file","size":2,"mode":33188},{"name":"sub","path":"/tmp/lab/tree2/sub","kind":"dir","size":4096,"mode":16877}]}
{"ok":true,"event":"sftp-fs-op","op":"mkdir","vps":"lab","path":"/tmp/lab/newdir","duration_ms":45}
{"ok":true,"event":"sftp-fs-op","op":"stat","vps":"lab","path":"/tmp/lab/payload.bin","duration_ms":0,"kind":"file","size":14,"mode":33188,"mtime":1798089805}
{"ok":true,"event":"sftp-fs-op","op":"rename","vps":"lab","path":"/tmp/lab/newdir","to":"/tmp/lab/newdir2","duration_ms":43}
{"ok":true,"event":"sftp-fs-op","op":"rmdir","vps":"lab","path":"/tmp/lab/newdir2","duration_ms":44}
{"ok":true,"event":"sftp-fs-op","op":"rm","vps":"lab","path":"/tmp/lab/sf.bin","duration_ms":43}
{"event":"sftp-batch","target_source":"selector","host_source":"selector","batch_run_id":"01a2a681-f754-7dc0-97e0-5e1e83a3db69","direction":"upload","max_concurrency":1,"results":[{"name":"lab","ok":true,"bytes":14,"duration_ms":3,"local":"/tmp/lab/payload.bin","skipped":0},{"name":"lab2","ok":true,"bytes":14,"duration_ms":2,"local":"/tmp/lab/payload.bin","skipped":0}]}
```

- `sftp ls` entries carry `kind` (`dir`, `file`, `symlink` or `other`), `size` and `mode` as a decimal number, and `sftp stat` adds `mtime` in epoch seconds
- A recursive transfer adds `recursive` true, `bytes` sums the bytes of the files copied and `skipped` is 1 here because the tree has a link
- `lab` and `lab2` share one disk here, so `--max-concurrency 1` runs one after the other, because at the same time they dispute the new name and one fails with `remote_refused`

```bash
ssh-cli tunnel lab 18081 --socks5 --timeout-ms 1500 --json
ssh-cli tunnel lab 18082 --remote-socket /run/user/1000/bus --timeout-ms 1500 --json
ssh-cli tunnel lab 18083 127.0.0.1 0 --reverse --timeout-ms 1500 --json
```

```json
{"ok":true,"event":"tunnel_listening","vps":"lab","local_port":18081,"remote_host":"*","remote_port":0,"timeout_ms":1500,"bind":"127.0.0.1","mode":"socks5"}
{"ok":true,"event":"tunnel_listening","vps":"lab","local_port":18082,"remote_host":"/run/user/1000/bus","remote_port":0,"timeout_ms":1500,"bind":"127.0.0.1","mode":"streamlocal"}
{"ok":true,"event":"tunnel_listening","vps":"lab","local_port":34791,"remote_host":"127.0.0.1","remote_port":18083,"timeout_ms":1500,"bind":"127.0.0.1","mode":"reverse"}
```

- Only the first document of each tunnel is shown, and one left until its deadline also prints `tunnel_closed` with `reason` `deadline` and exits 0
- Under `--reverse` with `REMOTE_PORT` 0 the server allocated the port and it came back in `local_port`, while `remote_port` echoes the local port you passed

```bash
ssh-cli health-check dead --json
ssh-cli exec badkey "id" --json
ssh-cli --fail-fast --max-concurrency 1 exec --hosts dead,lab "echo hi" --json
```

```json
{"exit_code":74,"error_code":"connection_failed","message":"ssh connection failed: TCP dial failed for 127.0.0.1:1: Connection refused (os error 111)","error_class":"transient","retryable":true,"suggestion":"check the host and the port; if the server expects TLS there, run `vps edit NAME --tls`, with --tls-client-cert and --tls-client-key if it requires mTLS; otherwise retry at most twice with exponential full-jitter backoff (exit 74)","target_resolved":"dead","target_source":"argv","host_resolved":"dead","host_source":"argv","active_fallback":false}
{"exit_code":77,"error_code":"authentication_failed","message":"ssh authentication failed; try --password-stdin, --key PATH, --key-passphrase-stdin, or verify the user","error_class":"permanent","retryable":false,"suggestion":"change credentials (--key / --password-stdin) or host-key policy; do not blind-retry","target_resolved":"badkey","target_source":"argv","host_resolved":"badkey","host_source":"argv","active_fallback":false}
{"event":"exec-batch","batch_run_id":"01a2a67a-2eb1-7172-8efd-a8be8dc63ef1","max_concurrency":1,"results":[{"name":"dead","ok":false,"stdout":"","stderr":"ssh connection failed: TCP dial failed for 127.0.0.1:1: Connection refused (os error 111)","duration_ms":0,"error":"ssh connection failed: TCP dial failed for 127.0.0.1:1: Connection refused (os error 111)","error_code":"connection_failed","retryable":true},{"name":"lab","ok":false,"stdout":"","stderr":"not attempted (fail-fast stopped admission)","duration_ms":0,"error":"not attempted (fail-fast stopped admission)","error_code":"not_attempted","retryable":true}]}
{"exit_code":1,"error_code":"partial_failure","message":"2/2 hosts failed during exec","error_class":"partial","retryable":false,"suggestion":"repeat only the rows with retryable true; the others need a fix first"}
```

- `dead` points to a closed loopback port and `badkey` uses a key the server does not trust, so the envelopes are exit 74 `connection_failed` (retryable) and exit 77 `authentication_failed` (permanent)
- The errors of `health-check` and `exec` on one host carry `target_resolved` and `target_source`, and an unknown host carries neither
- With `--fail-fast` the host that was never started appears in `results` with `ok` false and `not attempted (fail-fast stopped admission)`, and the process exits 1 with `partial_failure` on stderr


## SFTP

### Integrity, trees and metadata
- Prefer product line 0.5.3 or newer for all SFTP work
- G1 fixed upload truncation, earlier builds could open the remote file with attributes that zeroed the content
- Verify with a destination checksum and never trust client-reported byte counts alone (G15)
- Recursive trees use `sftp upload --recursive` and `sftp download --recursive`, with no symlink follow and with depth and listing caps
- `sftp ls` and `sftp download --recursive` stop with exit 64 as soon as one folder passes 100000 entries, and the limit is for each folder
- The whole tree is listed and checked before the first write, and a name that is not UTF-8, or that holds a control character or a backslash, exits 64 with nothing copied
- `skipped` in the `sftp-transfer` JSON counts the links, FIFOs and devices that the tree left out, so read it before you call the copy complete
- On a download, a local subfolder that is a link is refused, while the destination folder itself may be one
- `sftp download --recursive` of a remote folder that is a link exits 64
- A remote file that appears under the final name during an upload is left as it is, and the upload fails with `remote_refused`
- A folder that the CLI creates never stays open to group or others beyond what the source allows
- Two sources with the same final name, such as `a/x b/x`, exit 64 instead of one replacing the other
- In a fleet download that error stays in the row of the host as `invalid_argument`, and the batch exits 1
- A FIFO or a device on the server exits 64 over `sftp` before the file is opened, and `scp download` of a FIFO from OpenSSH fails at once with `remote_refused`
- An `scp upload` to a FIFO that nobody reads stays blocked until the deadline and can leave the `scp` of the server waiting there, and the error does not say so, so check the server before you repeat it
- The local destination of a one-file download exits 64 when it is a folder, a link to a folder, a FIFO or a device, so write the full file name, and a link to a file is replaced by the file
- SETSTAT sends `atime` and `mtime` together (G3) and a mutating `set_metadata` is fail-closed (G4)
- Permission bits are masked by direction: upload uses `SFTP_PERM_MASK` (`0o7777`, G12) and download uses `SFTP_PERM_MASK_UNTRUSTED` (`0o0777`)
- A hostile server therefore cannot put setuid, setgid or sticky on the file you just pulled (A3)
- Multi-file and batch cancel keeps `results.len() == input.len()` with the cancelled remainder filled (G5/G17)
- `sftp ls` and `sftp stat` escape `\n` and `\t` of a remote name in text mode, so a forged name cannot add lines
- Agent JSON uses the schemas `sftp-transfer`, `sftp-list`, `sftp-fs-op` and `sftp-batch` under `docs/schemas/`

### Interrupted transfer over SCP or SFTP
- An `sftp upload` of a new file goes to a temporary name in the same folder and is renamed at the end, so a cut by the deadline, SIGHUP, SIGINT or SIGTERM leaves nothing under the final name
- An `scp` upload, an `sftp` upload over a file that already exists and an `sftp` upload to a folder where the server forbids renaming or removing write straight to the final name, so the same cut can leave half of the file there
- In a folder of an OpenSSH server that lets you create but not remove, `sftp upload` ends with success, an error line on stderr gives the path of the `.ssh-cli.partial` that was left, and the next files of that folder go straight to the final name
- An `sftp` upload over an existing file first removes the group and other permissions that the local file does not have, and only then sends the content
- An `scp` upload over an existing file keeps its old permission until the end of the copy, so whoever could read the old content can read the new one meanwhile, and `sftp` does not have this limit
- An upload over an existing file ends with the permission of the local file, as `scp -p` does, so a 644 file sent over a 600 one leaves it 644, over `scp` and `sftp`
- `scp` sends the real name of the file, including a backslash on a POSIX server, and `scp upload` exits 64 for a local file with a line break in its name
- On a POSIX server the remote path of `scp upload` and of a one-file `scp download` can have a line break, while `sftp` exits 64 for a remote path with a control character
- Send a file whose name has a line break with `sftp upload` and a full remote path without the line break
- `scp upload` of a local file without read permission fails before it creates anything on the server
- `scp` of several files refuses a file when the destination already has a folder with its name
- `scp download` of a file in `/proc` arrives empty, because it announces size 0, and `scp upload` of one exits 64 and leaves the file on the server as it was, so use `sftp`, which carries the content both ways
- An `sftp download` of a file that grows during the copy stops at the size it had at the start, and an upload of one sends what existed at the start, both with exit 0
- A log that is empty when the copy starts arrives empty, with exit 0, even when it grows during the copy
- A file in `/sys` has less content than it announces, so `scp` and `sftp` fail with exit 74 in both directions, and `exec` with `cat` reads a remote one, while `sftp download` says `retryable: true` there although a repetition fails the same way, and the two uploads say `false`
- `sftp upload --recursive` fails on a server that forbids `lstat`, because that question is what keeps the tree from following a link
- Repeat the copy or check the size before using that file, and compare the checksum when it replaced an existing one
- When another program creates the destination during the upload, the call fails and does not write over it
- A download cut the same way leaves the final path untouched, and the CLI removes `<random>.ssh-cli.partial` from the destination folder
- More than one partial file can remain after a SIGKILL, a dead network, a second signal or, outside Linux, a closed terminal, and any `*.ssh-cli.partial` can be deleted when no download is running
- When the server does not confirm the removal of a temporary upload file, stderr gets an error with its path
- Two downloads to the same destination at the same time do not mix, and the last one to finish wins
- Two `scp` uploads to the same remote file at the same time can both succeed with the content mixed, so send under a name of your own in the same folder and then run `ssh-cli exec demo "mv -f -- /srv/app.new-1 /srv/app" --json`
- On one host, except for `scp` with several files or with `--src` and `--dest`, the deadline exits 74 with `retryable: true`, while SIGHUP exits 129, SIGINT 130 and SIGTERM 143, with an error envelope only when an upload may have changed the file on the server
- The `message` of an upload cut that way ends with `the file on the server may already have changed`
- An `sftp rm`, `sftp rmdir`, `sftp mkdir` or `sftp rename` whose answer was lost has `retryable: false`, so check with `sftp stat` first, and Ctrl+C after the request was sent exits 130 with no such warning
- A refusal by the server, such as a denied permission or a full disk there, exits 74 with `error_code` `remote_refused` and `retryable: false`
- A server with no `scp` program, or whose answer is not the `scp` protocol, as one that only accepts SFTP, exits 74 with the same `remote_refused` and `retryable: false`, so use `sftp` there
- A path that is not UTF-8 is refused before the connection: as a source or a destination of `scp` and `sftp` it exits 2 with plain text, and in `--key`, `--agent-socket`, `--tls-client-cert` or `--tls-client-key` it exits 64
- `--timeout` counts once for the connection and again for each file, on one host and in a fleet, and a `--recursive` tree counts as one file
- An `sftp` call with several files gets one more full deadline to open the session, while with one file, a tree, `sftp ls` or `sftp stat` the opening counts in the deadline of the operation
- `sftp rm`, `sftp rmdir`, `sftp mkdir` and `sftp rename` can take twice the deadline after the connection, once to open the session and once for the request
- An SFTP server that stops answering ends in `ssh_timeout`, with exit 74
- The error of a copy cut by the deadline does not say how much arrived, and a repetition starts from zero, so raise `--timeout` before you repeat it
- A connection with no answer from the server for about 60 seconds is closed with any `--timeout`, while a command that only prints nothing is not affected, because the server still answers
- In the measured case, a deadline on an 8 GiB file, no `scp` or SFTP process was left on the server

```bash
ssh-cli sftp upload demo ./payload.bin /tmp/payload.bin --json
ssh-cli exec demo "sha256sum /tmp/payload.bin" --json --select stdout
sha256sum ./payload.bin
```

- Expected `sftp upload` output, `bytes` is the file size and `duration_ms` varies

```json
{"ok":true,"event":"sftp-transfer","target_resolved":"demo","target_source":"argv","host_resolved":"demo","host_source":"argv","direction":"upload","vps":"demo","local":"./payload.bin","remote":"/tmp/payload.bin","bytes":8,"duration_ms":2,"skipped":0}
```

- Compare the two digests, the destination effect is the acceptance criterion


## Verbosity
- The default tracing level is error, so JSON and tunnel stderr stay clean
- The one exception is a reduced bare array: `vps list --json --limit 2` writes `{"event":"agent-shape","input_count":N,"output_count":N,"dropped":N}` to stderr, because a bare array has no room for the report without changing its type
- That line never appears on an unshaped run, and `--quiet` suppresses it like any other stderr line
- Graduated verbosity (G14): `-v` is info, `-vv` is debug and `-vvv` is trace
- Filters are always crate-scoped (`warn,ssh_cli=…`) and never a bare global `debug` (G2)
- That scoping prevents password leaks through `russh::client::encrypted` logs
- Ambient `RUST_LOG` is ignored and only `-v`, `-vv` and `-vvv` control product tracing
- `-q` silences human success output
- Diagnose without leaking a password with `ssh-cli -vv exec demo "true" --json`


## Locale

```bash
ssh-cli locale show
ssh-cli locale set pt-BR
ssh-cli locale clear
ssh-cli --lang en vps list
```

- The preference lives under XDG in the `lang` file and there is no `.env` or product environment language store
- `locale show` reports the resolved language and the winning layer
- The system layer takes the first preference that has a translation, so `fr` followed by `pt_BR` gives Portuguese
- `--lang en` overrides for one call and persists nothing
- Error bodies in JSON stay in English by design, so agents get stable text
- In text mode most errors and warnings follow the chosen language, also the error of each host of a fleet, while `--help` and the headers of a batch stay in English
- The prefix of a warning is `warning:` in English and `aviso:` in Portuguese


## TLS

### SSH-over-TLS, mTLS and ACME

```bash
ssh-cli tls provider
ssh-cli tls paths
ssh-cli tls mtls list
ssh-cli tls mtls import --name edge --cert ./client.pem --key ./client-key.pem
ssh-cli tls mtls show edge
ssh-cli tls mtls remove edge
ssh-cli tls acme account create --contact mailto:ops@example.com
ssh-cli tls acme account show
ssh-cli tls acme issue --domain example.com --print-challenge
ssh-cli tls acme complete --domain example.com
ssh-cli tls acme status --domain example.com
ssh-cli tls acme list
```

- The ACME commands name the domain with `--domain`, a bare positional exits 2
- The stack is rustls with `aws_lc_rs` only, with no OpenSSL or native-tls path
- mTLS identities and ACME material live under XDG `tls/` with secrets at mode 0600
- `tls mtls import --name` refuses control, formatting and bidi characters with exit 64 and creates no directory
- Ordinary Unicode such as `serviço-1` stays accepted
- ACME permanent validation such as `invalidContact` exits 64, do not retry it as 74
- The three ACME commands that use the network stop after 120 seconds, or after `--timeout`, with exit 74 and `error_code` `timeout`, end at the first signal, and refuse `--timeout 0` with exit 64
- Each wait for the CA lasts at most 30 seconds, even with a longer `--timeout`, and then exits 74 with `retryable` `true`, so run `tls acme complete` again
- An order that the CA refused exits 64, and `message` brings the reason of the CA and the DNS TXT record it expected
- Expected `tls mtls import` output for the name `edge`, the paths follow the config directory

```json
{"ok":true,"event":"tls-mtls-import","cert_path":"CONFIG_DIR/tls/mtls/edge/cert.pem","key_path":"CONFIG_DIR/tls/mtls/edge/key.pem","name":"edge"}
```


## Daemon

### There is no daemon
- Treat every invocation as birth, execute, die (one-shot)
- Never expect a background SSH worker from this project
- Bound tunnels with the required `--timeout-ms` so the process still exits


## Advanced Patterns

### Fleet multi-host with bounded concurrency
- Prefer `exec`, `sudo-exec`, `su-exec`, `scp`, `sftp` and `health-check` with `--all` when the registry has more than one host
- One process runs concurrent sessions gated by `--max-concurrency N`, auto from CPUs and RAM, clamped to 1..=64
- Three selectors exist and they are mutually exclusive: `--all`, `--hosts a,b,c` and `--tags t1,t2`
- `--tags` is accepted by `exec`, `sudo-exec` and `su-exec` only, tags come from `vps add --tag`
- `scp`, `sftp` and `health-check` take `--all` and `--hosts`
- The active marker is a fourth, deliberate route: `--use-active` on `exec`, `sudo-exec`, `su-exec` and `health-check`
- Parse batch JSON with `health-check-batch`, `exec-batch`, `scp-batch` and `sftp-batch`, the envelope carries `max_concurrency`
- Do not spawn one command-line interface (CLI) process per host when `--all` is available

```bash
ssh-cli --max-concurrency 8 health-check --all --json
ssh-cli exec --tags prod,edge "echo hi" --json
```

- Expected `health-check --all` output, `batch_run_id` and `latency_ms` vary

```json
{"event":"health-check-batch","batch_run_id":"00000000-0000-7000-8000-000000000000","max_concurrency":8,"results":[{"name":"demo","status":"ok","latency_ms":38},{"name":"demo2","status":"ok","latency_ms":41}]}
```

- Expected `exec --tags` output, one `exec-batch` envelope and no need to enumerate names

```json
{"event":"exec-batch","batch_run_id":"00000000-0000-7000-8000-000000000000","max_concurrency":64,"results":[{"name":"demo2","ok":true,"exit_code":0,"stdout":"hi\n","stderr":"","duration_ms":147}]}
```

- A partial failure exits 1 and prints the error envelope `partial_failure` on stderr

### Shape the payload before it is written
- The eight shaping flags apply before serialization, so the oversized envelope is never built
- Piping stdout through an external JSON tool pays the full token cost first and shrinks the payload afterwards
- The health-check batch reports `status` (`ok` or `error`), so filter on `status` and not on `ok`
- On a batch, `--truncate-content` sets `agent_shape.content_truncated` and `--count-only` keeps the envelope and replaces `results` with `count`

```bash
ssh-cli health-check --all --json --select name,status --filter status!=ok
```

- Expected output, `agent_shape` tells how many records were dropped and the exit code is 1 because one host failed

```json
{"agent_shape":{"dropped":2,"input_count":3,"output_count":1},"batch_run_id":"00000000-0000-7000-8000-000000000000","event":"health-check-batch","max_concurrency":64,"results":[{"name":"down1","status":"error"}]}
```

- The bare array of `vps list` has no room for `agent_shape`, so its reduction report goes to stderr as one JSON line with `"event":"agent-shape"` whenever something was dropped or truncated, and `--quiet` suppresses it
- `--count-only` on a list prints only the count

```bash
ssh-cli vps list --json --count-only
```

```json
{"count":3}
```

### Switch the authentication method in one call
- `--key` clears `password`, `use_agent` and `agent_socket`
- `--password` and `--password-stdin` clear `key_path`, `key_passphrase`, `use_agent` and `agent_socket`
- `--use-agent` clears `password`, `key_path` and `key_passphrase`
- `updated` lists the new method first and then only the cleared fields that held a value
- A different `--key` drops the old passphrase unless the call brings a new one, and the same key path changes nothing
- `--agent-socket` alone implies `--use-agent` and clears `password`, `key_path` and `key_passphrase`
- Two primary auth flags in one `vps edit`, or `--use-agent` with a password or a key in `vps add`, exit 2, `--password` with `--key` in `vps add` exits 64, and a passphrase with no key exits 64 and leaves the record untouched

```bash
ssh-cli vps edit web1 --key ~/.ssh/id_ed25519 --json
```

```json
{"ok":true,"event":"vps-edited","host_resolved":"web1","host_source":"argv","name":"web1","target_resolved":"web1","target_source":"argv","updated":["key_path","password"]}
```

### Rename without retyping a credential
- `ssh-cli vps rename <NAME> <NEW_NAME>` moves the registry key, the stored name and the sibling `active` marker when it points at this host
- `ssh-cli vps edit <NAME> --name <NEW>` reaches the same code path and emits `vps-renamed` too, `vps-edited` is emitted only when nothing is renamed
- Stored secrets stay readable because the record seals them without associated data, so the new name changes nothing about them
- The old export, edit, import detour is no longer needed and it dropped agent authentication
- A name that is invalid, identical to the current one or already taken exits 64 (`vps_duplicate` for a taken name), an unknown source exits 66

```bash
ssh-cli vps rename web1 web-1 --json
```

```json
{"ok":true,"event":"vps-renamed","active_rewritten":false,"host_resolved":"web1","host_source":"argv","name":"web-1","previous_name":"web1","target_resolved":"web1","target_source":"argv","updated":[]}
```

- The nine clear flags are `--clear-tags`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-tls-ca`, `--no-key` and `--no-agent-socket`

### Host fields, SSH-over-TLS and the flags the tables only list
- `vps add` requires `--name`, `--host`, `--user` and one login method: a password, `--key` or `--use-agent`, and the port is 22 unless `--port` says otherwise
- `--timeout` starts at 60000 ms, `--max-command-chars` at 1000 and `--max-output-chars` at 100000, and `0` or `none` removes either character limit
- `--sudo-password` and `--su-password` store the elevation passwords per host, prefer `--sudo-password-stdin` and `--su-password-stdin` so nothing lands on argv
- `--check` runs a health-check right after the add, and a failing probe exits with its own code, such as 74 or 77, after the host was already registered
- `--tls` turns on SSH-over-TLS (rustls) for the host, and `vps edit --no-tls` turns it off again and removes the SNI, the mTLS paths and the CA
- `--tls-sni` sets the TLS server name and defaults to `--host` when omitted, `vps edit --no-tls-sni` clears it
- `--tls-client-cert` and `--tls-client-key` point to the mTLS client certificate and key PEM files, `vps edit --no-tls-client-cert` and `--no-tls-client-key` clear them
- `--tls-ca` points to a PEM file with your own CA, which takes the place of the public CAs for that host, and `vps edit --no-tls-ca` goes back to the public ones
- The CLI stores the absolute path and reads the file again at each connection, so a missing file exits 66 and one with no valid certificate exits 64
- A self-signed server certificate that is itself a CA (`CA:TRUE`) stays refused even when you pass it in `--tls-ca`, so sign the certificate of the server with the CA
- `--tls-sni`, `--tls-client-cert`, `--tls-client-key` and `--tls-ca` exit 64 on a host with TLS off, so pass `--tls` with them, and a host stored that way by an older version keeps connecting without TLS
- Such an old host accepts the other edits, but `vps import` refuses its export with exit 64 until you run `vps edit` with `--tls` or `--no-tls` and export again

```bash
ssh-cli vps add --name t1 --host 127.0.0.1 --user u --key KEY_PATH --tls --tls-sni sni.example.com --tls-client-cert ./client.pem --tls-client-key ./client-key.pem --json
ssh-cli vps edit t1 --no-tls --json
```

```json
{"ok":true,"event":"vps-added","name":"t1","secrets_key_auto_created":false}
{"ok":true,"event":"vps-edited","host_resolved":"t1","host_source":"argv","name":"t1","target_resolved":"t1","target_source":"argv","updated":["tls_sni","tls_client_cert","tls_client_key","tls"]}
```

- `vps show --json` then prints neither `tls` nor `tls_sni`
- `scp` and `sftp` take `--src` (repeatable) with `--dest` (a directory) when one transfer has several sources
- `secrets init --keyring` keeps the primary-key in the OS keyring instead of `secrets.key`
- `tls mtls import` requires `--name`, `--cert` (certificate chain PEM) and `--key` (private key PEM)
- `tls acme account create` requires one or more `--contact` URLs such as `mailto:ops@example.com`, `--staging` picks the Let's Encrypt staging directory and `--force` replaces an existing account
- `tls acme issue --staging` uses the staging directory too, and `--print-challenge` is mandatory in practice because without it the call exits 64
- Its JSON carries `next_command`, the `tls acme complete` call to run, and empty `dns_name` and `dns_value` mean that no challenge is pending and only that command is left
- `tls acme complete` can be repeated after a lost connection or a lost answer, because the private key is saved before the request is sent
- `tls acme account create` cut in the middle can leave an orphan account at the CA, and each repetition creates another one

### Rehearse with --dry-run
- `--dry-run` is accepted only by `vps remove`, `vps import`, `vps edit`, `vps rename`, `sftp rm`, `sftp rmdir`, `secrets init` and `secrets reencrypt`
- Anywhere else it is rejected with exit 64 rather than accepted and ignored, so a rehearsal is never mistaken for an operation that already ran
- The plan of `vps remove`, `vps edit` and `vps rename` echoes `target_resolved`, `target_source` (`argv`), `host_resolved` and `host_source` after the lookup succeeds
- A missing host still exits 66 and creates no directory and no lock file
- The `vps import` preview lists every host under `hosts` with `name`, `replaces_existing` and `incomplete`, so read `replaces_existing` before the real import
- The `secrets init --force` preview reports `hosts_to_reencrypt`, the number of hosts that the rotation re-encrypts under the new key
- The `sftp rm` and `sftp rmdir` previews never connect and never check that the path exists, they echo `vps` and `remote`

```bash
ssh-cli vps remove web1 --dry-run --json
```

```json
{"ok":true,"event":"dry-run","config_path":"CONFIG_DIR/config.toml","dry_run":true,"executed":false,"host_resolved":"web1","host_source":"argv","name":"web1","operation":"vps-remove","target_resolved":"web1","target_source":"argv"}
```

- Expected output of three other previews, `CONFIG_DIR` stands for your config directory

```bash
ssh-cli --json --dry-run vps import --file hosts.json
ssh-cli --json --dry-run secrets init --force
ssh-cli --json --dry-run sftp rm demo /tmp/old.log
```

```json
{"ok":true,"event":"dry-run","config_path":"CONFIG_DIR/config.toml","dry_run":true,"executed":false,"hosts":[{"incomplete":false,"name":"demo","replaces_existing":true},{"incomplete":false,"name":"edge","replaces_existing":true}],"imported":2,"operation":"vps-import","source":"CONFIG_DIR/hosts.json"}
{"ok":true,"event":"dry-run","config_path":"CONFIG_DIR/config.toml","dry_run":true,"executed":false,"force":true,"hosts_to_reencrypt":2,"keyring":false,"operation":"secrets-init"}
{"ok":true,"event":"dry-run","dry_run":true,"executed":false,"operation":"sftp-rm","remote":"/tmp/old.log","vps":"demo"}
```

### Rotate the key and keep the registry safe
- `secrets init --force` creates a new primary-key and re-encrypts every stored secret with it
- The rotation keeps the new key in `secrets.key.next` until the registry is saved, so there is a key that opens it at every moment, and never delete that file, because after an interruption it can be the only one
- `kill -9` during a save of the registry can leave `config.toml.tmp` in the config folder, and the next save replaces it by itself
- On Linux and macOS, when `config.toml` is a link of your own, a save writes to the file it points to and keeps the link, and it exits 74 and changes nothing when that file cannot be written or belongs to another user
- That save rewrites the whole file, so its comments are lost and only its owner can read it, as with any registry
- A save through a link also locks the folder of the real file, so a `config.toml.lock` appears there too, and calls by either folder wait for each other
- `kill -9` during a write of the key, of an export, of a TLS file or of a registry saved through a link can leave a `.tmpXXXXXX` file beside the file being written, with access only for the owner, and nothing removes it, so remove it by hand when no `ssh-cli` is running
- Such a file can hold a key, or the hosts and users readable with the passwords encrypted, and the passwords are in clear text when they were so in the registry or in a JSON export with `--include-secrets`
- After an interruption the registry still opens, but the rotation ends only when you run `secrets init --force` again
- With `--secrets-key-file` the file is only read as the old key and the new key goes to the profile, and the call exits 64 when another `.toml` of the same folder uses that key
- `secrets init --force` exits 64 when `secrets.key` is a link, or when `config.toml` is a link and the folder of the real file has another `secrets.key`, so put the key file itself in the place of its link, or remove that other key, and then rotate
- Storing the first password through a link of `config.toml` also exits 64 when the folder of the real file has another `secrets.key`, because the registry would no longer open from there
- An encrypted TOML export with secrets made before the rotation opens only with the old key, so export again
- Make a new copy of `secrets.key` after each rotation, because the old one does not open the new registry

### Repair a legacy host name and check the config directory
- An older `config.toml` with a name outside `[A-Za-z0-9._-]` still loads, lists and resolves
- `doctor` lists such names, escaped, in `local.invalid_host_names`
- `vps rename '<legacy name>' <new name>` repairs one because the source is not validated
- A name with a control character is refused as a target by `exec`, `health-check`, `--hosts` and `connect` with exit 64
- `doctor` also reports `config_dir_exposed` and `config_dir_permissions` for the config directory
- `--select` reaches the `doctor` object too, as in `ssh-cli doctor --select local.invalid_host_names`, and the blocks below use `jaq` only to print the bare value

```bash
ssh-cli doctor --json | jaq -c '.local.invalid_host_names'
ssh-cli vps rename 'legacy host' legacy-host --json
ssh-cli doctor --json | jaq -c '.local | {invalid_host_names,config_dir_exposed,config_dir_permissions}'
```

```json
["legacy host"]
{"ok":true,"event":"vps-renamed","active_rewritten":false,"host_resolved":"legacy host","host_source":"argv","name":"legacy-host","previous_name":"legacy host","target_resolved":"legacy host","target_source":"argv","updated":[]}
{"invalid_host_names":[],"config_dir_exposed":false,"config_dir_permissions":"0700"}
```

### Safer agent automation
- Feed secrets through stdin flags (`--password-stdin`, `--sudo-password-stdin`, `--su-password-stdin`, `--key-passphrase-stdin`) instead of argv
- Attach shell comments with `--description` for audit-friendly remote history, which goes on a line of its own before the command, so the line numbers in shell errors go up by 1
- The `--description` text is not sent to an OpenSSH for Windows server, because `#` is not a comment in `cmd`
- Disable elevation for untrusted tasks with `--disable-sudo`, per call as a global flag, except before `vps add` or `vps edit`, where it is stored in the record
- Persist the block in the record with `vps edit <NAME> --disable-sudo` and lift it with `--enable-sudo`
- Replace a legitimate host key only after human confirmation, with `--replace-host-key` (trust on first use, TOFU)
- Pass `--no-input` in unattended runs so a missing stdin fails fast
- `--no-input` with a stdin flag such as `--password-stdin` exits 64, because one forbids what the other reads
- The remote `stdout` and `stderr` of `exec` are not escaped, so strip terminal control bytes before showing them to a person
- Decode `stdout_base64` or `stderr_base64` when you need the exact bytes, because invalid UTF-8 becomes replacement characters in the text fields
- Read `retryable` of each failed host in a fleet and repeat only the hosts where it is `true`
- Treat `truncated_stdout` or `truncated_stderr` `true` as output that may be incomplete: it passed the cap, or a timeout, a dropped session or a signal came before the output finished arriving
- Only `vps add --timeout` under 1000 ms warns on stderr, while `vps edit`, `exec` and `health-check` accept it silently
- In a fleet each host result carries `truncated_stdout` and `truncated_stderr` only when they are `true`
- A password on argv (`--password` and its siblings) warns on stderr in every command that takes one, so do not parse that line as an error envelope
- Pass one `--*-stdin` flag per call and never an empty secret, because both mistakes exit 64
- To remove a stored secret use `--clear-sudo-password`, `--clear-su-password` or `--no-key`, which also removes the passphrase
- Expect `--password`, `--key` or `--use-agent` to replace the stored credentials of the host for that call, with no way back to the saved password when it is rejected
- A password option on the command line, such as `--sudo-password-stdin`, `--su-password-stdin` or `--password-stdin`, goes to every host of the call, even one with no stored password
- On `scp --json` or `sftp --json` failure, parse the JSON error envelope on stderr (`exit_code`, `message`)

### When a command is cut by a timeout or a signal
- After a signal, a call to one host prints an error envelope only when the end was not confirmed, while a fleet prints its batch, with `remote_process_may_be_running: true` only on a host whose end was not confirmed
- A second signal sends KILL and returns right away on one host and within about 2 seconds in a fleet, and can leave the remote process alive
- Only an OpenSSH server on Unix that lists its processes confirms the end, so a timeout after the command started on any other server always carries `remote_process_may_be_running: true`, unless the command ended by itself before the first signal
- Check the server before repeating a command whose error carries `remote_process_may_be_running: true`
- Read stdout after a timeout too, because `exit_code` `null` identifies the partial output of the interrupted command, even with `truncated_stdout` and `truncated_stderr` `false` when the server had already reported the end of the output
- The text that arrives after the deadline, while the CLI ends the command, is discarded
- Give the outer process, for each host, `--timeout` × (1 + number of commands) + 6 seconds, because the connection, the command and each `--step` have a full deadline each
- A process that a plain `exec` moved to a session of its own, for example with `setsid`, stays alive on purpose, and the error then carries `remote_process_may_be_running: true`, unless the process had already lost its parent, as with `setsid -f`, and then the warning may not come
- In `exec host 'sudo x'` with a passwordless `sudo`, an `x` that ignores TERM can survive, with the warning, so use `sudo-exec` for a command that must be ended
- Expect a server with `ForceCommand` to run the forced command again when the CLI lists the processes to end a command
- The other limits are in [CROSS_PLATFORM.md](CROSS_PLATFORM.md)

### Run commands with sudo-exec and su-exec
- `sudo-exec` uses the sudo password stored on the host or the one of the call, as in `--sudo-password-stdin`, and with neither it works only where `sudo` asks for no password
- `su-exec` needs the su password stored on the host or the one of the call, as in `--su-password-stdin`, and without it the call exits 64
- Include the prefix `exec </dev/null; ` in a `sudoers` rule that lists the exact text of the command, because `sudo-exec` adds it when it sends a password, and also the comment line when you pass `--description`
- Expect the login files of root, such as `.bashrc`, to be able to read the password of `su-exec`, because they run before it empties the input of the command
- With a csh or tcsh login, `--description` in `sudo-exec` and `su-exec` can fail, because that shell does not accept a line break between quotes
- `sudo-exec` and `su-exec` send the password only after a marker that the server prints before `sudo` or `su`, so a forced command that ignores the requested one does not receive it, and the call exits 74, with `remote_refused` when that command ends or with `ssh_timeout` when it waits for its input until the deadline
- A forced command that records its input and passes the requested command on without a terminal still receives the password
- With a forced command, exit 0 of `exec`, or of `sudo-exec` with no password, does not prove that the requested command ran, because the code is the one of the forced command
- A forced command that accepts only a text that starts with `sudo` or `su` refuses `sudo-exec` and `su-exec` with a password, because an `echo` comes first
- A forced command that runs the requested one inside a terminal, as `script` and other session recorders do, does not work with `sudo-exec` and `su-exec` with a password: the password is not sent and the call exits 74, and when `sudo` asks for none the command has already run
- Where `sudo` asks for no password, remove the stored one with `vps edit <NAME> --clear-sudo-password`, because `log_input` in `sudoers` can record the one that the CLI sent
- When `sudo` asks for a password and the marker of `sudo-exec` arrives only after the deadline or a stop signal, the password is not sent and the command does not run, but `sudo` counts one failed login on the account, even with the right password, so raise `--timeout` before you repeat it, while `su-exec` counts none
- A wrong password in `sudo-exec` can count as two failures on the account, because `sudo` asks again and finds the end of the input

### Export and import
- Export a redacted inventory with `ssh-cli --output-format text vps export -o hosts.toml`
- The body follows the resolved format, so without `--output-format text` or with `--json` it comes out JSON, because an agent's stdout is never a TTY and `--json` always wins
- A redacted export clears every secret: `password` is `""` and `key_passphrase`, `sudo_password` and `su_password` are `null`
- `vps export -o` exits 64 when the path is a file of the profile itself, such as `config.toml`, `secrets.key` or `known_hosts`, and so does a download of `scp` or `sftp`
- That refusal also covers a path that goes through a missing folder followed by `..`, and `<profile>/tls` before that folder exists
- `vps export -o` writes over any other existing file, including another `.toml` registry in the same folder that is not in use
- With `--allow-plaintext-secrets` in a profile without a key, a secret that starts with `sshcli-enc:` exits 64, because that is how the registry marks an encrypted value
- A fake empty `sshcli-enc:` ciphertext is never written
- `vps list` and `vps show` mask non-empty secrets with `FIXED_MASK` (three asterisks)
- Agent JSON export is `ssh-cli vps export --json`, which prints the envelope `vps-export`
- When stdout is not a terminal, `--include-secrets` requires `-o` or `--output`, or `--i-understand-secrets-on-stdout`, otherwise it exits 64, and on a terminal it prints the secrets on the screen. A JSON body carries the passwords in clear text, even with `-o x.toml`, and only the TOML of `--output-format text` keeps them encrypted when the registry is
- Import with `ssh-cli vps import --file hosts.toml` (TOML with English keys or legacy Portuguese aliases) or a JSON `vps-export` envelope
- The user key is `username` in TOML (legacy `usuario`) and `user` in JSON
- `vps import` checks every name first and lists all invalid names at once with exit 64 and nothing written, also under `--dry-run`
- The success event carries `imported` and `replaced`, the sorted names of hosts it overwrote
- An import that would replace an existing host and lose a stored credential or its TLS settings, or allow sudo again where `disable_sudo` is on, exits 64, even with `--allow-incomplete`
- A file that brings another login method for an existing host is accepted, and it replaces the old password or key of that host
- A `key_path` that does not exist on this machine stops the whole import with exit 66, so put the key file in place first
- Use `--allow-incomplete` for redacted or skeleton hosts without full auth
- `vps import --file` with a file that does not exist exits 66 with `file_not_found`, `error_class` permanent and `retryable` false, so check the path instead of retrying
- `added_at` is optional on import and defaults to now
- The wire inventory is schema v3, new writes use English keys and loads still accept the legacy Portuguese aliases
- Re-encrypt a plaintext inventory after an upgrade with `ssh-cli secrets reencrypt`
- An export of a legacy host whose name fails the strict charset restores only after `vps rename`
- The export creates missing output directories with mode 0700 and never changes an existing one
- List and show print an empty password as JSON `null`, a different path from export
- With `-o` the stdout is a short summary of the written file, and the body stays in the file
- The two calls below ran on one profile whose hosts store no secret at all, only a key path or the agent, because an export without `--include-secrets` leaves every secret out

```bash
ssh-cli vps export -o hosts.json --json
ssh-cli vps import --file hosts.json --json
```

```json
{"ok":true,"event":"vps-export","format":"json","include_secrets":false,"path":"CONFIG_DIR/hosts.json"}
{"ok":true,"event":"vps-import","imported":2,"replaced":["demo","edge"]}
```

- When a host there stores a secret, such as a sudo password, the same import exits 64 with `error_code` `invalid_argument`, and nothing is imported
- Its `message` names what would be lost: `import would replace host 'demo' and lose what the file does not bring: sudo password, su password; use an export made with --include-secrets, or remove the host first; nothing was imported`
- To carry the secrets, export with `ssh-cli --output-format text vps export --include-secrets -o hosts.toml` and import that file, whose secrets stay encrypted when the registry is and open only with the same key
- A redacted export of a host that logs in with a password is also refused with exit 64, and `--allow-incomplete` accepts it only where that host does not exist yet, so complete it later with `vps edit`


## Tunnel Modes

### One bind, one SSH session, four shapes
- `tunnel` opens one local bind and one SSH session per invocation (G-PAR-30)
- Several tunnels mean several one-shots with distinct ports
- Every mode requires `--timeout-ms`, a tunnel without a deadline is a daemon and this CLI does not ship one
- Read the JSON `mode` field to know the shape: `local`, `reverse`, `socks5` or `streamlocal`
- Default local forward reaches one fixed remote address

```bash
ssh-cli tunnel prod 15432 10.0.0.5 5432 --timeout-ms 60000 --json
```

- Expected output of a 3 second local tunnel on port 18080, two documents and exit 0

```json
{"ok":true,"event":"tunnel_listening","vps":"demo","local_port":18080,"remote_host":"127.0.0.1","remote_port":22922,"timeout_ms":3000,"bind":"127.0.0.1","mode":"local"}
{"ok":true,"event":"tunnel_closed","vps":"demo","reason":"deadline","bind":"127.0.0.1","local_port":18080,"forwards_served":0,"forwards_failed":0,"capacity_waits":0,"duration_ms":3001,"mode":"local"}
```

- Wait for `tunnel_listening` before using the local port
- `tunnel_closed` carries `reason`, `forwards_served`, `forwards_failed` and `capacity_waits`, which counts the connections that waited for a free slot of `--max-concurrency`
- `forwards_failed` counts the accepted connections that never reached the destination, so a value equal to `forwards_served` points to a closed port or a wrong address on the other side
- `reason` is `deadline` (exit 0), `signal` (exit 129, 130 or 143), `accept_error` (exit 74) or `session_closed` (exit 74), so read it together with the exit code
- `session_closed` means that the connection died with the tunnel open, `ok` is `false` and the error is repeatable
- Too many open files do not end the tunnel, which waits and accepts again, and a silent SOCKS client is dropped at the connection deadline of the host
- A SIGTERM after `tunnel_listening` printed this document and exited 143, and a SIGINT printed the same document and exited 130

```json
{"ok":true,"event":"tunnel_closed","vps":"lab","reason":"signal","bind":"127.0.0.1","local_port":34439,"forwards_served":0,"forwards_failed":0,"capacity_waits":0,"duration_ms":239,"mode":"local"}
```

- A tunnel without `--timeout-ms` is not a daemon, it is a usage error that exits 2
- `--socks5` serves a local SOCKS5 proxy (RFC 1928, no-auth plus CONNECT) and picks the destination per connection, so `REMOTE_HOST` and `REMOTE_PORT` are omitted (G-TUN-R02)
- The proxy refuses BIND and UDP ASSOCIATE and sends host names to the server unresolved, so DNS happens on the remote side
- Under `--socks5` the events report `remote_host` `*` and `remote_port` 0, and under `--remote-socket` they report the socket path in `remote_host` and `remote_port` 0

```bash
ssh-cli tunnel prod 1080 --socks5 --timeout-ms 300000 --json
```

- `--remote-socket` reaches a Unix socket on the server through `direct-streamlocal@openssh.com`, which is how Docker, PostgreSQL and systemd become reachable (G-TUN-R03)
- The socket path must be absolute or the call exits 64, and local existence is never consulted
- The client needs no local Unix socket because locally it only speaks TCP, the server must support the extension
- A Windows client was not validated

```bash
ssh-cli tunnel prod 2375 --remote-socket /var/run/docker.sock --timeout-ms 60000 --json
```

- `--reverse` lets the server listen and deliver back to your local port, for a callback webhook, a remote debugger or an inverted bastion (G-TUN-R01)
- `REMOTE_PORT` may be `0` under `--reverse`, the server allocates the port and reports it in `local_port`
- A local forward cannot accept `0` because there would be nothing to connect to

```bash
ssh-cli tunnel prod 8080 0.0.0.0 9000 --reverse --i-accept-network-exposure --timeout-ms 120000 --json
```

### Bind safety and shutdown
- The local `--bind` defaults to `127.0.0.1` and clap validates it as an IP, so a typo such as `127.0.0..1` exits 2 at parse time (G-TUN-R08)
- The remote bind under `--reverse` is the positional `<remote_host>` and it is deliberately not parsed as an IP, because RFC 4254 gives meaning to names and to the empty string
- A typo there exits 64 from the exposure guard and not 2 from clap
- Under `--reverse` the `--bind` flag is accepted and then ignored, delivery is forced to loopback and nothing warns
- Set the server-side address through `<remote_host>`
- Any routable bind requires `--i-accept-network-exposure` (G-TUN-R13), without it the forwarded service would reach the whole local network in silence
- Under `--reverse` that flag guards the server's bind address, since that is the exposed end
- A reverse tunnel asked for on loopback (`localhost`, `::1` or any 127.0.0.0/8 address) does not need it and refuses connections from outside, even when `GatewayPorts yes` makes the server listen on the network
- A pre-bind timeout still exits 74 and a post-bind deadline exits 0 (TUN-002)
- `tunnel` takes the same auth flags as `exec`: `--password-stdin`, `--key`, `--key-passphrase` and `--key-passphrase-stdin` (CLI-005)


## Configuration

### XDG multi-host registry
- Resolve the config path with `ssh-cli vps path`
- Writes to `config.toml` are atomic with mode 0600 (tempfile, fsync and flock)
- The sibling files `active`, `known_hosts`, `lang` and `secrets.key` live beside the config
- `config.toml.lock` is the registry lock that `--lock-wait-ms` waits on, and a writer that loses the race exits 69 with `retryable` true
- A directory the CLI creates is born 0700, an existing default XDG directory is tightened to 0700 when it is not a symlink and belongs to you
- Any other existing directory is never chmodded, `doctor` shows `config_dir_exposed` and `config_dir_permissions` instead
- `--config-dir something.toml` uses the parent directory for everything: `secrets.key`, `known_hosts`, `active`, `lang` and the TLS files
- Two config tables that normalize to the same name exit 65 with `config has two hosts named ...`, so no host is lost silently
- `known_hosts.lock` and `lang` are created 0600 with no window before the chmod, and `vps export -o new/deep/e.json` creates the missing levels 0700
- Windows has no chmod, so the directory relies on the profile ACL
- Store timeout, `max_command_chars`, `max_output_chars`, sudo and su secrets per host
- Default at-rest encryption is ChaCha20-Poly1305 and secrets become `sshcli-enc:v2:…` blobs, and the legacy `v1` blobs are still read
- Primary-key control is CLI and XDG only, resolved in this order: `--secrets-key-file <PATH>`, the OS keyring under `--use-keyring`, XDG `secrets.key`, then the keyring entry of an earlier `secrets init --keyring`
- With `--use-keyring`, a store that does not answer exits 69 on a write and never creates `secrets.key`, while a read opens the stored secrets with `secrets.key` and exits 69 when it cannot
- When the stored secrets are encrypted and no place has a key, exit 65 means that the store answered without it and exit 69 means that the store did not answer, and no second key is created in either case
- On a machine with no OS keyring, a first secret still creates the key in `secrets.key`
- When the OS keyring hangs with no answer, a SIGINT, SIGTERM or SIGHUP makes the CLI wait up to 4 seconds for it and leave with the code of the signal and no JSON envelope, and the stored passwords still open
- `SSH_CLI_SECRETS_KEY` and `SSH_CLI_SECRETS_KEY_FILE` are never used as a key, and a command that loads the primary key exits 64 with `are not supported` while either is set, unless `--secrets-key-file` gives the key
- That covers `doctor`, `secrets status` and `secrets reencrypt`, `vps add` and `vps edit` when they write a secret, and `vps list`, `vps show`, `vps export`, `vps edit` and `exec` once the registry holds a stored secret
- Commands that never touch secrets, such as `vps path`, `locale show`, `schema`, `commands` and `tls provider`, exit 0 with the variable set, and the other `SSH_CLI_*` variables are ignored
- The tests-only plaintext opt-out is `--allow-plaintext-secrets`
- `vps doctor --json` reports paths, schema, host count, `secrets_at_rest`, `secrets_key_source`, `secrets_key_file` and `secrets_plaintext_opt_out`
- It also reports `active_vps`, `config_dir_exposed`, `invalid_host_names` and `config_dir_permissions` under `local`
- `config_dir_permissions` is a four-digit octal string such as `0700` and is absent off Unix
- `permissions` still describes `config.toml` only
- There is no product `.env` runtime store


## Common Errors
- A clap usage error (exit 2) and a malformed `--filter` (exit 64) print plain text on stderr even with `--json`, only execution errors carry the JSON envelope
- Execution errors print one JSON envelope on stderr and leave stdout empty, except for the result of a remote command that ran and for a batch, `doctor --probe-ssh` and an open tunnel, which print their own document
- Log lines at error level can come before the envelope on stderr, so read as the envelope the last line that parses as a JSON object
- The envelope always carries `exit_code`, `error_code`, `message`, `error_class` and `retryable`, and may add `suggestion`, `remote_exit_code`, `remote_process_may_be_running`, `target_resolved`, `target_source` and `active_fallback`
- Decide a retry by `retryable` and never by `error_class`, because a timeout after the command started is `transient` and not retryable
- Never decide it by exit 74 either, because a full disk, a denied permission and a refusal by the server use the same code and are not retryable
- A finished `--step`, or a command that had already ended by itself, also makes `retryable` false, because a repetition would run it twice
- In text mode such an error on one host comes with the warning `part of the work may have taken effect; check it before repeating the command` on stderr
- Read `retryable` before any retry, the example below is a permanent error that stderr printed on one line

```bash
ssh-cli vps rename ghost new --json
```

```json
{"exit_code":66,"error_code":"vps_not_found","message":"vps 'ghost' not found in registry","error_class":"permanent","retryable":false,"suggestion":"the host is not in the registry; if an earlier `vps rename` or `vps remove` may have succeeded, run `vps list` before repeating"}
```

- Read the exit codes and copyable examples offline with `ssh-cli --help`, they sit under `Examples:` and `Exit status:` and cost no network
- `--help` of every one of the 48 leaves adds an `Examples:` block, and `-h` stays short
- A failure before dispatch, such as an invalid `--filter`, exits 64 in prose without an envelope, and the prose follows the system language, so pass `--lang en` when a script matches the text
- A `--filter` without an operator and one with an empty key such as `=prod` exit 64, while `name~~prod` and an empty value as in `name=` are accepted

| Symptom | Exit | Fix |
| --- | --- | --- |
| `exec demo --step "cmd"` with no command | 64 | A lone positional is a usage error, pass `exec demo "cmd"` or `exec --use-active "cmd"` |
| `vps edit --key K --password-stdin` | 2 | Pick one auth flag, clap refuses two primary methods |
| `vps edit --key K` with a missing file | 66 | The key path must exist, check it with `ls` |
| `vps edit --no-key` on a key-only host | 64 | Add another method first, the host would authenticate nowhere |
| `vps edit demo` with no field | 64 | Pass at least one field, `--name`, `--tag` or a clear flag |
| `vps add --name 'bad name'` | 64 | Use ASCII letters, digits, dot, hyphen and underscore |
| `exec` with a command longer than the limit of the host | 64 | Raise it with `vps edit NAME --max-command-chars N`, the error code is `command_too_long` and the limit starts at 1000 |
| `--tls-ca`, `--tls-sni` or a client certificate on a host with TLS off | 64 | Pass `--tls` in the same call |
| `vps import` lists invalid names | 64 | Fix the names in the file, nothing was imported |
| `vps rename ghost new` | 66 | The source does not exist, run `vps list` |
| `tls acme issue example.com` | 2 | Use `--domain example.com` |
| `health-check --all` with a dead host | 1 | Read `results[].status` and `error`, siblings are not aborted |
| `tls acme issue --domain example.com` without `--print-challenge` | 64 | Add `--print-challenge`, the flow has two steps and never waits |
| `tls acme complete --domain example.com` with no pending order | 66 | Run `tls acme issue --domain example.com --print-challenge` first |
| `vps import` of a redacted export | 64 | Export again with `--include-secrets`, or pass `--allow-incomplete` for hosts that do not exist yet and complete them with `vps edit` |
| `vps import` over an existing host | 64 | It would lose a stored credential or the TLS settings of that host, so export with `--include-secrets` or remove the host first, but a file with another login method is accepted and replaces the old password or key |
| `vps import` over a host with `disable_sudo` | 64 | The file allows sudo again and nothing was imported, so run `vps edit NAME --enable-sudo` first if that is what you want |
| Two `--*-stdin` flags, or an empty secret | 64 | Pass one secret by stdin per call and store the other with `vps edit` |
| `sftp upload a/x b/x` to one folder | 64 | Rename one source or send each one to its own folder |
| `scp download` or `sftp download` of one file to a folder | 64 | Write the full local file name, as in `./app.log` |
| `scp upload` of a file from `/proc` | 64 | Use `sftp upload`, the file on the server was left as it was |
| A download or `vps export -o` over a file of the profile, such as `config.toml` | 64 | Choose another local path |
| `tls acme issue --staging` with a production account | 64 | Run `tls acme account create --staging --force` first |
| `tls mtls import` with a key of another certificate | 64 | Pass the key that belongs to the certificate |
| `--no-input` with `--password-stdin` | 64 | Drop `--no-input` when a secret arrives on stdin on purpose |
| `tunnel` without `--timeout-ms` | 2 | Pass `--timeout-ms`, a tunnel without a deadline does not exist |
| `--max-concurrency 0` or above 64 | 2 | Pick 1 to 64 or omit the flag for the automatic value |
| `--dry-run` on a command without a preview | 64 | Remove `--dry-run`, only the eight previews listed above exist |
| `sudo-exec` on a host with sudo disabled | 77 | Run `vps edit NAME --enable-sudo` when the block is persistent |
| `su-exec` without a stored su password | 64 | Run `vps edit NAME --su-password-stdin`, the error code is `su_password_missing` |
| `--filter nameprod` or `--filter =prod` | 64 | Write `key=value`, `key!=value` or `key~substring` with a non-empty key, the answer is prose and not an envelope |
| `exec --use-active demo "cmd"` with a host name | 64 | Pass only the command, `--use-active` already names the host |
| `exec --use-active --all "cmd"` | 2 | Pick one route, the active marker and a selector exclude each other |
| `exec --use-active` with no active marker | 66 | Run `ssh-cli connect NAME` first, the error code is `no_active_vps` |
| `SSH_CLI_SECRETS_KEY` or `SSH_CLI_SECRETS_KEY_FILE` set in the environment, on a command that loads the primary key without `--secrets-key-file` | 64 | Unset it, the key comes from `secrets.key`, `--secrets-key-file` or `--use-keyring` |
| `secrets init` on a profile that already has a key | 64 | Keep the key, or pass `--force` to rotate it |
| `secrets init --force` when `secrets.key` is a link | 64 | Put the key file itself in the place of the link and rotate again |
| `config.toml` is a link to a file that you cannot write or that belongs to another user | 74 | Fix the owner or the permission of that file, nothing was changed |
| Config lock held by another process | 69 | Retry, the error is retryable, tune `--lock-wait-ms` |
| Encrypted secrets and no key in the profile | 65, or 69 on a machine without a keyring | Restore `secrets.key` or pass `--secrets-key-file`, a new key cannot open them |
| OS keyring that does not answer, on a call that needs its key | 69 | Unlock or start it and repeat, or use `secrets.key` without `--use-keyring` |
| Server certificate signed by a private CA | 74 | Run `vps edit NAME --tls-ca PATH` with the CA certificate its owner gave you, `retryable` is false |
| TLS turned on for a server that does not speak TLS | 74 | Check the address and the port, and run `vps edit NAME --no-tls` only when that server really does not use TLS |
| `ssh_timeout` in an `sftp` command | 74 | The server may have stopped answering when the SFTP session opened, so check it and raise `--timeout` |
| `channel_failed` with several SCP files at the same time | 74 | The server limits the channels with `MaxSessions`, so lower `--scp-file-concurrency` |
| Connection refused or timeout | 74 | Check host, port and network, retry at most twice and only when `retryable` is true |
| Timeout after the command started | 74 | Check its effect on the server first, `retryable` is false |
| `remote_refused` | 74 | Check the remote path, the permission, the free space and the server configuration, `retryable` is false |
| `remote_refused` in `sudo-exec` or `su-exec` with a password | 74 | The server did not confirm the start and did not get the password, so look for a `ForceCommand` there and check the effect, because the command may have run |
| `exit_status_missing` | 74 | The command may have run, check its effect on the server, `retryable` is false |
| Full disk or denied permission on this machine | 74 | Fix it first, `retryable` is false |
| Timeout or dropped session with `remote_process_may_be_running` true | 74 | Look for the process on the server first, `retryable` is false because it may still run |
| `cancelled` after SIGINT, SIGTERM or a closed terminal | 130, 143 or 129 | Check the server first, because the remote command may still run or the upload may have changed the file |
| `command_failed` with `remote_exit_code` 127 | 1 | The program does not exist on the server, and when it is the first command that gives 127 the `--step` ones do not run |
| `sudo-exec` or `su-exec` on an OpenSSH for Windows server | 64 | Use `exec` with a login that already has the needed rights |
| SSH agent login with no socket, on Linux or macOS | 64 | Run `vps edit NAME --agent-socket "$SSH_AUTH_SOCK"` |
| Authentication failed or host key mismatch | 77 | Change credentials, never blind-retry, confirm key changes with a human |
| `known_hosts` line with no fingerprint | 77 | Confirm the key with a human and repair the line with `--replace-host-key`, the other hosts keep working |


## Exit codes (sysexits)
- This table matches the `Exit status:` section printed by `ssh-cli --help`, both list the same 15 codes

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | General runtime failure, for example a remote non-zero exit (stdout keeps the `exec` object and stderr gets `command_failed` with `remote_exit_code`) or a partial multi-host failure |
| 2 | Clap usage error (invalid flags), stderr holds prose with `error:`, `tip:` and `Usage:` lines and no JSON envelope |
| 64 (`EX_USAGE`) | Invalid argument or domain usage, including an empty command, a refused `--include-secrets` without `-o` or ack, a refused `--dry-run` and ACME permanent validation |
| 65 (`EX_DATAERR`) | Invalid TOML or JSON input data, schema incompatibility, two hosts with the same normalized name, a stored secret that fails to decrypt, or encrypted secrets with no key anywhere |
| 66 (`EX_NOINPUT`) | VPS not found, no active VPS or missing file such as a key, a local transfer source or a `vps import --file` (`file not found: <path>`), permanent and never retried |
| 69 (`EX_UNAVAILABLE`) | A host service is not answering (OS keyring or config lock), transient and retryable |
| 70 (`EX_SOFTWARE`) | Internal failure with no user-fixable input, permanent |
| 73 (`EX_CANTCREAT`) | No home folder was found for the configuration, while a failed write of the configuration exits 74 |
| 74 (`EX_IOERR`) | Connection, IO or timeout failure, or a refusal by the server, and only `retryable` says whether to repeat |
| 77 (`EX_NOPERM`) | Authentication failed, host-key policy, permission or sudo disabled |
| 129 | SIGHUP, the terminal closed, and `nohup` protects the process from it |
| 130 | SIGINT |
| 141 | Broken pipe on stdout, the reader closed the pipe and the output is incomplete, never retry it blindly |
| 143 | SIGTERM |

- Product line: 0.5.7


## Next Steps
- Copy ready recipes from [COOKBOOK.md](COOKBOOK.md)
- Follow the agent contract in [AGENTS.md](AGENTS.md)
- Check platform notes in [CROSS_PLATFORM.md](CROSS_PLATFORM.md)
- Upgrade with [MIGRATION.md](MIGRATION.md)


## Integration With AI Agents
- Load the skill package under `skills/ssh-cli-en/`
- Prefer JSON output for tool parsing
- Follow exit-code routing before retries, see [AGENTS.md](AGENTS.md)
- Read [AGENTS.md](AGENTS.md) and [../INTEGRATIONS.md](../INTEGRATIONS.md)
- Event and payload shapes live in [docs/schemas/README.md](schemas/README.md)
- The binary embeds the same 25 schemas, list them with `ssh-cli schema` and print one with `ssh-cli schema <NAME>`
- Never log the primary-key, host passwords or decrypted secrets
