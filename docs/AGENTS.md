# Agents Guide for ssh-cli


> Cut RAM waste from resident processes and keep multi-host SSH under agent control.

- Read this document in [Portuguese (pt-BR)](AGENTS.pt-BR.md)
- Pair with [../INTEGRATIONS.md](../INTEGRATIONS.md) and [../skills/ssh-cli-en/SKILL.md](../skills/ssh-cli-en/SKILL.md)
- Product line: 0.5.7
- This guide is a hybrid: a persuasive opening that sells the model, then an imperative contract from the section Agent Contract onward
- Discover the live surface with `ssh-cli commands`, `ssh-cli schema` and `ssh-cli doctor` (root alias of `vps doctor`)
- `ssh-cli --help` prints the exit codes under `Exit status:` and copyable `Examples:` at no network cost, and `--help` of all 48 leaves adds at least one example while `-h` stays short


## Why

### Replace long-lived Node SSH processes with a die-after-run binary
- Persistent long-lived SSH processes burn RAM while holding sockets idle
- One host per daemon process multiplies process count for N servers
- A single Rust command-line interface (CLI) binary with XDG Base Directory (XDG) multi-host storage collapses that sprawl
- Agents gain deterministic JSON and sysexits without extra protocol overhead


## Economy

### Measure the operational win
- Every call starts, answers and exits, so no process stays resident between calls, and `ssh-cli --version` checks the install without any network call
- Process memory returns to the OS after every command
- There is no Node runtime tax and no permanent SSH manager process
- One install serves Claude Code, Cursor, Windsurf, Codex and shell agents


## Sovereignty

### Keep credentials and host trust local
- Hosts live under XDG without `.env` sprawl
- Prefer private keys and stdin secrets over chat-pasted passwords
- Secrets are encrypted at rest with ChaCha20-Poly1305, and the first stored secret creates the primary key by itself unless you pass `--allow-plaintext-secrets`, so manage that key with `secrets status`, `secrets init` and `secrets reencrypt`
- Trust on first use (TOFU) `known_hosts` makes a silent man-in-the-middle harder
- Elevation can be switched off whenever a workflow must stay unprivileged
- The config directory is born 0700 and the host-name charset blocks terminal tricks and shell metacharacters
- FORBIDDEN: log the primary-key, host passwords or decrypted secrets


## Superpowers for AI Agents
- One call, one JSON object, one exit code: no screen scraping, no prose to guess
- Proof of where it ran: `target_resolved` and `target_source` come back on every single-host call
- Fleet in one process: `--all`, `--hosts` and `--tags` run bounded concurrent sessions
- Rehearsal before risk: `--dry-run` previews eight operations and echoes the target
- Token thrift: eight shaping flags cut the payload before it is serialized, which also cuts cost and latency
- Fewer errors and hallucinations: typed exit codes, `error_code`, `retryable`, `commands` and `schema` replace memory and guessing
- Shorter lead time: `--step` reuses one session and fleets run in parallel, so the agent goes from request to proof faster
- Safe change: switch authentication, rename and clear fields in one call, with `updated` as the receipt
- Self-describing: `commands --json` publishes every argument and `schema` publishes every output shape


## Compatible Agents and Orchestrators
- Claude Code with the shipped skill package
- Cursor with shell or agent tools
- Windsurf shell tool
- Codex CLI shell tool
- OpenCode shell tool
- Aider, Continue, Gemini CLI, OpenHands and generic bash or zsh


## Command inventory (full tree)
- All 48 leaves are written out in full, not in brace notation
- An agent that greps for `tls acme account create` must find that exact string
- Discover the same tree at runtime with `ssh-cli commands` (`event: "commands"`)

| Surface | Commands |
| --- | --- |
| `vps` | `ssh-cli vps add` `ssh-cli vps list` `ssh-cli vps remove` `ssh-cli vps rename` `ssh-cli vps edit` `ssh-cli vps show` `ssh-cli vps path` `ssh-cli vps doctor` `ssh-cli vps export` `ssh-cli vps import` |
| Session | `ssh-cli connect` |
| Exec | `ssh-cli exec` `ssh-cli sudo-exec` `ssh-cli su-exec` |
| `scp` | `ssh-cli scp upload` `ssh-cli scp download` (regular files only) |
| `sftp` | `ssh-cli sftp upload` `ssh-cli sftp download` `ssh-cli sftp ls` `ssh-cli sftp mkdir` `ssh-cli sftp rmdir` `ssh-cli sftp rm` `ssh-cli sftp stat` `ssh-cli sftp rename` |
| Network | `ssh-cli tunnel` (four modes: local, `--reverse`, `--socks5`, `--remote-socket`) `ssh-cli health-check` |
| `secrets` | `ssh-cli secrets status` `ssh-cli secrets init` `ssh-cli secrets reencrypt` |
| Discovery | `ssh-cli completions` `ssh-cli commands` `ssh-cli schema` `ssh-cli doctor` (root alias of `ssh-cli vps doctor`) |
| `locale` | `ssh-cli locale show` `ssh-cli locale set` `ssh-cli locale clear` |
| `tls` | `ssh-cli tls provider` `ssh-cli tls paths` |
| `tls mtls` | `ssh-cli tls mtls list` `ssh-cli tls mtls import` `ssh-cli tls mtls show` `ssh-cli tls mtls remove` |
| `tls acme` | `ssh-cli tls acme account create` `ssh-cli tls acme account show` `ssh-cli tls acme issue` `ssh-cli tls acme complete` `ssh-cli tls acme status` `ssh-cli tls acme list` |

### Arguments and options of each command
- `<X>` is a required argument, `[X]` is an optional one, `...` accepts several, and leaving out an option marked as required exits 2
- The authentication set is `--password`, `--password-stdin`, `--key`, `--key-passphrase`, `--key-passphrase-stdin`, `--use-agent` and `--agent-socket`, and a line that says "authentication set" accepts all seven
- Every command also accepts the 27 global flags, listed below in the sections on global flags, payload shaping and refusal and rehearsal
- The type and the meaning of each option are in [HOW_TO_USE.md](HOW_TO_USE.md)
- No argument and no option of their own: `ssh-cli vps path`, `ssh-cli secrets status`, `ssh-cli secrets reencrypt`, `ssh-cli commands`, `ssh-cli locale show`, `ssh-cli locale clear`, `ssh-cli tls provider`, `ssh-cli tls paths`, `ssh-cli tls mtls list`, `ssh-cli tls acme account show` and `ssh-cli tls acme list`
- `ssh-cli vps add`: `--name`, `--host` and `--user` required, `--port`, `--timeout`, `--max-command-chars`, `--max-output-chars`, `--max-chars`, `--sudo-password`, `--sudo-password-stdin`, `--su-password`, `--su-password-stdin`, `--disable-sudo`, `--tag`, `--tls`, `--tls-sni`, `--tls-client-cert`, `--tls-client-key`, `--tls-ca`, `--check` and the authentication set
- `ssh-cli vps list`: `--tag`
- `ssh-cli vps remove <NAME>`: no option of its own
- `ssh-cli vps rename <NAME> <NEW_NAME>`: no option of its own
- `ssh-cli vps edit <NAME>`: `--name`, `--host`, `--port`, `--user`, `--timeout`, `--max-command-chars`, `--max-output-chars`, `--max-chars`, `--sudo-password`, `--sudo-password-stdin`, `--su-password`, `--su-password-stdin`, `--disable-sudo`, `--enable-sudo`, `--tls`, `--no-tls`, `--tls-sni`, `--tls-client-cert`, `--tls-client-key`, `--tls-ca`, `--tag`, `--clear-tags`, `--no-key`, `--no-agent-socket`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-tls-ca` and the authentication set
- `ssh-cli vps show <NAME>`: no option of its own
- `ssh-cli vps doctor` and its alias `ssh-cli doctor`: `--probe-ssh` and `--hosts`
- `ssh-cli vps export`: `--include-secrets`, `--output` (short `-o`) and `--i-understand-secrets-on-stdout`
- `ssh-cli vps import`: `--file` required and `--allow-incomplete`
- `ssh-cli connect <NAME>`: no option of its own
- `ssh-cli exec <VPS> <COMMAND>`, or only `<COMMAND>` with `--all`, `--hosts`, `--tags` or `--use-active`: also `--step`, `--timeout`, `--description` and the authentication set
- `ssh-cli sudo-exec`: the same as `ssh-cli exec`, plus `--sudo-password` and `--sudo-password-stdin`
- `ssh-cli su-exec`: the same as `ssh-cli exec`, plus `--su-password` and `--su-password-stdin`
- `ssh-cli scp upload <VPS> <LOCAL>... <REMOTE>`, or `<LOCAL> <REMOTE>` with `--all` or `--hosts`: also `--src` and `--dest` in place of the paths, `--timeout` and the authentication set
- `ssh-cli scp download <VPS> <REMOTE>... <LOCAL>`, or `<REMOTE> <LOCAL>` with `--all` or `--hosts`: also `--src` and `--dest` in place of the paths, `--timeout` and the authentication set
- `ssh-cli sftp upload <VPS> <LOCAL>... <REMOTE>`: the same as `ssh-cli scp upload`, plus `--recursive`
- `ssh-cli sftp download <VPS> <REMOTE>... <LOCAL>`: the same as `ssh-cli scp download`, plus `--recursive`
- `ssh-cli sftp ls <VPS_NAME> <REMOTE>`: `--timeout` and the authentication set
- `ssh-cli sftp mkdir <VPS_NAME> <REMOTE>`: `--timeout` and the authentication set
- `ssh-cli sftp rmdir <VPS_NAME> <REMOTE>`: `--timeout` and the authentication set
- `ssh-cli sftp rm <VPS_NAME> <REMOTE>`: `--timeout` and the authentication set
- `ssh-cli sftp stat <VPS_NAME> <REMOTE>`: `--timeout` and the authentication set
- `ssh-cli sftp rename <VPS_NAME> <FROM> <TO>`: `--timeout` and the authentication set
- `ssh-cli tunnel <VPS_NAME> <LOCAL_PORT> [REMOTE_HOST] [REMOTE_PORT]`: `--timeout-ms` required, `--socks5`, `--remote-socket`, `--reverse`, `--bind`, `--i-accept-network-exposure` and the authentication set
- `ssh-cli health-check [VPS_NAME]`: `--all`, `--hosts`, `--use-active`, `--timeout` and the authentication set
- `ssh-cli secrets init`: `--keyring` and `--force`
- `ssh-cli completions <SHELL>`: no option of its own
- `ssh-cli schema [NAME]`: no option of its own
- `ssh-cli locale set <LOCALE>`: no option of its own
- `ssh-cli tls mtls import`: `--name`, `--cert` and `--key`, all required
- `ssh-cli tls mtls show <NAME>`: no option of its own
- `ssh-cli tls mtls remove <NAME>`: no option of its own
- `ssh-cli tls acme account create`: `--contact` required, `--staging` and `--force`
- `ssh-cli tls acme issue`: `--domain` required, `--print-challenge`, without which it exits 64, and `--staging`
- `ssh-cli tls acme complete`: `--domain` required
- `ssh-cli tls acme status`: `--domain`, optional

### Behavior of the options by task
- `--max-command-chars` and `--max-output-chars` accept `0` or `none` for no limit, and `--max-chars` is the old name of `--max-command-chars`
- Transport Layer Security (TLS) on a host record is set with `--tls`, `--tls-sni`, `--tls-client-cert`, `--tls-client-key` and `--tls-ca`, and `vps edit --no-tls` turns it back off and removes the SNI, the mTLS paths and the CA
- Those last four exit 64 on a host with TLS off, and a host stored that way by an older version keeps connecting without TLS
- SSH-over-TLS trusts the built-in list of public CAs, and `--tls-ca <PATH>` replaces that list, for that host, with the CAs of a PEM file, while `--no-tls-ca` goes back to the public ones
- That file is checked when you register it and read again at each connection, so a missing one exits 66 and one with no valid certificate exits 64
- With `--allow-plaintext-secrets` in a profile without a key, a secret that starts with `sshcli-enc:` exits 64
- An agent endpoint is set with `--use-agent` and `--agent-socket`, and cleared with `--no-agent-socket`
- `vps add --check` runs one `health-check` right after registering, so a broken record is caught at write time
- When that check fails the host is already saved, `vps-added` is not printed and `retryable` is `false`, so fix the record with `vps edit` and run `health-check`, because repeating `vps add` exits 64 with `vps_duplicate`
- The clear flags on `vps edit` are `--clear-tags`, `--clear-sudo-password`, `--clear-su-password`, `--no-key`, `--no-agent-socket`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key` and `--no-tls-ca`
- `vps import --file <PATH>` reads a TOML file or a `vps-export` envelope, and `--allow-incomplete` accepts records missing optional fields
- A mutual TLS (mTLS) identity is imported with `tls mtls import --cert CERT --key KEY --name NAME`
- An Automatic Certificate Management Environment (ACME) account is created with `tls acme account create --contact mailto:ops@example.com`, and `--staging` points it at the staging directory
- `tls acme issue --domain NAME --print-challenge` starts DNS-01 and prints the challenge, and `--staging` keeps the order off production
- `tls acme issue` exits 64 when the account belongs to another server or does not record one, with `--staging` over a production account and without it over a staging one, so first replace the account with `tls acme account create --force`, adding `--staging` when you want that server
- Run the `next_command` of its JSON after the DNS record is published, or at once when `dns_name` and `dns_value` come empty
- `tls acme complete` saves the private key before it sends the request, so repeat it after a lost answer
- `tls acme account create`, `tls acme issue` and `tls acme complete` obey `--timeout`, stop after 120 seconds without it and end at the first signal, and `--timeout 0` exits 64
- When the CA refuses the order, `tls acme complete` exits 64 and `message` brings the reason of the CA and the DNS TXT record it expected
- A `tls acme account create` that was cut can leave an orphan account at the CA, and each repetition creates another one
- `tls mtls import` exits 64 when the key does not belong to the certificate
- The OS store is selected by `--use-keyring` or by `secrets init --keyring`, and both resolve the same profile-scoped entry
- That store is Keychain on macOS, Credential Manager on Windows and Secret Service over zbus on Linux, and a store that does not answer a write exits 69 instead of a false success
- The primary key resolves in this order: `--secrets-key-file`, the OS store when `--use-keyring` is set, `secrets.key` in the config directory, then an entry left by an earlier `secrets init --keyring`
- With `--use-keyring`, a store that does not answer exits 69 on a write and never creates `secrets.key`, while a read opens the stored secrets with `secrets.key` and exits 69 when it cannot
- When the stored secrets are encrypted and no place has a key, exit 65 means that the store answered without it and exit 69 means that the store did not answer, and no second key is created in either case
- `secrets status` and `doctor` say `plaintext` while any stored secret is in clear text, even when a key exists, and `secrets reencrypt` fixes it, and with no stored secret they say how the next one would be stored
- When the OS keyring hangs with no answer, a SIGINT, SIGTERM or SIGHUP makes the CLI wait up to 4 seconds for it and leave with the code of the signal and no JSON envelope, and the stored passwords still open
- A profile owns one primary key, so `secrets init` exits 64 when a key already exists in either store or the registry already has encrypted secrets, and `--force` rotates it and retires the other source
- The rotation keeps the new key in `secrets.key.next` until the registry is saved, so an interruption never loses the secrets. Never delete that file, because it can be the only key that opens the registry, and run `secrets init --force` again to finish the rotation
- On Linux and macOS, when `config.toml` is a link of your own, a save writes to the file it points to and keeps the link, and it exits 74 and changes nothing when that file cannot be written or belongs to another user
- That save rewrites the whole file, so its comments are lost and only its owner can read it, as with any registry
- A save through a link also locks the folder of the real file, so a `config.toml.lock` appears there too, and calls by either folder wait for each other
- `secrets init --force` exits 64 when `secrets.key` is a link, or when `config.toml` is a link and the folder of the real file has another `secrets.key`, so put the key file itself in the place of its link, or remove that other key, and then rotate
- Storing the first password through a link of `config.toml` also exits 64 when the folder of the real file has another `secrets.key`, because the registry would no longer open from there
- `kill -9` during a save of the registry can leave `config.toml.tmp` in the config folder, and the next save replaces it by itself
- `kill -9` during a write of the key, of an export, of a TLS file or of a registry saved through a link can leave a `.tmpXXXXXX` file beside the file being written, with access only for the owner, and nothing removes it, so remove it by hand when no `ssh-cli` is running
- Such a file can hold a key, or the hosts and users readable with the passwords encrypted, and the passwords are in clear text when they were so in the registry or in a JSON export with `--include-secrets`
- A `--secrets-key-file` that does not exist exits 64 and one without read permission exits 74 with `retryable` `false`, and a `secrets.key` that is a folder, is too big or is not text exits 64
- With `--secrets-key-file` and `--force` the file is only read as the old key, the new key goes to the profile, and the call exits 64 when another `.toml` of the same folder uses that key
- `doctor --probe-ssh` proves the SSH dial, and `--hosts <LIST>` limits either `doctor` or `health-check` to that subset, and on `doctor` it exits 64 without `--probe-ssh`
- `--description` sends a shell comment on a line of its own before the remote command, so it never changes the command, and the line numbers in shell errors go up by 1
- That comment is not sent to a server that identifies itself as OpenSSH for Windows, because `#` is not a comment in `cmd`
- With a csh or tcsh login, `--description` in `sudo-exec` and `su-exec` can fail, because that shell does not accept a line break between quotes
- `--verbose` is the long spelling of `-v`, and the level is repeatable up to `-vvv`

### Global flags of note
- `--lang`, `-v`, `-vv`, `-vvv` (G14 graduated, G2 crate-scoped `warn,ssh_cli=*`), `-q`, `--config-dir`, `--no-color`, `--output-format`, `--json`
- `--disable-sudo`, `--replace-host-key`
- `--disable-sudo` has two meanings: on `sudo-exec` and `su-exec` it blocks elevation for that one call, and on `vps add` and `vps edit` it persists `disable_sudo: true` in the record, `vps edit --enable-sudo` undoes it
- The persisting meaning follows the subcommand and not the position of the flag, so `ssh-cli --disable-sudo vps edit <NAME> --port 22` also saves `disable_sudo` and lists it in `updated`
- The alias `--disableSudo` is accepted before the subcommand and after every subcommand except `vps add` and `vps edit`, which have their own `--disable-sudo` and refuse the alias with exit 2 (checked with `--help` on all 48 leaves)
- `--allow-plaintext-secrets`, `--secrets-key-file`, `--use-keyring`
- `--timeout`, `--max-concurrency`, `--fail-fast`, `--scp-file-concurrency`, `--lock-wait-ms`
- Write global flags before the subcommand, the binary also accepts them after it

### Payload shaping (0.5.4): spend no tokens on data you will discard
- Eight global flags shape the response before serialization, so the oversized envelope is never built
- `--select <PATHS>` (alias `--fields`) keeps only these dotted paths in each record, or in the single object
- `--filter key=value`, `key!=value` or `key~substring` keeps matching records, repeatable and combined with AND
- A malformed predicate is rejected at parse time with exit 64, so a typo is never mistaken for an empty result
- `--limit N` emits at most N records and is distinct from per-command query limits
- `--sort <PATH>` sorts ascending by dotted path, comparing numbers numerically
- `--dedupe-by <PATH>` drops later records that repeat the path value
- `--count-only` replaces the record collection with `{"count": N}`, counted after all filtering
- `--truncate-content <CHARS>` shortens long strings by characters, never bytes, so UTF-8 stays valid
- `--max-output-bytes <BYTES>` caps the envelope by dropping trailing records, never by slicing the JSON text
- Prefer these flags over piping stdout through an external JSON tool, because piping pays the full token cost first
- The bare array of `vps list` has no room for `agent_shape`, so its reduction report goes to stderr as one JSON line with `"event":"agent-shape"` whenever something was dropped or truncated, and `--quiet` suppresses it
- On a collection the shape reports itself in `agent_shape` with `input_count`, `output_count` and `dropped`
- Every flag reaches record collections: the array of `vps list`, `results` of the batch envelopes and `entries` of `sftp ls`
- Only `--select` and `--truncate-content` reduce a single object such as `vps show`, `doctor`, `commands` or `exec` on one host
- On a single object `agent_shape` carries `selected`, `content_truncated` and `ignored`, and `ignored` names each collection flag that had nothing to reduce
- A `vps list --select` item is the reduced shape that `ssh-cli schema vps-list` publishes beside the full record, so it validates against the published schema
- `--select` names fields inside each record, so `--select results` returns empty objects and the right call is `--select name,stdout`
- The health-check batch records carry `name`, `status` (`ok` or `error`), `latency_ms` and `error`, so filter with `--filter status!=ok`

### Editing and renaming a host (0.5.6)
- `vps rename <NAME> <NEW_NAME>` is the native rename and `vps edit <NAME> --name <NEW>` reaches the same path
- Both verbs take the subject from argv, publish `target_resolved` and `target_source: argv`, and never read the `active` marker as the subject
- Stored secrets stay readable because the record seals them without associated data, so the new name changes nothing about them
- Every save re-seals with a fresh nonce, which is normal and never touches the plaintext
- The export, edit, import round trip is no longer needed for a rename, and it silently dropped agent auth because the export carried no `use_agent` or `agent_socket`
- The `vps-renamed` envelope carries `name`, `previous_name`, `active_rewritten` (true only when the marker pointed at the old name), `updated`, `target_resolved` and `target_source`
- `vps edit --name` emits `vps-renamed` too, `vps-edited` is emitted only when nothing is renamed and never carries `previous_name`
- `updated` lists the fields whose stored value changed, in application order, each at most once, and it is always present
- It is empty when every requested value already matched or when the call only renamed the host
- An edit that changes nothing is a no-op: exit 0, `vps-edited`, `updated: []` and `config.toml` is not rewritten
- Exit 64 is reserved for a call with no field, rename or clear flag at all
- `vps rename` is NOT idempotent: repeating it after a success exits 66 because the old name no longer exists, and `vps rename ghost ghost` exits 66 too
- A taken destination exits 64 with `vps_duplicate`, an identical name exits 64 with `new name ... is identical to the current name` and an invalid one exits 64 too
- Confirm the result with `vps show <NEW_NAME>` or `vps list` instead of repeating the call
- Clear flags remove a field: `--clear-tags`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-tls-ca`, `--no-key` and `--no-agent-socket`
- `--no-key` also clears the passphrase, so a secret nothing reads never stays behind
- `--no-key` on a host whose only authentication is that key exits 64 with `error_code` `domain_validation` and a message prefixed `vps_auth:`
- `--no-agent-socket` exits 64 when the host would be left without an agent endpoint on a platform that has no default one
- The config lock waits a bounded time (`--lock-wait-ms`, default 5000, ceiling 300000) and then exits 69 with `unavailable`, which is retryable
- `vps import` validates TLS like `vps edit` (a client certificate without its key exits 64) and its `vps-import` envelope carries `replaced`, the sorted names of hosts it overwrote, always present
- Every flag is discoverable: `ssh-cli commands --json` publishes each argument with `id`, `long`, `short`, `value_name`, `required`, `repeatable`, `takes_value` and `hidden`

### Refusal and rehearsal flags
- `--no-input` refuses to read stdin and fails fast instead of blocking on an absent human
- `--no-input` also forbids secrets on stdin (`--password-stdin` and the other `--*-stdin` flags exit 64), so use it on runs that pass no secret through stdin
- `--dry-run` prints the plan for a destructive operation and exits without executing it
- `--dry-run` is accepted only by `vps remove`, `vps import`, `vps edit`, `vps rename`, `sftp rm`, `sftp rmdir`, `secrets init` and `secrets reencrypt`
- The plan is always one JSON object on stdout, also in text mode, with `event` `dry-run`, `operation`, `dry_run` `true` and `executed` `false`
- The two `sftp` rehearsals never open a connection nor look the host up, so exit 0 there does not prove that the host or the path exists
- `vps import --dry-run` lists `hosts` with `name`, `incomplete` and `replaces_existing` plus `imported`, a prediction, while the real run reports `replaced`
- `secrets init --dry-run` reports `hosts_to_reencrypt`, so read it before `--force`, and `secrets reencrypt --dry-run` reports `hosts`
- For `vps remove`, `vps edit` and `vps rename` the plan also carries `target_resolved`, `target_source` (`argv`), `host_resolved` and `host_source` once the lookup succeeded
- In those three a missing host exits 66 in the real run and in the rehearsal, and creates no directory and no lock file
- Anywhere else `--dry-run` is rejected with exit 64 instead of accepted and ignored, so a rehearsal is never mistaken for a no-op that already ran


## Agent Contract

### Required: process and streams
- Invoke `ssh-cli` as a subprocess and wait for the exit (one-shot)
- Read success from stdout and failure from the error envelope on stderr
- Exception: when the remote command itself fails, stdout keeps the `exec` object with the remote `exit_code`, stderr gets a `command_failed` envelope with `remote_exit_code`, and the CLI exits 1

### Required: output and secrets input
- Parse stdout JSON when `--json` or `--output-format json` is set, JSON is automatic when stdout is not a TTY
- Parse exactly one JSON object on a success path (G8), the exceptions are `vps add --check`, which prints the `health-check` object and then `vps-added`, `exec --step`, which prints one object per step with `step` and `command`, and `tunnel --json`, which prints `tunnel_listening` then `tunnel_closed`
- `completions` prints a shell script and `vps export` in text mode prints a TOML body, every other success is JSON
- Treat stderr tracing as logs, never as the contract
- Feed secrets through `--password-stdin`, `--sudo-password-stdin`, `--su-password-stdin` and `--key-passphrase-stdin`

### Forbidden: secrets on argv and with no-input
- Pass a secret on argv, the CLI warns on stderr when a password-like value appears there
- Combine `--no-input` with a `--*-stdin` secret, that call exits 64

### JSON, errors and exit codes
- REQUIRED: when JSON errors mode is active, parse the failure envelope on stderr, it has eight fields: `exit_code`, `error_code`, `message`, `remote_exit_code`, `error_class`, `retryable`, `suggestion` and `remote_process_may_be_running`
- Log lines at error level can come before the envelope on stderr, so read as the envelope the last line that parses as a JSON object
- Five are always present, `remote_exit_code`, `suggestion` and `remote_process_may_be_running` are optional, and the target echo comes beside them, see `docs/schemas/error-envelope.schema.json`
- REQUIRED: when `remote_process_may_be_running` is `true`, check the server before repeating the command, because the end of the remote process was not confirmed and `retryable` is `false`
- `error_class` is `transient`, `permanent`, `cancelled` or `partial`, and `partial` marks a multi-host fan-out where some targets succeeded
- A clap usage error (exit 2) and a malformed `--filter` (exit 64, a failure before dispatch) print plain text on stderr even with `--json`, the clap text is always in English and the `--filter` one follows the host locale, so pass `--lang en` to read it in English, only execution errors carry the envelope, so do not feed every stderr to a JSON parser
- REQUIRED: branch on `error_code`, the only stable discriminator, and never on `message`
- REQUIRED: decide a retry by `retryable`, never by `error_class`, because a timeout after the command started stays `transient` and has `retryable` `false`
- FORBIDDEN: decide a retry by exit 74, because a full disk, a denied permission and a refusal by the server also exit 74 and have `retryable` `false`
- Too many open files on this machine exits 74 with `retryable` `true`, because that shortage passes
- `remote_refused` (exit 74, never repeatable) means that the server refused the path, the permission, the space, the command or the reverse tunnel, or that `sudo-exec` or `su-exec` ended without its marker, and then the command may have run
- `exit_status_missing` (exit 74, never repeatable) means that the command ended with no exit code, so it may have run and its effect must be checked first
- `retryable` is also `false` when part of the remote work already happened, such as a finished `--step`, a command that ended by itself before the first signal or a failure to write the result on the screen
- A command that started and was cut by the deadline, a dropped session or a signal always has `retryable` `false`, even with a confirmed end, because part of its work may be done
- Text mode has no `retryable`, so an error in those cases on one host comes with a warning on stderr that part of the work may have taken effect
- REQUIRED: in a fleet read `error_code` and `retryable` of each failed host and repeat only the hosts with `retryable` `true`
- A partial multi-host failure still prints the batch envelope on stdout, then stderr gets `error_code` `partial_failure` with `error_class` `partial`, and the exit is 1
- REQUIRED: expect the default tracing level error and use `-v`, `-vv` or `-vvv` only to debug
- FORBIDDEN: rely on ambient `RUST_LOG`, it is ignored

### Idempotency

| Call | Repeat behavior |
| --- | --- |
| `vps add` | Exit 64 `vps_duplicate`, the host exists |
| `vps edit` | Idempotent: exit 0 with `updated: []`, no rewrite |
| `vps rename` | Not idempotent: exit 66 because the old name is gone |
| `vps remove` | Not idempotent: exit 66 `vps_not_found` |
| `vps import` | Idempotent: exit 0 and `replaced` lists the overwritten names |
| `vps export -o` | Writes the file again, over the one that exists |
| `connect` | Idempotent: exit 0 |
| `locale set` and `locale clear` | Idempotent: exit 0 |
| `secrets init` | Exit 64 unless `--force`, the key exists |
| `secrets init --force` | Safe to repeat after an interruption, and each success makes a new key |
| `secrets reencrypt` | Safe to repeat, it re-ciphers under the current key |
| `tls mtls import` | Idempotent: writes the identity of the same name again |
| `tls mtls remove` | Not idempotent: exit 66 because the identity is gone |
| `tls acme account create` | Exit 64 unless `--force`, the account exists, and each success makes another account at the CA |
| `tls acme issue` | Starts an order again and replaces the saved one, so read `dns_value` again |
| `tls acme complete` | Safe to repeat after a lost answer, and exit 66 after a success because the saved order is gone |
| `exec`, `sudo-exec`, `su-exec` | Idempotent only as far as the remote command is, the binary never retries by itself |
| `scp` and `sftp` transfers | Overwrite the destination, verify the checksum afterwards |
| `sftp rm`, `sftp rmdir`, `sftp mkdir` and `sftp rename` | Not idempotent: a repetition after a success fails, and after a lost answer `retryable` is `false`, so check with `sftp stat` first |

### Payload and execution limits
- `max_command_chars` (default 1000) rejects an oversized command with exit 64 `command_too_long` before any SSH work
- `max_output_chars` (default 100000) cuts remote output and sets `truncated_stdout` or `truncated_stderr`
- The same two flags are also `true` when a timeout, a dropped session or a signal interrupted the output, so the text is incomplete even below the cap
- In a fleet each host result carries the two flags only when they are `true`
- `--max-output-bytes` caps the envelope and `--truncate-content` caps each string
- `--truncate-content` removes a `stdout_base64` or `stderr_base64` longer than the cap instead of cutting it, because a cut base64 misleads the reader
- `--max-concurrency` accepts 1..=64 and exits 2 outside that range, the automatic value follows CPUs and free RAM
- `--fail-fast` stops admitting new fleet units after the first failure, units already running finish, and each host never started comes back with an `error` that starts with `not attempted`: `not attempted (fail-fast stopped admission)` for `exec` and `not attempted (fan-out admission stopped)` for `scp`, `sftp`, `health-check` and `vps doctor --probe-ssh`
- Such a host has `error_code` `not_attempted` and `retryable` `true`, while a host stopped by a signal has `cancelled` and `retryable` `false`, even with `--fail-fast`
- `--scp-file-concurrency` sets how many Secure Copy Protocol (SCP) channels run in parallel on one session, and the default is 1
- Never open more channels than the `MaxSessions` of the server, because the CLI asks again for a refused channel for about 1.5 seconds and then fails with `channel_failed`
- A server with `MaxSessions 1` works for one file or one step at a time, and `MaxSessions 0` gives `remote_refused`, or `ssh_timeout` when the deadline is shorter than that wait
- `--timeout` is in milliseconds and the default is 60000, or 120000 in the `tls acme` commands that use the network
- Only `vps add --timeout` warns on a value under 1000, while `vps edit`, `exec` and `health-check` accept it silently
- `--lock-wait-ms` bounds the config lock, accepts 1..=300000 (exit 2 outside), default 5000
- A `tunnel` always needs `--timeout-ms`, and omitting it is exit 2

### Language with --lang
- `--lang en` or `--lang pt-BR` sets the human text language for one call, `locale set` persists it
- Branch on `error_code`: B2 made the human error line localizable, so `--lang pt-BR` renders it in Portuguese in text mode
- The JSON envelope `message` stays stable English by contract, so parsing never depends on the host locale
- The seam lives in `emit_resolved_ssh_error`: the `--json` branch keeps the English `Display` and the human branch consults `i18n::localized_error_text`
- Error codes without a translation fall back to the English `Display`, the localization is fail-open and never blanks an error line
- In a fleet the error of each host follows the language in text mode and stays in English in JSON


## Agent Integration Details

### Required: registering and switching hosts
- Register hosts with `vps add` before repeated remote work, with a password, a key or `--use-agent` and `--agent-socket`
- Switch a host between password, key and agent with one `vps edit` call: `--key <PATH>`, `--password-stdin` or `--use-agent`
- Each clears the other methods and `updated` lists what changed
- A different `--key` drops the old passphrase unless the call brings a new one, and `--agent-socket` alone implies `--use-agent`
- FORBIDDEN: two primary auth methods in one `vps edit` call (clap exits 2) or a passphrase with no key (exit 64, record untouched)
- A `--key` path that does not exist exits 66 with `error_code` `file_not_found`
- In `vps add`, `--password` with `--key` exits 64, and `--use-agent` with either of them exits 2
- An RSA key file needs 2048 bits or more
- REQUIRED: read each `updated` entry as one of `host`, `port`, `user`, `password`, `key_path`, `key_passphrase`, `use_agent`, `agent_socket`, `timeout_ms`, `max_command_chars`, `max_output_chars`, `sudo_password`, `su_password`, `disable_sudo`, `tls`, `tls_sni`, `tls_client_cert`, `tls_client_key`, `tls_ca` and `tags`
- Those 20 names are also the enum in `docs/schemas/vps-edit.schema.json`
- REQUIRED: name hosts with ASCII letters, digits, dot, hyphen and underscore, starting with a letter or digit, 1 to 255 bytes
- `vps add`, `vps rename`, `vps edit --name` and `vps import` refuse other names with exit 64
- `vps import` validates every item first and lists every invalid name at once, writing nothing, also under `--dry-run`
- An older `config.toml` with other names still loads, even with control characters
- `doctor` lists them in `local.invalid_host_names` and `vps rename '<old name>' <new name>` repairs them
- A name with a control character is refused as a target by `exec`, `health-check`, `--hosts` and `connect` with exit 64, and `connect` writes no marker
- `tls mtls import --name` refuses control, formatting and bidi characters with exit 64 and creates no directory

### Required: credentials, commands and SCP scope
- Supply a password or a key, empty credentials are rejected at write time
- Treat an empty password in list and show JSON as `null` (key-only hosts) and a non-empty one as masked with three asterisks
- An empty remote command fails with the technical message `empty command` (always English) and exit 64
- `su-exec` with no stored password and none in the call exits 64 with `su_password_missing`
- Pass `--timeout-ms` for every `tunnel` invocation
- Treat `scp` as regular files only, no directories and no `-r`
- For trees and remote filesystem operations use `sftp` (`upload` and `download` with `--recursive`, `ls`, `mkdir`, `rm`, `stat`, `rename`)
- REQUIRED: use product line 0.5.3 as the floor for SSH File Transfer Protocol (SFTP) (the current line is 0.5.7), G1 fixed upload truncation to zero bytes, and never depend on crates.io 0.3.9 for SCP because that wire was broken (a stale release, kept here as history)
- Verify transfers with a destination `sha256` (G15), not with client-reported sizes alone

### Required: SCP results and export format
- Parse an SCP success with `docs/schemas/scp-transfer.schema.json` (`ok`, `event` `scp-transfer`, `direction`, `vps`, `local`, `remote`, `bytes`, `duration_ms`)
- A missing SCP local or remote file exits 66 with `file not found: <path>`, canonical path and no stacked `SCP:` prefix
- Read `mtime_preserved` and `durable` on the `scp-transfer` event, preserving mtime and mode is best effort (G-SCP-R01/R02)
- An `scp` upload cut by the deadline or a signal, or an `sftp` one over a file that already exists, can leave half of the file under the final name, so repeat the copy or check the file before using it
- That error ends with `the file on the server may already have changed`, over `scp` and over `sftp`
- Two `scp` uploads to the same remote file at the same time can both succeed with the content mixed, as with the `scp` of OpenSSH
- To avoid that, send the file under a name of your own in the same folder and then run `ssh-cli exec <VPS> "mv -f -- <TMP> <FINAL>" --json`
- An `sftp upload` of a new file goes to a temporary name and is renamed at the end, except in a folder where the server forbids renaming or removing, which gets the direct write
- In a folder of an OpenSSH server that lets you create but not remove, `sftp upload` ends with success, an error line on stderr gives the path of the `.ssh-cli.partial` that was left, and the next files of that folder go straight to the final name
- A file that appears under the final name during that upload is left as it is, and the upload fails with `remote_refused`
- An `sftp upload` over an existing file first removes the group and other permissions that the local file does not have, and only then sends the content
- An `scp` upload over an existing file keeps its old permission until the end of the copy, so whoever could read the old content can read the new one meanwhile, and `sftp` does not have this limit
- An upload over an existing file ends with the permission of the local file, as `scp -p` does, so a 644 file sent over a 600 one leaves it 644, over `scp` and `sftp`
- A download cut the same way leaves the final path untouched, and the CLI removes `<random>.ssh-cli.partial` from the destination folder
- `kill -9`, a dead network, a second signal or, outside Linux, a closed terminal can leave a temporary file, and `*.ssh-cli.partial` can be removed when no download is running
- When the server does not confirm the removal of a temporary upload file, stderr gets an error with its path
- On one host, except for `scp` with several files or with `--src` and `--dest`, the deadline of a transfer exits 74 with `retryable: true`, and a signal exits 129, 130 or 143, with an error envelope only when an upload may have changed the file on the server
- The error of a copy cut by the deadline does not say how much arrived, and a repetition starts from zero, so raise `--timeout` before you repeat it
- An `sftp rm`, `sftp rmdir`, `sftp mkdir` or `sftp rename` whose answer was lost has `retryable` `false`, because the change may have happened, so check with `sftp stat` first
- Ctrl+C after that request was sent exits 130 with no warning that the change may have happened
- Two sources with the same final name exit 64, on an upload before the connection and on a download before the first file
- A local destination that is a folder, a link to a folder, a FIFO or a device exits 64, for `scp`, for `sftp` and for `vps export -o`, and so does a file of the profile itself, such as `config.toml` or `known_hosts`
- `scp` sends the real name of the file, including a backslash on a POSIX server, and with several files one whose name is already a folder in the destination is refused
- `scp upload` exits 64 for a local file with a line break in its name
- On a POSIX server the remote path of `scp upload` and of a one-file `scp download` can have a line break, while `sftp` exits 64 for a remote path with a control character
- Send a file whose name has a line break with `sftp upload` and a full remote path without the line break
- `scp upload` of a local file without read permission fails before it creates anything on the server
- `sftp upload` of a local link and `sftp download` of a remote one exit 64, while `scp upload` sends the file that the link points to
- A download over a local link to a file replaces the link with the file
- A download from an OpenSSH for Windows server, over `scp` or `sftp`, ignores the received mode and keeps the mode of the existing local file or the system default
- On such a server `scp` refuses a path with straight or curly double quotes, `%`, `$`, a backtick, `*`, `?`, `[` or control characters, and the error suggests `sftp`
- `vps export` body follows the resolved output format, so a non-TTY agent gets the JSON envelope `vps-export` even when `-o` names a `.toml` file
- A TOML body requires `--output-format text` without `--json`, because `--json` always wins
- With `-o`, stdout carries only the summary `ok`, `event`, `format`, `include_secrets` and `path`, and `docs/schemas/vps-export.schema.json` accepts both shapes

### Required: export and import of secrets
- A redacted `vps export` clears every secret: `password` is an empty string and `key_passphrase`, `sudo_password` and `su_password` are `null`, never `sshcli-enc:` ciphertext of empty (EXP-001)
- When stdout is not a terminal, `--include-secrets` requires `-o` or `--output`, or `--i-understand-secrets-on-stdout`, otherwise it exits 64, and on a terminal it prints the secrets on the screen. A JSON body carries the passwords in clear text, even with `-o x.toml`, and only the TOML of `--output-format text` keeps them encrypted when the registry is
- `vps import` accepts TOML (English keys and legacy Portuguese load aliases) or a JSON `vps-export`, and `--allow-incomplete` accepts redacted or skeleton hosts
- `vps import` exits 64 when it would replace an existing host and lose a stored credential or its TLS settings, TLS itself and the SNI included, even with `--allow-incomplete`. A file that brings another login method is accepted, and it replaces the old password or key of that host
- It also exits 64 when it would allow sudo again on a host with `disable_sudo`, and nothing is imported, so run `vps edit <NAME> --enable-sudo` first when you want that
- An encrypted TOML export with secrets made before a key rotation opens only with the old key
- The user key is `username` in TOML (legacy `usuario`) and `user` in JSON

### Required: wire format and secrets flags
- `added_at` is optional on import (serde defaults to now) and the wire format is schema v3, which serializes English keys
- Prefer the secrets CLI flags `--allow-plaintext-secrets`, `--secrets-key-file` and `--use-keyring` over environment variables, because a command that loads the primary key exits 64 while `SSH_CLI_SECRETS_KEY` or `SSH_CLI_SECRETS_KEY_FILE` is set, unless `--secrets-key-file` gives the key
- Measured with `SSH_CLI_SECRETS_KEY` set and no `--secrets-key-file`, on a registry that holds a secret: `vps list`, `vps show`, `vps add`, `vps edit`, `vps rename`, `vps remove`, `vps export`, `doctor`, `secrets status`, `secrets reencrypt`, `connect` and `exec` exit 64, while `vps path`, `locale show`, `schema`, `commands` and `tls provider` never touch secrets and exit 0
- On a registry with no stored secret `vps list` and `exec` do not load the key and work with the variable set, while `vps edit` exits 64 when it writes a secret without `--secrets-key-file`
- With one of the two variables set and no `--secrets-key-file`, `secrets init` exits 64 and creates no key, and with `--force` it exits 64 only when the registry holds a secret
- `secrets init --json` and `secrets reencrypt --json` emit `secrets-init` and `secrets-reencrypt` (`docs/schemas/secrets-init.schema.json`, `docs/schemas/secrets-reencrypt.schema.json`)
- A first secret write may set `secrets_key_auto_created: true` on the same success JSON, one document
- The schema catalog is in [docs/schemas/README.md](schemas/README.md)
- REQUIRED: on `tunnel --json`, wait for the stdout object with `event: "tunnel_listening"` (`docs/schemas/tunnel-listening.schema.json`) before using the local port
- The process stays alive until the timeout or a signal, the post-bind deadline ends with exit 0 (TUN-002), a SIGHUP, SIGINT or SIGTERM prints `tunnel_closed` with `reason` `signal` and exits 129, 130 or 143, and a pre-bind timeout remains 74
- A connection that died ends with `reason` `session_closed`, `ok` `false`, exit 74 and `retryable` `true`, and a fatal failure of the listener ends with `accept_error`, `ok` `false` and exit 74
- REQUIRED: the tunnel `--bind` defaults to `127.0.0.1` (loopback)

### Allowed: auth and timeout overrides
- `tunnel` and `health-check` may use `--password-stdin`, `--key`, `--key-passphrase`, `--key-passphrase-stdin`, `--use-agent` and `--agent-socket` (CLI-005/006 parity with exec and scp)
- REQUIRED: expect a method on the command line to replace the stored ones, so a rejected `--key` or `--use-agent` fails and never falls back to the saved password
- FORBIDDEN: pass two login methods to a command that connects, because the call is accepted and tries the key, the agent and the password in this order, so a success does not say which one worked
- FORBIDDEN: pass two `--*-stdin` flags in one call or an empty secret, both exit 64
- To remove a stored secret use `--clear-sudo-password`, `--clear-su-password` or `--no-key`, which also removes the passphrase
- `health-check --timeout <ms>` when the host default is too long or too short
- REQUIRED: prefer multi-host fan-out for fleet work: `exec`, `sudo-exec`, `su-exec`, `scp`, `sftp` and `health-check` with `--all` or `--hosts a,b,c` run bounded concurrent sessions (`Semaphore` and `JoinSet`), not one process per host
- Batch JSON applies to both multi modes, even when `--hosts` lists one name
- REQUIRED: a third selector exists on the exec family only: `exec`, `sudo-exec` and `su-exec` with `--tags t1,t2` address every host carrying any of those tags (`vps add --tag`)
- `--all`, `--hosts` and `--tags` are mutually exclusive and clap rejects any pair
- `scp`, `sftp` and `health-check` accept `--all` and `--hosts` but not `--tags`
- REQUIRED: parse multi-host JSON with `health-check-batch`, `exec-batch`, `scp-batch` and `sftp-batch` (`docs/schemas/*-batch.schema.json`), every envelope carries `batch_run_id` and `max_concurrency`
- `scp-batch` and `sftp-batch` also carry `target_source` and its alias `host_source`, with `selector` in a fleet and `argv` in the `scp-batch` of several files on one host, while `exec-batch` and `health-check-batch` carry neither
- ALLOWED: cap fan-out with the global `--max-concurrency N` (1..=64), the same gate limits tunnel accept forwards
- FORBIDDEN: assume sequential multi-host by default when `--all` is available, wall-clock is dominated by the SSH round-trip time (RTT) and concurrent sessions are the modus operandi

### Required: cancel, warnings and install
- Multi-file SCP and SFTP cancel fills the cancelled remainder so `results.len() == input.len()` (G5/G17)
- A `health-check` fleet stopped by a signal also lists every host, and a host never started carries `not attempted (fan-out admission stopped)` in `error`
- A `vps add --timeout` under 1000 and a password-like value on argv emit a warning on stderr, do not parse those lines as a JSON error envelope
- Install with `cargo install ssh-cli --locked`

### Forbidden: unsafe assumptions
- Assume a long-lived SSH connection across process runs
- Reintroduce long-lived daemon packaging into this repository
- Enable or emit product telemetry
- Retry blindly on exit 64, 65, 66 or 77
- Print or store primary-key material from `secrets` commands
- Treat SCP directory trees or a recursive `-r` as supported
- Install or call OpenSSH client binaries on the agent host for `ssh-cli`, because it speaks SSH in-process through `russh` and spawns no local `ssh`, `scp` or `ssh-keygen`
- REQUIRED: treat remote command strings as hostile input, NUL bytes are rejected with an invalid-argument error before the SSH channel exec (G-PROC-03)
- `sftp ls` and `sftp stat` escape `\n` and `\t` of a remote name in text mode, so a forged name cannot add lines

### Required: hostile input and SFTP integrity
- SFTP SETSTAT sends `atime` and `mtime` together (G3) and `set_metadata` is fail-closed (G4)
- A tree copied by `sftp` keeps the date of its files, and each new folder gets the time of the copy
- Permission bits are masked by direction, upload uses `SFTP_PERM_MASK` (`0o7777`) and keeps setuid, setgid and sticky on a file you already own (G12/G19), download uses `SFTP_PERM_MASK_UNTRUSTED` (`0o0777`) so server-sent elevation bits never land locally (A3)
- A tree is checked whole before the first write: a name that is not UTF-8, or that holds a control character or a backslash, exits 64 and nothing is copied
- A source or a destination of `scp` and `sftp` typed with bytes that are not UTF-8 exits 2 with plain text and no envelope, while `--key`, `--tls-client-cert` and `--tls-client-key` exit 64 with the envelope, always before the connection
- `skipped` on `sftp-transfer` counts the links, FIFOs and devices that the tree left out, so a success with `skipped` above 0 is not a full copy
- A FIFO or a device on the server exits 64 over `sftp`, before the file is opened
- `sftp ls` and `sftp download --recursive` stop with exit 64 as soon as one folder passes 100000 entries, and the limit is for each folder, so only the deadline stops a server with endless folders
- A tree with more than 64 levels of folders exits 64 in `sftp upload --recursive` and in `sftp download --recursive`
- SFTP download local `set_permissions` failures are errors, never silent (G18)
- The SCP client wire path (`client_real_scp.rs`) uses English identifiers and English channel errors (G16)


## CRUD and JSON Contract

### Machine-readable operations
- List hosts: `ssh-cli vps list --json` returns an array of masked host objects
- Show a host: `ssh-cli vps show <name> --json` returns one masked host object
- Discovery: `ssh-cli commands`, `ssh-cli schema [NAME]` and `ssh-cli doctor`
- Secrets: `ssh-cli secrets status --json` returns `encryption_active`, `key_source`, `key_file`, `plaintext_opt_out` and `at_rest`, with no `event` and no key material
- `secrets init --json` emits `event: "secrets-init"` and `secrets reencrypt --json` emits `event: "secrets-reencrypt"`
- CRUD success events when JSON is effective: `vps-added`, `vps-edited` (or `vps-renamed` when `vps edit --name` renames), `vps-removed`, `vps-connected` and `vps-import`, with `secrets_key_auto_created` on the same document when a key is auto-created
- Exec family on one host: `exec`, `sudo-exec` and `su-exec` with `--json` return `target_resolved`, `target_source`, their 0.5.5 read aliases `host_resolved` and `host_source`, `active_fallback`, `stdout`, `stderr`, `exit_code`, the truncation flags and `duration_ms` as one object (G8)
- `stdout_base64` and `stderr_base64` appear, on one host and in each fleet result, only when the delivered excerpt has bytes that are not valid UTF-8, and they hold those exact bytes
- `exec` sends the command text as written, with no `sh -c` wrapper, so the shell of the server interprets it
- FORBIDDEN: pipe data into `exec`, which does not forward stdin, so a command that reads its input waits until the deadline: give it `</dev/null` and send the data as a file
- A remote command ended by a signal has `exit_code` 128 plus the signal number, such as 137 for KILL and 143 for TERM, or 255 when the signal has no portable number, and the CLI itself exits 1
- An exit code of a Windows server above 31 bits comes as the negative number that the Windows tools show
- REQUIRED: read stdout even when `exec`, `sudo-exec` or `su-exec` fails with a timeout, a dropped session or a signal, because the output already produced comes there as the usual object, and `exit_code` `null` identifies it
- In that object `truncated_stdout` and `truncated_stderr` are `true` unless the server had already reported the end of the output, as for a command that closes its own output and keeps running
- That object comes before the error on stderr, it is absent when the command had produced nothing, and in a fleet the interrupted host carries the partial output in its own result
- REQUIRED: designate the target host in argv on every surface, including `health-check`
- A lone positional is a usage error (exit 64)
- The marker written by `connect` is reachable only through `--use-active` (GAP-SSH-EXEC-ARGC-001)
- For a call to one host, 64 means that no target was designated and 66 means that the designated target does not exist
- `--use-active` with no marker exits 66 with `no_active_vps`
- A selector exits 64 and nothing runs when a name of `--hosts` is not registered, when no host has a tag of `--tags` or when the registry has no host
- Read `target_source` (`argv`, `active_marker` or `selector`), or its alias `host_source`, before trusting where a mutation landed
- REQUIRED: read `target_resolved`, `target_source` and `active_fallback` on the error envelope too
- In a call to one host they are present whenever the failure happened after the host was resolved, and absent, never empty, for `vps_not_found`, for a fleet and for `scp` with several files or with `--src` and `--dest`
- `host_resolved` and `host_source` ship beside them as 0.5.5 read aliases, written from the same value, so bind new consumers to the canonical `target_*` spelling
- REQUIRED: `exec --step` aborts the batch when step zero exits 127, that code on the first step is the signature of a host name read as a command
- In a fleet the same guard works per host: only that host skips its remaining steps, and its `error` says they did not run
- A 127 at any later index, or any other failure code at any index, still runs the remaining steps, and the CLI exits 1 with the code of the first step that failed in `remote_exit_code`
- In a fleet the steps of a host come together in its `stdout`, each one after a line `--- step N: <command> ---`, where N starts at 0
- The guard does not protect on a Windows server, where a command that does not exist returns 1
- `sudo-exec` and `su-exec` exit 64 with `invalid_argument` on a server that identifies itself as OpenSSH for Windows, before the elevation password is sent, and in a fleet only that host fails
- Fleet exec: `ssh-cli exec --all '<cmd>' --json`, `sudo-exec --all`, `su-exec --all` or `--hosts a,b '<cmd>'` emit `event: "exec-batch"` (`exec-batch.schema.json`), and per-host partial failure does not abort the siblings
- A password option on the command line, such as `--sudo-password-stdin`, `--su-password-stdin` or `--password-stdin`, goes to every host of the call, even one with no stored password
- Tunnel is single host only, one bind and one session per one-shot, multi-host tunnels are N invocations with distinct ports or `--bind`
- Doctor: `ssh-cli vps doctor [--json]` emits a single root `event: vps-doctor` with `local` and `ssh_probe: null`, never two JSON roots
- Add `--probe-ssh` for a multi-host health fan-out embedded in `ssh_probe`, with an optional `--hosts a,b` subset
- When a probed host fails, stdout still holds the single `vps-doctor` document, stderr gets a `partial_failure` envelope and the exit is 1
- SCP multi-file on one host: `ssh-cli scp upload <VPS> f1 f2 … <REMOTE_DIR>` and `download <VPS> r1 r2 … <LOCAL_DIR>` use one SSH session and serial transfers (G-PAR-47)
- SCP multi-host and multi-file: `ssh-cli scp upload --all --src f1 --src f2 --dest <REMOTE_DIR>` or `--hosts a,b`, files serial on each session (G-PAR-48)
- With several files on one host, or with `--src` and `--dest` even for one file, `scp` tries all of them and answers `scp-batch` with one row for each file, and any failed row makes it exit 1 with `partial_failure`
- With several files on one host, `sftp` stops at the first failure and keeps the files already copied, and a success is one `sftp-transfer` with the sum of the bytes
- `--recursive` copies one folder given by position, and it exits 64 with several sources or with `--src` and `--dest`, on one host and in a fleet
- A one-file fleet download by `scp` writes `<local>.<vps>`, and by `sftp` it puts the host before the extension, so `./app.log` becomes `./app.<vps>.log`
- A one-file fleet download by `sftp` writes `<local>/<vps>` when `<local>` is a folder that exists or with `--recursive`, and a multi-file fleet download, by `scp` or `sftp`, writes under `<LOCAL_DIR>/<host>/`
- In a host name written by hand in `config.toml`, `/`, `\` and `%` become `%2F`, `%5C` and `%25` in that local name, and a name made only of dots gets `%2E` in place of the first dot, so a download never leaves the folder you gave and two hosts never share a folder
- REQUIRED: with `--all` or `--hosts`, more than one source travels through the named slots `--src` (repeatable) and `--dest`
- A selector plus three or more positionals is exit 64, because a non-positional flag may not remap a positional
- `--dest` is always a directory, whatever the source count, and the named slots also work on a single host
- Health on one host: `ssh-cli health-check <vps> [--timeout <ms>] --json` returns `name`, `status` and `latency_ms` plus the target echo
- Health on a fleet: `--all` or `--hosts a,b` emits `event: "health-check-batch"` (`health-check-batch.schema.json`)
- SCP on one host: `ssh-cli scp upload|download <vps> <local> <remote> --json` returns `scp-transfer` on stdout and failures use the error envelope on stderr
- SCP fleet and multi-file batches emit `event: "scp-batch"`, a multi-host and multi-file result `name` may be `host:path`
- SCP operational facts: use 0.5.3 or newer, the upload streams 32 KiB chunks, the download writes `<random>.ssh-cli.partial` in the destination folder and then renames, and a `sync_data` failure propagates before the rename (G9)
- SFTP: `ssh-cli sftp upload`, `ssh-cli sftp download`, `ssh-cli sftp ls`, `ssh-cli sftp mkdir`, `ssh-cli sftp rmdir`, `ssh-cli sftp rm`, `ssh-cli sftp stat` and `ssh-cli sftp rename` with the schemas `sftp-transfer`, `sftp-list`, `sftp-fs-op` and `sftp-batch`
- Locale: `ssh-cli locale show`, `ssh-cli locale set` and `ssh-cli locale clear`, with the one-shot `--lang`
- TLS: `ssh-cli tls provider`, `ssh-cli tls paths`, `ssh-cli tls mtls list`, `ssh-cli tls mtls import`, `ssh-cli tls mtls show`, `ssh-cli tls mtls remove`, `ssh-cli tls acme account create`, `ssh-cli tls acme account show`, `ssh-cli tls acme issue`, `ssh-cli tls acme complete`, `ssh-cli tls acme status` and `ssh-cli tls acme list`
- REQUIRED: the ACME commands take the domain through `--domain`, a bare positional exits 2
- Tunnel: `ssh-cli tunnel <vps> <local_port> [remote_host] [remote_port] --timeout-ms <ms> [--bind 127.0.0.1] --json` emits `tunnel_listening` on stdout after the bind and `tunnel_closed` on shutdown
- Tunnel modes (0.5.4): `--socks5` serves an RFC 1928 no-auth `CONNECT` proxy, `--remote-socket <PATH>` forwards to a remote Unix socket and `--reverse` asks the server to listen and deliver back to `<local_port>`
- The path of `--remote-socket` must be absolute, and any other exits 64
- The three are mutually exclusive
- `remote_host` and `remote_port` are omitted under `--socks5` and `--remote-socket` (passing them is exit 64) and mean the server's bind under `--reverse`, where `remote_port 0` lets the server allocate the port
- Both tunnel events carry `mode` (`local`, `socks5`, `streamlocal` or `reverse`), read it before interpreting the sibling fields because under `--reverse` `local_port` is the port the server allocated, while `remote_host` and `remote_port` carry the local delivery host and port
- `--i-accept-network-exposure` guards the local `--bind` in the three local modes and the remote bind under `--reverse`, the exposed end in that direction
- The local bind is IP-parsed by clap (a typo exits 2) and the remote bind is compared as text because RFC 4254 admits names and the empty string (a typo exits 64 from the guard)
- FORBIDDEN: pass `--bind` together with `--reverse` and expect it to matter, the flag is accepted by clap and then discarded silently because reverse delivery is forced to loopback
- Address the server-side listener through the positional `<remote_host>`
- A reverse tunnel asked for on loopback (`localhost`, `::1` or any 127.0.0.0/8 address) needs no `--i-accept-network-exposure` and refuses connections from outside, even when `GatewayPorts yes` makes the server listen on the network
- `tunnel_closed` counts in `forwards_served` the connections accepted and in `forwards_failed` those of them that never reached the destination
- Export: the `ssh-cli vps export` body is the JSON envelope `event: "vps-export"` on any non-TTY stdout and `--output-format text` is the only route to TOML
- Import: `ssh-cli vps import --file <path> [--allow-incomplete]`, a host that looks like a redacted export exits 64 unless `--allow-incomplete` is passed
- A missing `--file` exits 66 with `error_code` `file_not_found`, `error_class` `permanent` and `retryable` false, in the real run and under `--dry-run`, so fix the path and never retry the same argv
- List and show print an empty password as JSON `null` and a non-empty secret masked with `FIXED_MASK` (three asterisks)
- Validate payloads against the schemas under `docs/schemas/`, the index is [docs/schemas/README.md](schemas/README.md)

### Doctor fields and the config directory
- REQUIRED: read `ssh-cli doctor --json` as one document with `event: "vps-doctor"`, `ok`, `local` and `ssh_probe`
- `local` carries `layer`, `config_path`, `exists`, `permissions`, `config_dir_exposed`, `config_dir_permissions`, `invalid_host_names`, `schema_version`, `hosts`, `known_hosts`, `active_file`, `active_vps`, `secrets_at_rest`, `secrets_key_source`, `secrets_key_file`, `secrets_plaintext_opt_out`, `telemetry` and `runtime`
- `local.runtime` carries `os`, `arch`, `is_wsl`, `is_container`, `is_ci`, `is_termux` and `sandbox`

### Required: doctor fields
- Read `local.active_vps` (the host name, `null` when unset) beside `local.active_file` (its path)
- Read `local.config_dir_exposed` (boolean, always present), `local.invalid_host_names` (array of escaped names, always present, empty when every name is valid) and `local.config_dir_permissions` (four-digit octal such as `0700`, absent off Unix)
- Off Unix only `config_dir_permissions` is missing and `config_dir_exposed` reads `false`
- `permissions` still describes `config.toml` only
- Read them with `ssh-cli doctor --json --select local.config_dir_exposed`, because `--select` projects the `doctor` object directly and `--filter` and `--count-only` do not apply to one record
- A directory the CLI creates is born 0700 at every level, an existing default XDG directory is tightened to 0700 when it is not a symlink and belongs to the user
- Any other existing directory is never chmodded: `config_dir_exposed` is `true` and `config_dir_permissions` shows the mode
- `--config-dir something.toml` makes the parent directory the config directory for `secrets.key`, `known_hosts`, `active`, `lang` and the TLS files
- `known_hosts.lock` and `lang` are created 0600 and the export creates missing directories 0700
- REQUIRED: expect text mode to escape control, formatting and bidi characters as `\u{1b}`
- The escaped set is every `char::is_control` character plus U+00AD, U+061C, U+180E, U+200B to U+200F, U+202A to U+202E, U+2060 to U+2064, U+2066 to U+206F, U+FEFF and U+E0000 to U+E007F
- U+2065 is unassigned and stays out, and the same set is refused in host names and mTLS identity names
- JSON is unchanged and keeps those characters raw
- Remote `exec` output is not escaped, and invalid UTF-8 in it becomes replacement characters
- A registry entry with a control character in a tag, host or user (fields validated since before) still exits 65, only the host NAME is tolerant
- Two config tables that normalize to the same name exit 65 with `config has two hosts named ...`


## Exit Code Routing
- Exit 0 means success
- Exit 1 means a general runtime failure or a partial multi-host failure, inspect stderr and `remote_exit_code`
- Exit 2 means a clap usage error, printed as plain text on stderr with no envelope, fix the flags
- Exit 64 means a usage or argument error (including an empty command, an invalid name, a name of `--hosts` that is not registered or a refused `--dry-run`) or ACME permanent validation (`invalidContact`), fix argv and do not retry
- Exit 65 (`TomlDe`, JSON, schema, `config`) means a parse or data error, a stored secret that fails to decrypt or encrypted secrets with no key anywhere, so fix the input or the key
- Exit 66 means a missing VPS or file (`file not found: <path>` on SCP, on `vps import --file` and for a private key), register it or correct the name or path
- `connection_failed` during the authentication means that the connection dropped, not that the password is wrong, and a problem with the SSH agent exits 77 with the reason in the message
- Exit 69 means a host service is not answering (the OS keyring or the config lock), it is transient and retryable, except for a lost key on a machine without a keyring, which needs `secrets.key` back or `--secrets-key-file`
- Exit 70 means an internal failure with no user-fixable input, retrying unchanged will not help
- Exit 73 means that the config directory cannot be determined (`xdg_directory`), so pass `--config-dir`
- A full disk or a denied permission while saving the registry exits 74 and not 73
- Exit 74 means an IO or SSH connection failure, a timeout or a refusal by the server, so repeat only when `retryable` is `true`
- Exit 77 means an auth failure, a host-key policy, a `known_hosts` line with no fingerprint or a disabled sudo, try `--key`, `--password-stdin` or a passphrase on stdin and do not blind-retry
- When exit 77 comes from a `known_hosts` line with no fingerprint, `--replace-host-key` repairs the line
- Exit 141 means a broken pipe: the reader closed stdout, the output is incomplete, the state must be rechecked and the call is never retried blindly
- Exit 129, 130 and 143 mean signal termination (SIGHUP, SIGINT and SIGTERM), and a `tunnel` prints `tunnel_closed` with `reason` `signal` first
- When more than one of these signals arrives, the exit follows the order 143, 130, 129
- On Linux SIGHUP arrives when the terminal closes and stops the call like SIGTERM, a repeated SIGHUP does not force the exit while SIGINT or SIGTERM after it does, and a call started with `nohup` ignores it
- When a signal stops `exec`, `sudo-exec` or `su-exec` on one host and the server does not confirm the end, stderr gets an envelope with `error_code` `cancelled`, `exit_code` 129, 130 or 143, `remote_process_may_be_running` `true` and `retryable` `false`
- When the server confirms the end on that one host, the signal prints no envelope, only the partial output if there is any
- An upload on one host that a signal cut after it may have changed the file on the server prints the same `cancelled` envelope, without `remote_process_may_be_running`, except for `scp` with several files or with `--src` and `--dest`, which prints only the batch
- A signal during the connection or the authentication takes effect right away, without waiting for `--timeout`
- A fleet stopped by a signal never prints the `cancelled` envelope: it prints the batch, with `remote_process_may_be_running` on each host whose end was not confirmed
- A second signal, SIGINT or SIGTERM, on one host or in a fleet, sends KILL and returns right away on one host and within about 2 seconds in a fleet, with the text already received, `remote_process_may_be_running: true` and a remote process that can still be alive
- In fleet text mode the warning of a live process stays on the `ERR` line of the host, on stdout, the warning of replaced bytes goes to stderr with one line per host, and `--quiet` hides both
- These codes match the `Exit status:` section of `ssh-cli --help`


## Retry Strategy
- Prefer the JSON error envelope field `retryable` over exit-only heuristics and over `error_class` (`docs/schemas/error-envelope.schema.json`)
- Retry at most twice and only on `retryable: true`, with exponential full-jitter backoff (base 200 ms, cap 5 s, see `ssh_cli::retry::RetryConfig::agent_default`)
- Some errors have `retryable: true` and repeating alone does not solve them, so read `suggestion` first: an `sftp download` of a file in `/sys`, a lost primary key on a machine without an OS keyring, an `scp upload` to a FIFO that nobody reads and a TLS connection closed for lack of a client certificate
- An exit 74 with `remote_process_may_be_running: true` has `retryable: false`, so check the server instead of repeating
- That is also the answer when the session drops before the exit code arrives, with `error_code` `channel_failed`
- Give the outer process, for each host, `--timeout` × (1 + number of commands) + 6 seconds, where the command and each `--step` count one each
- The 1 is the connection with authentication, which has its own deadline equal to `--timeout`, each command gets another full one, and the 6 seconds are the ceiling for ending the remote command
- When only a process detached with `setsid` is left the warning comes at once, without spending that ceiling
- With `--timeout 10000` and two `--step` the worst case is 10 × (1 + 3) + 6 = 46 seconds
- That sum leaves out the OS keyring, which has no deadline, so a window that asks to unlock it can hold the call longer
- An `sftp rm`, `sftp rmdir`, `sftp mkdir` or `sftp rename` gets two full deadlines after the one of the connection, one to open the session and one for the change
- In `scp` and `sftp` each file gets a full `--timeout` after the one of the connection, on one host and in a fleet, and a `--recursive` tree counts as one file
- An `sftp` call with several files gets one more full deadline to open the session, while with one file, a tree, `sftp ls` or `sftp stat` the opening counts in the deadline of the operation
- An `sftp` server that does not answer while the session opens ends in `ssh_timeout` with exit 74
- A connection with no answer from the server for about 60 seconds is closed with any `--timeout`, while a command that only prints nothing is not affected, because the server still answers
- Never retry on `retryable: false` or on exit 64, 65, 66, 77, 1 (remote command), 129, 130, 143 or 141 without changing the inputs
- ACME permanent validation (`invalidContact` or another 4xx) is exit 64, not exit 74, so do not treat it as retryable network IO
- The ACME answers that ask you to come back later, HTTP 408 and 429, `rateLimited`, `badNonce` and `serverInternal`, exit 74 with `retryable: true`
- After a lost response, look up the state instead of repeating: the 66 hint of `vps rename` and `vps remove` says to run `vps list` first
- The binary does not auto-retry non-idempotent `exec`, `scp` or `sftp` in-process (one-shot least privilege)
- The agent re-invokes the process
- Shorten or split commands when an exit signals a `max_command_chars` rejection
- Confirm host key changes with a human before `--replace-host-key`


## Declared Limits
- Remote `exec` stdout and stderr are not escaped, not even in text mode, and invalid UTF-8 becomes replacement characters in the text fields
- On an OpenSSH server on Unix the remote abort reaches the processes of `exec`, `sudo-exec` and `su-exec`, and it uses the same elevation for the last two
- When that elevation fails the password is not tried again, and the error carries `remote_process_may_be_running` `true`
- A refused password is tried only once per command, even when the deadline expires during the refusal, but it can count twice in `sudo-exec`, where `sudo` asks again, and more when a helper program of the login becomes root without a session of its own or the `ps` of the server does not show the real user
- When `sudo` asks for a password and the marker of `sudo-exec` arrives only after the deadline or a stop signal, the password is not sent and the command does not run, but `sudo` counts one failed login on the account, even with the right password, so raise `--timeout` before you repeat it, while `su-exec` counts none
- With `--step` each step sends the password again, so a wrong one counts once per step
- When a loaded server does not list its processes in time, lists only a part of them or shows none of the command, that field is also `true`, even if the command already ended, and on a very loaded server or a slow network the 6 seconds of the abort can end before the last KILL and leave an elevated command alive, so check the server before you repeat it
- A server that shows some processes of the command and hides the others can still make the CLI report an end that did not happen
- The text that arrives after the deadline, while the CLI ends the command, is discarded
- It does not reach a forced command that ignores the requested one, for example with `ForceCommand`, and the process lookup runs that command again
- `sudo-exec` and `su-exec` send the password of the command only after a marker that the server prints before `sudo` or `su`, so a forced command that ignores the requested one does not receive it, and the call exits 74, with `remote_refused` when that command ends or with `ssh_timeout` when it waits for its input until the deadline
- Once that marker arrived, the abort sends the password with each TERM and KILL without waiting for another one, so only a forced command that accepts the first request and swaps a later one for a program that reads its input would receive it
- A forced command that records its input and passes the requested command on without a terminal still receives the password
- With a forced command, exit 0 of `exec`, or of `sudo-exec` with no password, does not prove that the requested command ran, because the code is the one of the forced command
- A forced command that accepts only a text that starts with `sudo` or `su` refuses `sudo-exec` and `su-exec` with a password, because an `echo` comes first
- A forced command that runs the requested one inside a terminal, as `script` and other session recorders do, does not work with `sudo-exec` and `su-exec` with a password: the marker comes back with another line ending, so the password is not sent, on purpose, because the terminal would repeat it in the output
- That call exits 74, with `ssh_timeout` at the deadline when `sudo` or `su` asks for the password, or with `remote_refused` right away when `sudo` does not ask for one, and then the command has already run, so remove the stored password with `vps edit <NAME> --clear-sudo-password`
- In `exec host 'sudo x'` with a passwordless `sudo`, TERM reaches `x` through `sudo`, but an `x` that ignores TERM can survive, with the warning
- In a plain `exec` a process that you moved to another session, with `setsid` for example, stays alive on purpose, and the error carries the warning, unless it had already lost its parent, as with `setsid -f`
- A process of the same session that lost its parent and has a group of its own is also left alive, and the error carries the warning
- A process that moved to a session of its own and lost its parent before a listing saw it can also escape, without the warning, and so does one that lost its parent and has a group of its own where the `ps` of the server does not show the session, as on macOS
- On a server without `ps`, or that is not OpenSSH, such as Dropbear, only the SSH signals are sent, so every timeout after the command started has `retryable` `false`, and it carries `remote_process_may_be_running` `true` unless the command ended by itself before the first signal
- `sudo-exec` puts `exec </dev/null; ` before the command when it sends a password, so a `sudoers` rule with the exact text of the command must include that prefix, and also the comment line when you pass `--description`
- When `sudo` asks no password, `log_input` in `sudoers` can record in the log of the server the one the CLI sent, so remove the stored one with `vps edit <NAME> --clear-sudo-password`
- `su-exec` puts `cat >/dev/null; ` before the command to empty its input, so the command does not read the password, but the login files of root, such as `.bashrc`, run before that and can still read it
- An `scp` upload to a FIFO on the server stays blocked until the deadline and exits 74 with `ssh_timeout`, while a download of one from OpenSSH fails at once with `remote_refused`
- An `scp` upload stopped while a FIFO that nobody reads was being opened can leave the `scp` of the server stuck there without the error saying so, so check the server before you repeat it
- `scp` recognizes a missing remote file only from an English message
- `scp download` of a file in `/proc` arrives empty, because it announces size 0, and `scp upload` of one exits 64 and leaves the file on the server as it was, so use `sftp`, which carries the content both ways
- An `sftp download` of a file that grows during the copy stops at the size it had at the start, and an upload of one sends what existed at the start, both with exit 0
- A log that is empty when the copy starts arrives empty, with exit 0, even when it grows during the copy
- A file that grows on a server that announces less than it delivers is cut at the announced size by `sftp download`, with no warning
- A file in `/sys` has less content than it announces, so `scp` and `sftp` fail with exit 74 in both directions, and `exec` with `cat` reads a remote one, while `sftp download` says `retryable: true` there although a repetition fails the same way, and the two uploads say `false`
- An upload of a file in `/sys` can leave the file on the server changed, over `scp`, and over `sftp` when the file already existed there
- `sftp upload --recursive` fails on a server that forbids `lstat`, because that question is what keeps the tree from following a link
- A read-only local file uploaded to a Windows server is expected to become read-only there
- Windows and macOS: NOT VALIDATED, because nothing ran on a real one, see [CROSS_PLATFORM.md](CROSS_PLATFORM.md)
- On a single record, `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only` and `--max-output-bytes` stay inert and are named under `agent_shape.ignored`, while `--select` and `--truncate-content` do reduce the record
- The name appears even when a collection flag is the only one passed, so `ssh-cli doctor --limit 2` answers with `agent_shape.ignored` instead of an unshaped body
- JSON keeps every character of the escaped set raw (for example U+202E and the zero-width space) because it is for machines
- Error bodies in JSON stay in English by design so agents receive stable text
- A legacy name raises no warning on load, `doctor` lists it
- macOS and Windows only pass a type check in the `cross-targets` gate, so mode 0700 and `getuid` were not executed there
- That type check does not cover the real SSH client, because it leaves the `ssh-real` feature out
- Windows has no chmod, so the config directory relies on the profile access control list (ACL)
- The OS keyring runs for real only on Linux in this repository, while Keychain and Credential Manager pass only the type check of the `cross-targets` gate


## Crate Integrations
- Publish consumers depend on the CLI contract, not on an unstable library API
- Pin library experiments to an exact crate version when linking `ssh_cli` as a lib
- Prefer PATH-installed binary integration for agents
