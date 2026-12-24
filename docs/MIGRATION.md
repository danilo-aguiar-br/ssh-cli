# Migration Guide


> Move from ssh-cli 0.3.3 (or later) to 0.5.7 without losing multi-host inventory.

- Read this document in [Portuguese (pt-BR)](MIGRATION.pt-BR.md)


## What Changes

### Since 0.5.7 (upgrade from 0.5.6)
- `ssh-cli exec` sends the command exactly as written and the login shell of the remote user runs it, where 0.5.4 to 0.5.6 wrapped every command in `sh -c`
- A command that depends on `sh` for a user whose login shell is another one must now say so, for example `sh -c '...'`
- `ssh-cli sudo-exec` still runs the command through `sh -c` on the server, and `ssh-cli su-exec` now uses `su - root -c`, with `cat >/dev/null; ` before the command to empty its input, and with a password both start with an `echo` of a random marker
- With a password, `ssh-cli sudo-exec` and `ssh-cli su-exec` send it only after that marker comes back, and exit 74 when a forced command ignores the requested one, with `remote_refused` when that command ends or with `ssh_timeout` when it waits for its input until the deadline
- A timeout, Ctrl+C, SIGTERM or SIGHUP now ends the remote process, with TERM first and KILL after, and `ssh-cli sudo-exec` and `ssh-cli su-exec` do it with the same `sudo` or `su`
- A command that exceeds the timeout can take up to about 6 seconds more to return: up to 2 after TERM, up to 2 after KILL and up to 2 for one last KILL
- A command that started and was cut by the deadline, a signal or a lost session always has `retryable: false`, even with a confirmed end, so check its effect on the server before you repeat it
- When the end is not confirmed, the error also carries `remote_process_may_be_running: true`
- Without `ps` on the server, with a forced command that ignores the requested one, on a Windows server or on a server other than OpenSSH, every timeout after the command started carries `remote_process_may_be_running: true`, unless the command ended by itself before the first signal
- The same answer comes when an OpenSSH server does not list its processes in time, lists only a part of them or shows none of the command, even if the process ended
- Decide by `retryable` and never by exit 74: a full disk, a denied permission, a refused TLS certificate and a refusal by the server also exit 74, and now say `retryable: false`
- Expect four new values of `error_code`: `remote_refused` for a refusal by the server, `exit_status_missing` for a command that ended with no exit code, `cancelled` for a run stopped by a signal and `not_attempted` for a host that `--fail-fast` never started
- A device that never sends an exit code used to give exit 0 and now gives exit 74 with `exit_status_missing`
- In a fleet read `error_code` and `retryable` of each failed host, and repeat only the hosts where `retryable` is true
- `ssh-cli sftp rm`, `ssh-cli sftp rmdir`, `ssh-cli sftp mkdir` and `ssh-cli sftp rename` have `retryable: false` when the answer is lost after the request was sent, so check with `ssh-cli sftp stat` before you repeat them
- A script that passes `--password`, `--key` or `--use-agent` must pass a method that works, because the call no longer falls back to the stored credentials
- Pass one `--*-stdin` flag per call and never an empty secret, because both exit 64
- To remove a stored secret use `--clear-sudo-password`, `--clear-su-password` or `--no-key`, which also removes the passphrase
- `ssh-cli secrets init --force` can be interrupted and repeated without losing a stored password, and with `--secrets-key-file` it writes the new key to the profile
- On Linux and macOS, when `config.toml` is a link of your own, a save writes to the file it points to and keeps the link, and it exits 74 and changes nothing when that file cannot be written or belongs to another user
- A save through a link also locks the folder of the real file, so a `config.toml.lock` appears there too, and calls by either folder wait for each other
- `ssh-cli secrets init --force` exits 64 when `secrets.key` is a link, or when `config.toml` is a link and the folder of the real file has another `secrets.key`, so put the key file itself in the place of its link, or remove that other key, and then rotate
- `ssh-cli secrets init --force` also exits 64 when another `.toml` of the same folder uses the same key, so move that file to a folder of its own with a copy of `secrets.key` first
- The first password stored through a link of `config.toml` exits 64 when the folder of the real file has another `secrets.key`, because the registry would no longer open from there
- `ssh-cli secrets init` without `--force` exits 64 when the stored secrets already open with a key, and `ssh-cli secrets status` says `plaintext` while any of them is in clear text
- With `--use-keyring`, a call that writes a key or an encrypted registry exits 69 when the OS keyring does not answer, so drop that flag on a machine without a keyring
- An encrypted registry without its `secrets.key` exits 69 when the OS keyring did not answer and 65 when it answered that it does not have the key
- Export again after a key rotation, because an encrypted TOML export made before it opens only with the old key
- A tunnel whose connection died ends with `reason` `session_closed`, and it and `accept_error` exit 74, where both exited 0
- Ask for a routable address with `--reverse` when clients come from outside the server, because a reverse tunnel on `127.0.0.1` now refuses them even with `GatewayPorts yes`
- `ssh-cli sftp upload` of a new file needs permission to rename and to remove in the remote folder, and falls back to the direct write where the server forbids one of them
- A file that appears under that final name during the upload is left as it is, and the upload fails with `remote_refused`
- `ssh-cli sftp` refuses with exit 64 a FIFO or a device on the server, and `ssh-cli sftp download --recursive` refuses a source folder that is a link, so give the path the link points to
- An `ssh-cli sftp download` of a file that grows during the copy stops at the size it had at the start, and an upload of one sends what existed at the start, both with exit 0
- A log that is empty when the copy starts arrives empty, with exit 0, even when it grows during the copy
- `ssh-cli scp upload` of a file in `/proc` exits 64 and leaves the file on the server as it was, so use `ssh-cli sftp upload`, which now sends the content
- In a folder of an OpenSSH server that lets you create but not remove, `ssh-cli sftp upload` ends with success, an error line on stderr gives the path of the `.ssh-cli.partial` that was left, and the next files of that folder go straight to the final name
- Rename the sources of a call that would give two files the same final name, because it now exits 64
- Change a local destination that is a FIFO, a device or a link to a folder, because it now exits 64
- A tree with a name that is not UTF-8, or that holds a control character or a backslash, exits 64 with nothing copied, and `skipped` counts the links, FIFOs and devices left out
- A path in `--key`, `--agent-socket`, `--tls-client-cert` or `--tls-client-key` that is not UTF-8 exits 64 instead of being changed, so rename the file
- `ssh-cli vps import` exits 64 when it would replace an existing host and lose a stored credential or its TLS settings, TLS itself and the SNI included, even with `--allow-incomplete`, so export with `--include-secrets` or remove the host first. A file that brings another login method is accepted, and it replaces the old password or key of that host
- It also exits 64 when it would allow `sudo` again on a host that has it off, so run `ssh-cli vps edit <NAME> --enable-sudo` first if you want that
- Pass `--tls` together with `--tls-sni`, `--tls-client-cert`, `--tls-client-key` or `--tls-ca`, because `ssh-cli vps add`, `ssh-cli vps edit` and `ssh-cli vps import` refuse them with exit 64 on a host with TLS off
- For a server signed by your own CA use `--tls-ca <PATH>`, which replaces the public CAs for that host, and `--no-tls-ca` to go back to them
- A host stored before with a TLS option and TLS off keeps connecting without TLS, so turn it on with `ssh-cli vps edit <NAME> --tls` if you expected it
- `ssh-cli vps import` refuses with exit 64 an export of such a host, so fix the host with `--tls` or `--no-tls` before you export it
- Expect exit 74 instead of 64 for a `--secrets-key-file` without read permission, and 64 instead of 74 for a `secrets.key` that is a folder, is too big or is not text
- Expect exit 66 with `file_not_found` instead of 74 with `retryable: true` when the private key file of a host no longer exists, so stop repeating that call
- `ssh-cli vps edit --no-tls` now also removes the stored SNI and the paths of the client certificate, of its key and of the CA file, so pass them again when you turn TLS back on
- Point `ssh-cli vps export -o` and the downloads of `ssh-cli scp` and `ssh-cli sftp` to a file outside the profile, because a file of the profile itself exits 64
- With `--allow-plaintext-secrets` in a profile without a key, a secret that starts with `sshcli-enc:` exits 64, so store it encrypted, without that flag
- On Linux SIGHUP, which arrives when the terminal closes, now stops the call like SIGTERM and exits 129, so start with `nohup` a call that must outlive the terminal
- `ssh-cli scp` keeps a backslash in the file name on a POSIX server, and in a call with several files refuses one whose name is already a folder in the destination
- `ssh-cli scp upload` refuses with exit 64 a local file with a line break in its name
- On a POSIX server the remote path of `ssh-cli scp upload` and of a one-file `ssh-cli scp download` can have a line break, while `ssh-cli sftp` refuses with exit 64 a remote path with a control character
- A server with no algorithm in common no longer says `retryable: true`, so do not repeat the call
- `ssh-cli tls acme issue --staging` needs an account created with `--staging`, and an account with no recorded server must be created again with `--force`
- `--timeout` now limits `ssh-cli tls acme account create`, `ssh-cli tls acme issue` and `ssh-cli tls acme complete`, which stop after 120 seconds without it, so pass a larger one if your CA is slow, and never `--timeout 0`, which exits 64 there
- A stored ACME account or a pending ACME order that is not valid, and a client certificate that does not work with its key, exit 64 with `retryable: false` instead of 74 with `true`, so create the account or the order again, or fix the pair
- `ssh-cli tls mtls import` exits 64 when the key does not belong to the certificate
- A host with invalid TLS settings, which used to connect without TLS, now exits 64, so fix it with `ssh-cli vps edit` or turn TLS off with `--no-tls`
- A `known_hosts` line with no fingerprint exits 77 for that host, so confirm the key and use `--replace-host-key` once
- Add the prefix `exec </dev/null; ` to a `sudoers` rule that lists the exact text of the command sent by `ssh-cli sudo-exec` with a password, and also the comment line when you pass `--description`
- `--description` goes in a comment line of its own before the command, so the line number in shell errors goes up by 1, and a `ForceCommand` that checks the start of the command must accept that comment and, in `ssh-cli sudo-exec` and `ssh-cli su-exec` with a password, the `echo` that comes before `sudo` or `su`
- When `sudo` is written inside a plain `ssh-cli exec`, a login that is not root cannot signal directly what `sudo` started, and TERM reaches that command through `sudo` itself, which passes it on
- Such a command can only stay alive if it ignores TERM, and then the error carries `remote_process_may_be_running: true`, so use `ssh-cli sudo-exec` for a command that must be ended
- A process that a plain `ssh-cli exec` moved to a session of its own, for example with `setsid`, is left alive on purpose, and the error carries the warning, unless the process had already lost its parent, as with `setsid -f`, and then the warning may not come
- A process of the same session that lost its parent and has a group of its own is also left alive, and the error carries the warning
- `ssh-cli sftp ls` lists the entries in the order the server sends them, so sort them yourself if you depend on an order
- The partial file of a download is now `<random>.ssh-cli.partial` in the destination folder, without the name of the downloaded file, so a script that looks for `{path}.ssh-cli.partial` or `{path}*` no longer finds it and must look for the suffix `.ssh-cli.partial`
- The next download does not reuse a partial file left by a killed process, so remove it by hand when no transfer is running
- The text already printed is kept when the timeout expires, the session drops or Ctrl+C arrives: one host prints it on stdout with `exit_code: null` before the error, and a fleet keeps it in the result of that host
- A failed command can therefore have a result on stdout, so decide by the exit code and not by whether stdout is empty
- A cancellation has its own error, with `error_code` `cancelled` and the text `operation cancelled by signal`, where it used to be classified as a configuration error or an invalid argument
- A second Ctrl+C or SIGTERM sends KILL and returns right away with one host and within about 2 seconds in a fleet, with `remote_process_may_be_running: true` and the error `operation cancelled by signal`
- `--fail-fast` now also stops `ssh-cli scp`, `ssh-cli sftp`, `ssh-cli health-check` and `ssh-cli vps doctor --probe-ssh`, so expect hosts with `not_attempted` there
- A remote command ended by a signal used to come back as a success with `exit_code: null`, and now `exit_code` is 128 plus the signal number (or 255 when the signal has no portable number), the CLI exits 1 and a fleet shows `ok: false`
- A session that drops before the exit code arrives is now an error, where a fleet reported success
- A connection that drops during the login now exits 74 with `connection_failed`, where it exited 77 with `authentication_failed` like a wrong password
- When the timeout expires or the session drops after the exit code and before the end of the output, the real exit code stands and `truncated_stdout` and `truncated_stderr` are `true`
- Each host in a fleet carries `truncated_stdout` and `truncated_stderr` when its output was cut, and they are absent otherwise
- A fleet with `--step` stops the steps of one host when step zero exits 127, and the other hosts continue
- `stdout_base64` and `stderr_base64` carry the original bytes when the text lost bytes that are not UTF-8, and they are absent otherwise
- An OpenSSH server for Windows is recognized by the identification it sends, with no new flag
- On a Windows server `ssh-cli sudo-exec` and `ssh-cli su-exec` exit 64, `--description` is not sent, and the mode reported for a downloaded file is ignored
- On a Windows server `ssh-cli scp` refuses a path with a straight or curly double quote, `%`, `$`, a backtick, `*`, `?`, `[` or a control character, so use `ssh-cli sftp` for such a path
- A batch or fleet `ssh-cli scp` download refuses a file name that would leave the chosen folder or that holds a control character or a path separator, as `ssh-cli sftp` already did
- A local read-only file sent to a Windows server is expected to become read-only there
- BREAKING for library users: `ssh_cli::ssh::packing` lost `new_remote_job_marker`, `is_remote_job_marker`, `wrap_with_abort_marker` and `pack_abort_pkill`, and nothing replaces them because the client aborts by itself
- BREAKING for library users: `ExecutionOutput`, `HostExecResult`, `ExecutionJson`, `ExecHostJson` and `ErrorEnvelope` gained public fields, so code that builds them by hand must set the new fields
- The same is true of `TransferResult`, `HostScpResult`, `HostSftpResult`, `HostHealthResult`, `ScpHostJson`, `SftpTransferJson`, `HealthHostJson`, `HealthCheckRequest` and `TunnelStats`
- `TunnelCloseReason` gained `SessionClosed`, so a `match` that lists every variant needs it, while `SshCliError` gained `Cancelled`, `RemoteRefused`, `ExitStatusMissing` and `UploadUnfinished` and is `#[non_exhaustive]`, so outside code already has a `_` arm
- `exit_code_is_retryable` now answers yes only for exit 69, so for exit 74 ask `is_retryable()` of the error
- BREAKING for library users: `PackedCommand` gained `mark`, the line that must arrive before the password goes, so run a packed command with `run_packed`
- BREAKING for library users: `ssh_cli::secrets::init_primary_key` no longer receives `force`, `SshClient::open_sftp` returns a session of this crate instead of the `SftpSession` of `russh-sftp`, and `ssh_cli::output::print_sftp_transfer_json` receives a `&TransferResult`
- BREAKING for library users: `Rfc3339Utc` lost `from_utc`, `as_datetime`, `into_inner` and the conversions from and to the `DateTime<Utc>` of `chrono`, so use `try_new` with RFC 3339 text and `to_rfc3339`
- BREAKING for library users: `Rfc3339Utc` and `HttpsUrl` read text with `FromStr` instead of `TryFrom<&str>`, so use `.parse()`
- BREAKING for library users: `tls::commands::run_tls_command` takes `timeout`, `tls::acme_complete` takes `deadline`, and `extra_root_pem` of `TlsClientOptions` became `root_ca`, which replaces the public CAs instead of joining them
- `VpsRecord`, `MaskedVpsJson`, `ExportHostJson`, `ImportHostEntry` and `VpsAction::Add` gained `tls_ca`, `EditRequest` and `VpsAction::Edit` gained `tls_ca` and `no_tls_ca`, `TlsConnectOptions` gained `root_ca`, `TunnelStats` gained `forwards_connected`, and `TunnelClosedInput` and `TunnelClosedJson` gained `forwards_failed`
- `key_path_string` of `SshAuthArgs` now returns a `Result`, the constant `TUNNEL_SIGNAL_POLL_INTERVAL_MS` is gone, and `ssh_cli::i18n::Message` gained variants
- The dates in the config file and in the JSON keep the same format, so no file needs to be converted
- `russh-sftp` 2.3 became 4.0.0, which brings in `jiff` 1.1.1, and `rcgen` 0.14.8 became a direct dependency behind the `tls` feature, so a policy that lists the allowed crates must include them
- `russh` 0.65.1 became 0.67.1, which adds `rsa` 0.10.0 and `ml-dsa` 0.1.3 and removes `chrono` from `Cargo.lock`, and `tokio-util` 0.7.20 became a direct dependency behind the `ssh-real` feature
- Windows and macOS: NOT VALIDATED, so prove the Windows path on your own server before you depend on it

### Every command from 0.5.6 to 0.5.7
- The table has the 48 commands, and `No change` means nothing beyond the points of this list
- The section above explains each point, and the login of every command that connects now accepts an RSA key and a server that has only an RSA host key
- On Linux a closed terminal (SIGHUP) stops any command with exit 129
- The system language is found even when it is not the first one in its list, and in Portuguese the prefix `warning:` of text mode is now `aviso:`
- A registry that cannot be read, or that is a broken link, is an error in every command that reads it, where it counted as empty
- The save rules hold for `ssh-cli vps add`, `ssh-cli vps remove`, `ssh-cli vps rename`, `ssh-cli vps edit`, `ssh-cli vps import`, `ssh-cli secrets init --force` and `ssh-cli secrets reencrypt`: on Linux and macOS a `config.toml` that is a link stays a link, and with `--use-keyring` a keyring that does not answer is exit 69
- The login rules hold for every command that accepts `--password`, `--key` or `--use-agent`: an empty secret and two `--*-stdin` flags exit 64, and outside `ssh-cli vps add` and `ssh-cli vps edit` the stored login no longer replaces the one you passed
- In every `ssh-cli sftp` command `--timeout` also limits the opening of the session, which always had 10 seconds, and a refusal by the server is `remote_refused`

| Command | What changes |
| --- | --- |
| `ssh-cli vps add` | `--tls-ca` is new, a TLS option without `--tls` exits 64, `--agent-socket` alone turns the agent on, an encrypted PKCS#8 key is accepted, and `--check` no longer prints `ok: true` before its error |
| `ssh-cli vps list` | The JSON carries `tls_ca` when the host has one |
| `ssh-cli vps remove` | Only the save rules |
| `ssh-cli vps rename` | Only the save rules |
| `ssh-cli vps edit` | `--tls-ca` and `--no-tls-ca` are new, `--no-tls` also removes the stored TLS options, setting one with TLS off exits 64, and an encrypted PKCS#8 key is accepted |
| `ssh-cli vps show` | The JSON carries `tls_ca` when the host has one, and text mode has a `TLS CA:` line |
| `ssh-cli vps path` | No change |
| `ssh-cli vps doctor` | `secrets_at_rest` is `plaintext` while a stored secret is in clear text, and a host that fails in `--probe-ssh` carries `error_code` and `retryable` |
| `ssh-cli vps export` | `-o` over a file of the profile, a FIFO, a device or a link to a folder exits 64, and the body carries `tls_ca` when the host has one |
| `ssh-cli vps import` | Exits 64 when it would lose a credential or the TLS settings of an existing host, allow `sudo` again or bring a TLS option with TLS off |
| `ssh-cli connect` | No change |
| `ssh-cli exec` | The login shell of the user runs the command as written, a timeout or a signal ends the remote process, and the text already printed comes before the error |
| `ssh-cli sudo-exec` | The same timeout and signal rules, the password goes only after a marker of the server, the input of the command is empty, and a Windows server exits 64 |
| `ssh-cli su-exec` | The same as `ssh-cli sudo-exec`, with `su - root -c` in place of `su - -c` |
| `ssh-cli scp upload` | A file in `/proc` or with a line break in its name exits 64, a backslash stays in the name, and a server without `scp` is `remote_refused` |
| `ssh-cli scp download` | The partial file has a random name, a local destination that is a FIFO, a device or a file of the profile exits 64, and the mode sent by a Windows server is ignored |
| `ssh-cli sftp upload` | A new file goes to a temporary name first, two sources with one final name exit 64, a file in `/proc` is sent, and `skipped` counts what a tree left out |
| `ssh-cli sftp download` | Stops at the size the file had at the start, keeps the date of the remote file, has the same rules of `ssh-cli scp download` for the partial file and the destination, and `skipped` counts what a tree left out |
| `ssh-cli sftp ls` | The entries come in the order of the server, and a folder with more than 100000 entries exits 64 |
| `ssh-cli sftp mkdir` | `retryable: false` when the answer is lost after the request |
| `ssh-cli sftp rmdir` | `retryable: false` when the answer is lost after the request |
| `ssh-cli sftp rm` | `retryable: false` when the answer is lost after the request |
| `ssh-cli sftp stat` | No change |
| `ssh-cli sftp rename` | `retryable: false` when the answer is lost after the request |
| `ssh-cli tunnel` | A dead connection ends with `session_closed` and exit 74, `accept_error` also exits 74, `forwards_failed` is new, and a reverse tunnel on loopback refuses clients from outside the server |
| `ssh-cli health-check` | `--use-agent`, `--agent-socket` and `--fail-fast` now work, and a failed host of a fleet carries `error_code` and `retryable` |
| `ssh-cli secrets status` | `at_rest` is `plaintext` while a stored secret is in clear text, and `encrypted` in a profile with no key and no secret |
| `ssh-cli secrets init` | Without `--force` it exits 64 when the stored secrets already open with a key, and with `--force` a cut rotation loses nothing and a `secrets.key` that is a link exits 64 |
| `ssh-cli secrets reencrypt` | It saves with the key that opened the registry, `secrets.key.next` of a cut rotation included |
| `ssh-cli completions` | The script gains `--tls-ca` and `--no-tls-ca`, so generate it again |
| `ssh-cli commands` | The tree gains `--tls-ca` and `--no-tls-ca` |
| `ssh-cli schema` | The same 25 names, and the documents gain the new fields, so refresh a copy you keep |
| `ssh-cli doctor` | The same as `ssh-cli vps doctor` |
| `ssh-cli locale show` | It can show a language that is not the first one of the system list |
| `ssh-cli locale set` | No change |
| `ssh-cli locale clear` | No change |
| `ssh-cli tls provider` | No change |
| `ssh-cli tls paths` | No change |
| `ssh-cli tls mtls list` | No change |
| `ssh-cli tls mtls import` | A key that does not belong to the certificate exits 64, and a write that fails no longer leaves a new certificate beside the old key |
| `ssh-cli tls mtls show` | No change |
| `ssh-cli tls mtls remove` | No change |
| `ssh-cli tls acme account create` | Stops after 120 seconds without `--timeout` |
| `ssh-cli tls acme account show` | No change |
| `ssh-cli tls acme issue` | Stops after 120 seconds without `--timeout`, `--staging` needs an account created with `--staging`, the JSON gains `next_command`, and `dns_name` and `dns_value` come empty, where it exited 64, when the CA asks for no challenge |
| `ssh-cli tls acme complete` | Stops after 120 seconds without `--timeout`, and saves the private key before the request, so it can be repeated after a lost answer |
| `ssh-cli tls acme status` | No change |
| `ssh-cli tls acme list` | No change |

### Since 0.5.6 (upgrade from 0.5.5)
- This section is the whole path from 0.5.5 to 0.5.6
- BREAKING: the minimum supported Rust version (MSRV) is Rust 1.89, so a toolchain older than 1.89 no longer builds this release, even if it built 0.5.5
- The reason is `russh` 0.65.1, which declares `rust-version = "1.89"` and closes RUSTSEC-2026-0492, RUSTSEC-2026-0495 and two GHSA advisories
- Building from source still needs a C compiler, because the Transport Layer Security (TLS) provider is `aws_lc_rs` and `aws-lc-sys` compiles C, and a migration to pure Rust cryptography was tried and reverted
- The keyring backend alone would need 1.88.0, because `keyring` 4.2.0 declares `edition = "2024"` and `rust-version = "1.88.0"`, and the zbus Secret Service store follows
- Run `rustup update stable` before `cargo install ssh-cli --locked`
- `secrets init --force` no longer writes `secrets.key.bak`
- If you relied on that copy to recover from a lost key, export the key beforehand or keep the previous value supplied through `--secrets-key-file`
- No error tells you to restore `secrets.key.bak` any more: a registry whose key was lost opens only with that same key, restored as `secrets.key` or passed with `--secrets-key-file`
- `ssh-cli secrets reencrypt` saves with the key that opened the registry, so it neither recovers a lost key nor changes it, and `ssh-cli secrets init --force` is what changes it
- Since 0.5.7 the registry still opens after an interrupted rotation, with `secrets.key.next`, so no copy made by hand is needed for that case. Never delete that file, and run `ssh-cli secrets init --force` again to finish the rotation
- `secrets init --keyring` now writes to the OS store instead of an in-process mock, so the following `secrets status` reports `key_source: "keyring"` and `encryption_active: true`
- The store entry is scoped by the config directory, so a profile created with `--config-dir` no longer reads or overwrites the key of the real profile
- A key written by a previous `secrets init --keyring` is now found without repeating the flag, which is what makes it a store rather than a per-process variable
- The global `--use-keyring` now reaches `secrets init` too, so `--use-keyring secrets init` writes to the store instead of silently writing `secrets.key`
- On a machine with no answering credential store, `secrets init --keyring` exits 69 instead of reporting success
- BREAKING: a profile owns exactly one primary key, so `secrets init` now refuses with exit 64 when the profile already has a key in either store, and the message names `--force`
- Before this release the command accepted `--keyring` on a profile that held `secrets.key`, minted a second key and left the file answering first, which made every stored secret undecryptable
- `secrets init --force --keyring` now moves the key into the store and removes `secrets.key`, and `secrets init --force` on a store profile writes the file and removes the store entry
- If a profile already carries two keys from an earlier build, run `ssh-cli secrets init --force` once with the store you want to keep, then `ssh-cli secrets reencrypt`
- `vps list --select` now satisfies `docs/schemas/vps-list.schema.json`: the reduced item is the second published shape, and the reduction report stays on stderr
- Nothing changes for a consumer that reads the unshaped list, because that form is unchanged
- The global shaping flags changed behaviour for single-record payloads: `--select` and `--truncate-content` now reduce `vps show`, `doctor`, `commands` and every other object without a collection
- Read a field with `ssh-cli doctor --select local.config_dir_exposed` instead of piping to `jaq`
- A reduced record carries `agent_shape`, so a consumer that walks every key of `vps show --json --select` sees one extra object
- `docs/schemas/vps-show.schema.json` publishes both shapes through `anyOf`, and an unshaped run carries no `agent_shape`
- On a single record, `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only` and `--max-output-bytes` stay inert, and `agent_shape.ignored` now names each one that was passed instead of dropping it in silence
- A reduced bare array writes one JSON line to stderr with `"event":"agent-shape"`, carrying `input_count`, `output_count` and `dropped`, while stdout keeps the array's type and `--quiet` suppresses the line
- If your runner treats any stderr output as failure, pass `--quiet` or read the line and ignore it: the exit code and stdout are unchanged
- Rename is native: `ssh-cli vps rename <NAME> <NEW_NAME>` and `ssh-cli vps edit <NAME> --name <NEW_NAME>` move the registry key and keep every credential
- Stop using `ssh-cli vps export` → edit → `ssh-cli vps import` for this: the export redacts secrets, so the round trip forced you to retype the password
- Before 0.5.6 the round trip also dropped `use_agent` and `agent_socket`, so an agent-authenticated host silently lost its auth
- Since 0.5.6 `ssh-cli vps export` and `ssh-cli vps import` carry both fields, as measured in the export of an agent host
- BREAKING: `ssh-cli vps edit` switches the auth method, `--key` clears the password and the agent, `--password`/`--password-stdin` clear the key, its passphrase and the agent, and `--use-agent` clears the password and the key
- Before, a password host could not take a key (exit 64, `primary auth methods are mutually exclusive`) and the workaround was to pass through `--use-agent`
- Drop that workaround
- `updated` now lists what was cleared, but only fields that held a value
- Conflicting auth flags exit 2: `--key` with `--password*`, `--agent-socket` with `--key`, `--password*` or a passphrase flag, and a passphrase flag with `--use-agent` or `--password*` fail at parse time
- A passphrase with no key exits 64 and leaves the record untouched
- `ssh-cli vps edit X --use-agent --agent-socket S` stays valid
- A different `--key` path drops the old passphrase unless the same call brings a new one, and `updated` lists `key_passphrase`
- Before, a different key kept the passphrase of the old key on disk, an orphan that served no key
- `--agent-socket` alone now implies `--use-agent` and clears `password`, `key_path` and `key_passphrase`, so a password host given only a socket becomes an agent host
- Before, `--agent-socket` alone stored the socket on a host that kept authenticating by password, so it looked configured for the agent and was not
- BREAKING for hosts you create: names are strict, `ssh-cli vps add`, `ssh-cli vps rename`, `ssh-cli vps edit --name` and `ssh-cli vps import` accept only ASCII letters, digits, dot, hyphen and underscore, alphanumeric first, at most 255 bytes
- The strict rule also refuses `..`, a trailing dot or space, and Windows reserved names such as `CON`
- Older names with spaces or accents still load, list, show, resolve and can be renamed to a strict name
- `ssh-cli vps doctor` lists them in `local.invalid_host_names`
- A name with control or bidi characters stored in `config.toml` still loads: `ssh-cli doctor` lists it escaped, text output escapes it, and `ssh-cli vps rename '<old name>' <new name>` repairs it
- `ssh-cli vps import` validates every item and lists all bad names at once (`invalid VPS names in import (N): ...`, exit 64, nothing written, same in `--dry-run`)
- Lookups that become a target (`ssh-cli exec`, `ssh-cli health-check`, `--hosts` and `ssh-cli connect`) refuse a name with control or bidi characters as a usage error with exit 64, and `ssh-cli connect` writes no marker
- `ssh-cli tls mtls import --name` refuses control, formatting and bidi characters with exit 64 and creates no directory, while ordinary Unicode such as `serviço-1` is still accepted
- Two `[hosts]` tables whose names normalize to the same NFC name exit 65 with `config has two hosts named ...` (names escaped), and the loader keys the map by the NFC record name, so no host is lost silently
- An export of a legacy host with a non-strict name restores only after `ssh-cli vps rename`
- Text mode escapes control and bidi characters: as `\u{1b}` in messages, `ssh-cli vps list`, `ssh-cli vps show`, `ssh-cli health-check`, `ssh-cli doctor` and batch output
- JSON is unchanged, and remote `ssh-cli exec` output is not escaped
- `ssh-cli sftp ls` and `ssh-cli sftp stat` also escape `\n` and `\t` in the remote name in text mode
- The config directory is born `0700`: An existing default XDG directory is tightened to `0700`
- Any other existing directory (a `--config-dir` you pointed at) is never chmodded, writes a log warning (visible with `-v`) and shows as `local.config_dir_exposed` in `ssh-cli doctor --json`
- Read it with `ssh-cli doctor --json --select local.config_dir_exposed`, because `--select` projects the `ssh-cli doctor` object directly
- `ssh-cli doctor --json` gains `local.config_dir_permissions` (a four-digit octal string such as `0700`, absent off Unix), `local.config_dir_exposed` (boolean, always present) and `local.invalid_host_names` (array, always present)
- `--config-dir something.toml` makes the parent folder the config directory for `secrets.key`, `known_hosts`, `active`, `lang` and the TLS files, where before it left a folder named `something.toml` behind
- `ssh-cli vps export -o new/deep/e.json` creates the missing folders `0700` and never changes an existing one, and `known_hosts.lock` and `lang` are born `0600`
- Windows has no chmod, so the folder relies on the profile ACL
- BREAKING for library users: `paths::validate_and_normalize` returns `String` and keeps only the file-name rule. Call `VpsName::try_new` for host names
- BREAKING for library users: `Money`, `Brl`, `Usd`, `Currency` and the `rust_decimal` dependency are removed, and RUSTSEC-2026-0235 (it came in through `rkyv`) leaves the lock with them
- The nine `scripts/*.sh` are deleted
- Only the `.py` programs remain
- The stray file `json` in the crate root is deleted, and the package `exclude` now lists `/json`, `*.sh`, `__pycache__/`, `*.pyc` and `*.snap.new`
- `ssh-cli vps edit` can clear a field now: Eight flags remove instead of overwrite: `--no-key` (also clears the passphrase), `--no-agent-socket`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key` and `--clear-tags`
- Each, except `--clear-tags`, conflicts with the value flag of the same field, so `--no-key --key` is a parse error rather than an ambiguous instruction
- Clearing the only remaining auth method is refused with exit 64
- `--no-agent-socket` on a host that authenticates through the agent is also refused with exit 64 on Unix, because no default agent endpoint is left, while Windows has a default endpoint and allows it
- New events: `ssh-cli vps rename --json` and `ssh-cli vps edit --name --json` both emit `event: "vps-renamed"` with `name`, `previous_name`, `active_rewritten`, `updated`, `target_resolved` and `target_source`
- `vps-edited` is emitted only when nothing was renamed and carries no `previous_name`
- A parser that waited for `vps-edited` after `ssh-cli vps edit --name` must now accept `vps-renamed`
- `updated` is always present: the fields whose stored value changed, in application order, each at most once
- It is empty when every requested value already matched or when the invocation only renamed the host
- Target provenance is published only after the registry lookup, so `vps_not_found` still arrives without a target
- An edit that changes nothing is an idempotent no-op: It exits 0, emits `vps-edited` with `updated: []` and does not rewrite `config.toml`
- Exit 64 is reserved for an invocation with no field, rename or clear flag at all
- `ssh-cli vps rename` is not idempotent: `ssh-cli vps rename ghost ghost` exits 66 because the existing-host precondition wins, an identical name for an existing host exits 64 and the error carries `target_resolved`, and repeating a rename after a success exits 66 (the error hint says to check `ssh-cli vps list`)
- Confirm a rename with `ssh-cli vps show <NEW_NAME>`, never by repeating it
- Rename write order is fail-closed: The `active` marker is written first and `config.toml` second
- If the save fails the old marker is restored, and if the marker write fails nothing is renamed
- A crash between the two steps leaves an orphan marker, and `--use-active` then exits 66 instead of acting on the wrong host
- `--dry-run` grew from six to eight operations: `ssh-cli vps edit` and `ssh-cli vps rename` now preview
- The `operation` enum in `dry-run.schema.json` lists all eight
- The `--dry-run` plans of `ssh-cli vps edit`, `ssh-cli vps rename` and `ssh-cli vps remove` echo `target_resolved`, `target_source` (`argv`), `host_resolved` and `host_source` once the lookup succeeds
- `ssh-cli vps edit`, `ssh-cli vps rename` and `ssh-cli vps remove` on a config that does not exist exit 66 and create no directory and no lock file, with or without `--dry-run`
- The config lock is bounded: Contention used to block forever, which for a one-shot agent means no output, no exit, no diagnosis
- It now waits `--lock-wait-ms` (default 5000, accepted range 1 to 300000) and exits 69 with `unavailable`, which is retryable
- A signal during the wait still wins with 130 or 143
- `ssh-cli commands --json` publishes arguments: Each command node now carries `args` with `id`, `long`, `short`, `value_name`, `required`, `repeatable`, `takes_value` and `hidden`, so an agent can discover `--no-key` without running `--help`
- `ssh-cli --help` now gains an `Exit status:` section that lists the exit codes 0, 1, 2, 64, 65, 66, 69, 70, 73, 74, 77, 130, 141 and 143
- All 48 leaf commands carry an `Examples:` section in their `--help`, and `-h` stays short
- Both texts appear only in the long help, and `ssh-cli commands --json` and every JSON envelope are unchanged
- `--disable-sudo` has two forms: the global flag disables `ssh-cli sudo-exec` and `ssh-cli su-exec` for the invocation (alias `--disableSudo`, accepted only on the global flag) and, placed before `ssh-cli vps add` or `ssh-cli vps edit`, also saves `disable_sudo` in the record, while `ssh-cli vps add --disable-sudo` and `ssh-cli vps edit --disable-sudo` save the choice in the host record, and `ssh-cli vps edit --enable-sudo` undoes it
- The lock wait reacts to signals within 100 ms: It waits in 100 ms slices that check the signal, so SIGINT and SIGTERM exit 130 and 143 within one slice (before, up to about 5 s)
- `config.toml.lock` is created with mode 0600, the marker write fsyncs its directory, and the exit 69 hint says to repeat the argv or raise `--lock-wait-ms`
- It no longer mentions the keyring
- Text mode no longer swallows stdout write errors: In every verb a broken pipe now exits 141 and a full disk is an I/O error
- Before, both exited 0. On `ssh-cli exec` with stdout closed the write error wins over the remote command failure
- Wrappers that relied on exit 0 with a closed pipe must handle the failure
- `ssh-cli vps import` validates TLS like `ssh-cli vps edit`: A certificate without a key exits 64
- The `vps-import` success event gains `replaced` (the overwritten names, sorted, always present)
- The dry-run keeps `replaces_existing`
- `ssh-cli vps import` also takes the config lock before it loads the registry, so an import that commits between a peer's load and save no longer discards the peer's host
- `ssh-cli vps import --file` on a missing file exits 66 `file_not_found` as a permanent error, where it used to exit 74 `io` with `retryable: true`, so stop retrying that path
- `ssh-cli vps list` in text mode sizes each column from its widest cell, and the PASSWORD column shows `(not set)` for a key-only host instead of a mask
- `ssh-cli vps show` in text mode aligns all its labels, so a parser that cut text output at fixed widths must split on the first colon instead
- A `ssh-cli tunnel` stopped by SIGINT exits 130 and one stopped by SIGTERM exits 143, and the `tunnel_closed` event carries `reason: "signal"`
- The primary key is resolved in this order: `--secrets-key-file`, then the keyring with `--use-keyring`, then XDG `secrets.key`, then the keyring entry left by an earlier `secrets init --keyring`
- Only `SSH_CLI_SECRETS_KEY` and `SSH_CLI_SECRETS_KEY_FILE` are refused, so a command that loads the primary key exits 64 while either is set, unless `--secrets-key-file` gives the key, and the other `SSH_CLI_*` names are ignored
- Fourteen schemas in `docs/schemas/` were realigned with the output the binary emits, so revalidate any consumer that pinned an older copy
- `--version` provenance: `.commit_hash` now holds `<short hash> <version>`
- Resolution order is env, git, the file, then `unknown`
- Without env and git the file prints its hash as is only when its version is the package version
- When the file names another version, `--version` prints that hash with `-dirty`, until the release refresh step of the [release checklist](RELEASE_CHECKLIST.md)
- `unknown` remains for a missing file or one in the old format
- `build.rs` no longer reruns on every build without `.git`
- BREAKING for library users: `SshCliError::Unavailable` carries an enum. The variant is now `Unavailable { service: UnavailableService }` and the constructor is `SshCliError::unavailable(UnavailableService)`
- `UnavailableService` is `#[non_exhaustive]` with `Keyring` and `ConfigLock`
- Replace string arguments with the enum and add a wildcard arm when matching it
- The wire text is unchanged (`service unavailable: config_lock`), so CLI and JSON consumers are not affected
- BREAKING for release scripts and automation: the nine `scripts/*.sh` became `scripts/*.py`. They need Python 3.9+ and only the standard library
- On Windows run `py -3 scripts/<name>.py`
- Replace `bash scripts/<name>.sh` with `python3 scripts/<name>.py` for `check_all_gates`, `check_advisory_freshness`, `check_cross_targets`, `check_en_identifiers`, `verify_install_resolve`, `generate_sbom`, `dist_multiarch`, `release_attest` and `e2e_real_ssh`
- The helpers `_gatekit.py`, `_e2e_sshd.py` and `_e2e_cases.py` are not entry points
- Script environment variables became flags: `CHECK_TIMEOUT_SECS` is `--timeout-secs` (`check_cross_targets`, and the scripts that call cargo take it too), `TARGETS`, `OUT_DIR` and `PARALLEL_JOBS` are `--targets`, `--out-dir` and `--jobs` (`dist_multiarch`), `REQUIRE_COSIGN` is `--require-cosign` (`release_attest`), `CARGO_TARGET_DIR_INSTALL_GATE` is `--target-dir` (`verify_install_resolve`), and `check_advisory_freshness` takes `--db-root`
- `e2e_real_ssh` takes `--host --port --user --password-file --sudo-password-file --from-grok-config [PATH] --bin --local-sshd`
- The `SSH_CLI_E2E_*` variables and `--config-dir` are gone
- `--from-grok-config` needs Python 3.11+, and `--local-sshd` is Unix-only (on Windows it fails with `local_sshd=requested_but_unusable`)
- For maintainers: `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` are clean again, the five red tests are green, `src/vps/edit/apply_tests.rs` uses `tempfile` instead of a fixed path in `/tmp`, and the audit record of 0.5.6 stays local and unpublished
- The agent skills `skills/ssh-cli-en` and `skills/ssh-cli-pt` now teach the 48 leaf commands, `ssh-cli vps rename`, the auth switch, the SANITIZE step, the raw `sudo` rule, the trust on first use (TOFU) rule and the persistent `--disable-sudo` form, so replace any installed copy made before 0.5.6
- The `test` gate of `scripts/check_all_gates.py` runs `cargo test --locked --all-features --no-fail-fast`, so one red test binary no longer hides the others
- Four new suites, `gaps_v073_config_dir_mode`, `gaps_v073_host_name_charset`, `gaps_v073_terminal_escape` and `gaps_v073_vps_auth_switch`, keep these fixes from returning, and [TESTING](TESTING.md) catalogues every suite on disk
- Additional walk-through: [COOKBOOK](COOKBOOK.md) documents the rename recipe, including why it costs no credential

### Since 0.5.5
- BREAKING: a lone positional no longer designates a host (GAP-SSH-EXEC-ARGC-001, CWE-441), `ssh-cli exec`, `ssh-cli sudo-exec` and `ssh-cli su-exec` used to read the target from the count of positionals, so `ssh-cli exec prod --step uptime` parsed `prod` as the command and ran it on whichever host `ssh-cli connect` had last marked
- Same argv, different machine, no diagnostic
- One positional is now a usage error (exit 64)
- BREAKING: `ssh-cli health-check` requires a target too. A nameless `ssh-cli health-check` exits 64 instead of silently probing the active marker
- Reach the marker with `--use-active`: `ssh-cli health-check --use-active` and `ssh-cli exec --use-active <COMMAND>` are the only ways to inherit what `ssh-cli connect` wrote
- With no marker on disk they exit 66
- The split is stable across the whole CLI: 64 means no target was designated, 66 means the designated target does not exist
- Three legal forms, and nothing else: a name (`ssh-cli exec prod uptime`), a fleet selector (`--all`, `--hosts`, `--tags`), or the explicit `--use-active` opt-in
- Wrappers that relied on the implicit form must pick one
- `scp` and `sftp` follow the same rule: Transfers name their host in argv
- `--src`/`--dest` slots and positionals may not be mixed so that a leftover word silently becomes a hostname
- The result of a transfer, of `ssh-cli exec` and its elevated forms and of `ssh-cli health-check` on one host carries `target_resolved` and `target_source` (`argv` | `active_marker`), and `exec` adds `active_fallback`, and the error envelope carries the three once the host was resolved, absent, never empty, when the failure predates resolution
- `host_resolved` and `host_source` are read aliases of the first two, written from the same value
- Bind new consumers to the canonical `target_*` spelling
- `ssh-cli doctor` reports `local.active_vps`
- BREAKING for library users: `ssh_cli::telemetry` is now `ssh_cli::tracing_setup`, with no deprecated alias, and the module never emitted telemetry

### Since 0.5.4
- BREAKING: partial multi-host failure now exits `1` (was `65`). Any wrapper that branched on `65` to mean "some hosts failed" must be updated
- `65` is `EX_DATAERR`, which claims the input was malformed
- A batch where three of ten hosts were unreachable had perfectly valid input, so the old code lied about the cause (G-ERR-R02)
- Check the batch envelope's per-host results, not just the process exit
- BREAKING: a non-loopback `ssh-cli tunnel --bind` now requires `--i-accept-network-exposure`. Any script passing `--bind 0.0.0.0` or a LAN address fails until the acknowledgement is added
- Before this, the flag silently published the forwarded remote service to the whole local network (G-TUN-R13)
- Under `--reverse` the same flag guards the server's bind address instead, because that is the exposed end in that direction
- `ssh-cli tunnel` gained three modes: The default local forward is unchanged, so existing invocations keep working
  - `--reverse` (G-TUN-R01) asks the server to listen and deliver connections back to your local port, the callback-webhook and inverted-bastion case that previously forced operators out of this CLI and into system `ssh`
  - `REMOTE_PORT` may be `0`, letting the server allocate and report the port
  - `--socks5` (G-TUN-R02) serves a local SOCKS5 proxy (RFC 1928 no-auth + CONNECT) choosing a destination per connection, so `REMOTE_HOST`/`REMOTE_PORT` are omitted
  - Replace N `ssh-cli tunnel` processes aimed at N hosts behind one bastion with one invocation: the handshake is paid once
  - `--remote-socket <PATH>` (G-TUN-R03) forwards to a remote Unix socket over `direct-streamlocal@openssh.com`, reaching container-daemon, PostgreSQL and systemd sockets that never listen on TCP
  - The path must be absolute or exit 64
- New `tunnel_closed` event: `ssh-cli tunnel --json` now emits it on shutdown with `reason`, `forwards_served` and `capacity_waits`
- Add it to any parser that treated `tunnel_listening` as the only tunnel event
- It is the only way to distinguish a clean deadline from a saturated semaphore, since both exit 0, while since 0.5.7 a lost connection and a listener failure exit 74
- Eight payload-shaping flags are now global: `--select` (alias `--fields`), `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only`, `--truncate-content`, `--max-output-bytes`
- They apply before serialization, so replacing an external JSON post-filter with these flags stops the oversized envelope from ever being written
- No existing behaviour changes when they are omitted
- `--no-input` and `--dry-run` are global: `--dry-run` is honoured only by `ssh-cli vps remove`, `ssh-cli vps import`, `ssh-cli vps edit`, `ssh-cli vps rename`, `ssh-cli sftp rm`, `ssh-cli sftp rmdir`, `ssh-cli secrets init` and `ssh-cli secrets reencrypt`
- Anywhere else it is refused with exit 64 rather than accepted and ignored
- Security fixes: upgrade for these alone: A1 truncates the server-sent pre-auth SSH banner on character boundaries rather than byte indices, the 512-character log cap already existed (G-SSH-14)
- What was broken is that slicing by byte index panics whenever the cut lands inside a multi-byte character, and the release profile sets `panic = "abort"`, so there is no unwind: the process dies and takes a whole multi-host fan-out with it, A2 creates ACME/mTLS private keys at `0600` instead of tightening the mode after the file already exists, A3 masks server-sent modes to plain `rwx` triples so setuid, setgid and sticky cannot ride a download onto a local file
- See `SECURITY.md` for the mechanism of each
- `ssh-cli schema dry-run` and `ssh-cli schema tunnel-closed` now emit their documents with exit 0 (previously exit 64), so schema discovery covers the full catalogue

### Since 0.5.3
- G1: SFTP upload no longer truncates destination to zero bytes, prefer 0.5.3+ for all SFTP
- Verify with destination `sha256sum`
- G2 / G14: Verbosity is graduated (`-v` info / `-vv` debug / `-vvv` trace) and always crate-scoped (`warn,ssh_cli=…`)
- Bare global debug removed (no password leak via russh)
- Ambient `RUST_LOG` still ignored
- G3: SFTP SETSTAT sends `atime`+`mtime` together (no epoch atime)
- G4: SFTP `set_metadata` Result is fail-closed (mutating SETSTAT is not best-effort)
- G5 / G17: Multi-file SCP/SFTP cancel fills cancelled remainder
- `results.len() == input.len()`
- G6: Signal/cancel tests that touch global state (`CANCEL_FLAG`) use `serial_test` isolation so the suite is deterministic (not agent runtime)
- G7: Official real-SSH E2E covers SFTP checksum matrix + recursive tree (E17/E18)
- Full matrix E01–E21
- G8: `ssh-cli exec --json` single-step emits exactly one JSON object (no dual events on the success path)
- G9: SCP download propagates `sync_data` failure before atomic rename
- G10: Release gate includes `cargo fmt --check`
- G11: Baseline suite is green without re-run lottery
- Re-running until pass is not a gate strategy
- G12 / G19: Permission bits masked with named `SFTP_PERM_MASK` (`0o7777`) on the outbound upload path
- Since 0.5.4 the inbound download path masks with `SFTP_PERM_MASK_UNTRUSTED` (`0o0777`) instead, because that mode comes from the server, see A3 above
- G13 / G15: No circular tests that assert FIXED text in the local audit record
- Acceptance requires destination effect proof (checksum)
- The audit record is maintainer-local (gitignored / cargo-excluded) and not a published contract
- G16: English identifiers and channel errors on the SCP client path (`client_real_scp.rs`)
- G18: SFTP download local `set_permissions` failures are surfaced

### Since 0.3.4 (core SSH automation parity)
- Install crypto graph is pinned so `cargo install --locked` succeeds (GAP-014)
- Auth accepts private keys through `--key` / `key_path` (GAP-002)
- `max_chars` semantics split into `max_command_chars` and `max_output_chars` (GAP-004)
- `ssh-cli sudo-exec` packs commands with secure `sh -c` (GAP-005)
- `ssh-cli su-exec` consumes stored `su` password (GAP-003)
- Config writes are atomic with flock and mode 0600 (GAP-007)
- Host keys use TOFU known_hosts (GAP-008)
- `ssh-cli tunnel` requires `--timeout-ms` (GAP-010)
- Schema version for new records was 2 at that time (historical, current wire is schema v3)
- License is dual MIT OR Apache-2.0

### Since 0.3.5
- Atomic `ssh-cli vps export`, stronger remote abort (TERM+KILL)
- Optional AEAD path matured
- Doctor reports `secrets_at_rest`
- Auto JSON when stdout is not a TTY

### Since 0.3.6
- Default at-rest encryption of secrets in `config.toml` (ChaCha20-Poly1305)
- Auto-creates XDG `secrets.key` (0o600) on first secret write
- CLI `ssh-cli secrets status`, `ssh-cli secrets init` and `ssh-cli secrets reencrypt` (never prints the primary key)
- Opt-out for tests only: `--allow-plaintext-secrets` (CLI-only, no env store)
- Doctor fields: `secrets_key_file`, `secrets_plaintext_opt_out`

### Since 0.3.7
- Agent I/O polish: global `--output-format` on VPS CRUD, `ssh-cli health-check --json`, JSON error envelope, `--quiet` silences human success
- Tunnel `--timeout-ms` covers SSH connect + loop
- SCP validates local file before connect
- `ssh-cli vps remove` clears orphan `active`
- `ssh-cli su-exec --password-stdin`
- Clap conflicts for password/*_stdin
- Remote non-zero exit maps to process exit `1` with `remote_exit_code` in JSON error envelope
- Long secrets always mask as the fixed mask (no 12+4 prefix leak)
- sudo/su password on channel stdin, not remote argv

### Since 0.3.8
- russh upgraded to 0.62.2 (security floor ≥0.60.3)
- Tunnel human banners stay off agent stdout (JSON/non-TTY/quiet)
- No active VPS returns sysexits 66 (`EX_NOINPUT`) via typed error
- `cargo deny`: `yanked=deny`, empty ignore list
- `multiple-versions=warn` for transitive duplicates
- Version string reports `-dirty` when the working tree is dirty
- Full residual suite `tests/gaps_v038_integration.rs`

### Since 0.4.1 (historical)
- AUD-POST patch: empty secrets never become `sshcli-enc` blobs on redacted export (EXP-001)
- Tunnel post-bind deadline exits 0 (TUN-002)
- `ssh-cli tunnel`/`ssh-cli health-check` auth flag parity with exec/scp (CLI-005/006)
- SCP JSON includes `event: "scp-transfer"` (IO-009)
- Additive only: no breaking CLI changes
- SCP wire fix (0.4.0): crates.io 0.3.9 advertised SCP but the protocol was broken
- Upgrade to 0.4.0+ (prefer product line 0.5.7) before relying on `scp`
- SCP is regular files only (no `-r`)
- Directory trees use `sftp --recursive`
- Use `--timeout` for large files, it counts once for the connection and again for each file
- Success JSON via `--json` / `--output-format json` (`docs/schemas/scp-transfer.schema.json`, and `sftp-transfer.schema.json` for SFTP)
- SCP download writes `{path}.ssh-cli.partial` then atomic rename
- Mode/times applied on the partial before rename
- SCP upload streams in 32 KiB chunks (no full-file `fs::read` into RAM)
- Preserve mtime/mode bi-directional (remote `scp -tp` / `-fp`, parse `T` + `C` mode)
- SCP flag parity with exec: `--timeout`, `--password-stdin`, `--key`, `--key-passphrase` / `--key-passphrase-stdin`, `--json`
- `scp --json` failures emit JSON error envelope on stderr (`exit_code`, `message`), parity with tunnel (IO-007b)
- `ssh-cli tunnel --json` emits one stdout object `event: "tunnel_listening"` after local bind (`docs/schemas/tunnel-listening.schema.json`)
- Still requires `--timeout-ms`
- Default tracing level is error (not info)
- `-v` enables debug
- Ambient `RUST_LOG` is ignored: JSON/tunnel stderr stays clean by default
- Empty or missing password on key-only VPS serializes as JSON `null` (not the mask string)
- Non-empty still masks as the fixed mask
- Human text show prints "(not set)" for an empty field, in English and in pt-BR, because the label is not translated
- `ssh-cli health-check` accepts `--timeout <ms>` override (aligned with exec)
- Product-line docs of that era aligned to 0.4.1
- Suites `tests/gaps_v039_integration.rs` + `tests/gaps_v040_integration.rs` + `tests/gaps_v041_integration.rs`
- Official e2e E01–E14 (E10–E14 cover SCP)

### Since 0.4.2 (historical, additive)
- Tunnel ephemeral local port 0: after bind, JSON/banner report the OS-assigned port (never 0 post-bind) (TUN-003)
- Formal `ssh-cli vps export --json` envelope (`event: "vps-export"`) matured
- Empty secrets stay `""` on redacted export
- Official e2e E15 (tunnel port 0) + E16 (symlink)
- Suite `tests/gaps_v042_integration.rs`


## Step-by-Step Migration
### Upgrade the binary

```bash
cargo install ssh-cli --locked --force
ssh-cli --version
```

### Validate inventory and secrets mode

```bash
ssh-cli secrets status --json
ssh-cli vps doctor --json
ssh-cli vps list --json
```

### Upgrade from 0.5.6 to 0.5.7
- Step 1: install with `cargo install ssh-cli --locked --force` and confirm that `ssh-cli --version` starts with `ssh-cli 0.5.7`
- Step 2: look for commands that depend on `sh` on hosts whose login shell is another one, and write `sh -c '...'` in them
- Step 3: update wrappers that repeat a command after a timeout, so they obey `retryable` and check the server when `remote_process_may_be_running` is `true`, and never repeat a command that started
- Step 4: update wrappers that read a fleet with `--step`, because a host whose step zero exits 127 no longer runs the remaining steps
- Step 5: read `stdout_base64` and `stderr_base64` when they are present and you need the exact bytes
- Step 6: library users remove the calls to the marker functions of `ssh_cli::ssh::packing` and set the new struct fields
- Step 7: an RSA key that the registry accepted and the connection refused now works, so test it with `ssh-cli health-check <NAME>`
- Step 8: when a tool keeps `secrets.key` as a link, put the file itself there before the next `ssh-cli secrets init --force`
- Step 9: generate the shell completions again with `ssh-cli completions <SHELL>`, and refresh any copy you keep of a document of `ssh-cli schema`
- The registry keeps its format, so `config.toml` and `secrets.key` stay as they are, but a registry that stores `--tls-ca` no longer opens in 0.5.6, as the [Rollback](#rollback) section explains

### Upgrade from 0.5.5 to 0.5.6
- Step 1: install with `cargo install ssh-cli --locked --force` and confirm that `ssh-cli --version` starts with `ssh-cli 0.5.6`
- Step 2: read the three new `ssh-cli doctor` fields

```bash
ssh-cli doctor --json --select local.invalid_host_names
ssh-cli doctor --json --select local.config_dir_exposed
ssh-cli doctor --json --select local.config_dir_permissions
```

- Step 3: rename every legacy host listed in `invalid_host_names` to a strict name with `ssh-cli vps rename 'old name' new-name`, because an export of a legacy host restores only after the rename
- Step 4: when `config_dir_exposed` is `true`, tighten the folder yourself on Unix (for example `chmod 700` on the folder), because the CLI never changes the mode of a directory it does not own by default
- Step 5: update wrappers that wait for `vps-edited` after `ssh-cli vps edit --name`, so they accept `vps-renamed`
- Step 6: update wrappers that depend on the old refusals, because `--key` on a password host and `--password` on a key host now succeed, two auth flags in one `vps edit` exit 2, and a host name outside `[A-Za-z0-9._-]` exits 64
- Step 7: update wrappers that parse text mode, because control and bidi characters now appear as `\u{1b}`-style escapes while JSON is unchanged
- Step 8: replace `bash scripts/<name>.sh` with `python3 scripts/<name>.py` in release scripts, and use `py -3 scripts/<name>.py` on Windows
- Step 9: library users call `VpsName::try_new` for host names, drop `Money` and `rust_decimal`, and match `SshCliError::Unavailable { service }` with a wildcard arm
- Step 10: replace installed copies of the agent skills, then check the result with `ssh-cli vps list --json` and `ssh-cli schema vps-edit`

### If you still have plaintext secrets on disk
- On first save with 0.3.6+, a `secrets.key` is auto-created and new writes encrypt
- To re-cipher an existing plaintext inventory:

```bash
ssh-cli secrets init   # only when the profile has no key yet
ssh-cli secrets reencrypt
```

- `ssh-cli secrets init` alone leaves the old secrets in clear text, so run the second command too and confirm that `ssh-cli secrets status` says `encrypted`
- Backup `config.toml` and `secrets.key` offline
- Losing the key makes encrypted blobs unreadable

### Switch a host from password to key

```bash
ssh-cli vps edit prod --key ~/.ssh/id_ed25519
printf '%s' '...' | ssh-cli vps edit prod --password-stdin
```

- Since 0.5.6 each call switches the method directly and clears the old secrets
- Before, the first one exited 64 and the detour went through `--use-agent`

### Re-check elevation secrets (prefer stdin)

```bash
printf '%s' '...' | ssh-cli vps edit prod --sudo-password-stdin
ssh-cli sudo-exec prod "id"
ssh-cli su-exec prod "id"
```

### Update agent wrappers
- Pass `--timeout-ms` for tunnels
- On `ssh-cli tunnel --json`, wait for `event == "tunnel_listening"` before using the local port
- TUN-002: after `tunnel_listening`, post-bind one-shot deadline exits 0 (do not treat 74 as failure if bind already signaled)
- Pre-bind timeout remains 74
- EXP-001: on redacted `ssh-cli vps export`, do not expect or parse `sshcli-enc:` for empty secrets, empties serialize as `""`
- IO-009: parse SCP success with `docs/schemas/scp-transfer.schema.json` including required `event: "scp-transfer"`
- CLI-005: `ssh-cli tunnel` accepts `--password-stdin`, `--key`, `--key-passphrase` / `--key-passphrase-stdin`
- CLI-006: `ssh-cli health-check` accepts `--password-stdin`, `--key`, `--key-passphrase` / `--key-passphrase-stdin`
- If you came from 0.4.0: redacted export could show fake empty-password ciphertext
- Tunnel could emit `ok:true` and still exit 74, upgrade wrappers and the binary to 0.5.3
- On SCP/tunnel `--json` failure, parse the error envelope on stderr, which is the last line that parses as a JSON object, because log lines at error level can come before it
- Treat SCP as regular files only
- Do not send directory trees
- Prefer 0.5.3+ for SFTP
- Re-verify uploads with destination checksum after upgrade (G1)
- Re-test transfers after leaving 0.3.9 (that release SCP was not trustworthy)
- Treat `--maxChars` as input limit, not output limit
- Prefer `--password-stdin` for secrets
- Password on argv warns on stderr (0.5.2+)
- `ssh-cli vps add --timeout` with a value under 1000 ms warns on stderr (unit is milliseconds, not seconds), while `ssh-cli vps edit --timeout` accepts it silently
- Empty remote command fails with technical message `empty command` (any locale)
- Handle host-key mismatch errors before forcing replace
- Expect encrypted `config.toml` values prefixed with `sshcli-enc:v2:`, because every new write is `v2` and `v1` blobs are still read
- Expect default tracing error
- Use `-v`/`-vv`/`-vvv` when debugging (ambient `RUST_LOG` is ignored)
- Do not parse stderr as success JSON
- Parse single-host `ssh-cli exec --json` as one object (G8)
- ACME `invalidContact` / permanent validation → exit 64 (do not retry as 74) (G-E2E-01)
- First `ssh-cli vps add` with auto-key: one JSON document `event: "vps-added"` with field `secrets_key_auto_created` (G-E2E-04)
- Prefer root `ssh-cli schema` / `ssh-cli doctor` for agent discovery (G-E2E-02/03)
- Register agent-only hosts with `ssh-cli vps add --use-agent` / `--agent-socket` (G-E2E-19)
- Redacted export clears secrets instead of masking them: `password` is `""`, and `sudo_password`, `su_password` and `key_passphrase` are `null`
- The fixed mask appears only in `ssh-cli vps list` and `ssh-cli vps show`, where a key-only host shows `password` as `null` (G-E2E-10)
- clap feature `env` removed: no `#[arg(env=…)]` product config (G-E2E-08)
- Version stamp appends `-dirty` when the working tree is dirty even with `.commit_hash` (G-E2E-06)
- Treat empty password in list/show JSON as `null` for key-only hosts
- May pass `ssh-cli health-check --timeout <ms>` when host default timeout is too long or short
- Expect process exit `1` (with `remote_exit_code` in JSON envelope) when the remote command fails
- Expect no active VPS as exit 66
- Missing SCP file as exit 66 with `file not found: <path>`
- Expect tunnel banners only in human/TTY paths, not on agent JSON stdout
- Secrets control is CLI/XDG only (`--allow-plaintext-secrets`, `--secrets-key-file`, `--use-keyring`, XDG `secrets.key`)
- No environment variable is used as a key, and `SSH_CLI_SECRETS_KEY` or `SSH_CLI_SECRETS_KEY_FILE` makes a command that loads the primary key exit 64, unless `--secrets-key-file` gives the key
- Do assume auto JSON non-TTY applies to `ssh-cli vps export`, the body is JSON on any non-TTY stdout, and TOML needs `--output-format text`


## JSON Schema Changes
- Historical (0.3.4 era): new host records wrote `schema_version` 2 with the field set of that release
- Current (0.5.3): new writes use schema v3 and English TOML keys
- Loads dual-read legacy Portuguese key aliases
- Agent event schemas live under `docs/schemas/` (see [schemas/README.md](schemas/README.md))

### 0.5.7 — before and after
- `ssh-cli exec`, `ssh-cli sudo-exec` and `ssh-cli su-exec` with `--json`: before, bytes that are not UTF-8 were lost. After, `stdout_base64` and `stderr_base64` carry them, only when there was a loss
- Error envelope: before, a timeout always said `retryable: true`. After, `retryable` is `false` for every command that started, and `remote_process_may_be_running` appears as `true` when the end of the remote process was not confirmed
- Fleet item: before, no sign of a process left behind. After, `remote_process_may_be_running` appears as `true` in the item of that host
- Remote command ended by a signal: before, a success with `exit_code: null`. After, `exit_code` is 128 plus the signal number or 255, the CLI exits 1 and a fleet shows `ok: false`
- Fleet item with cut output: before, no sign. After, `truncated_stdout` or `truncated_stderr` appears as `true`
- Fleet item of a host that failed: before, only the `error` text. After, `error_code` and `retryable` come with it
- `sftp-transfer`: before, nothing said what a tree left out. After, `skipped` is always there, with 0 when nothing was left out
- `tunnel_closed`: before, a connection that never reached its destination looked like a good one. After, `forwards_failed` counts it, and it is part of `forwards_served` too
- `vps-list`, `vps-show` and `vps-export`: before, no CA of your own. After, `tls_ca` carries the path of its file, only when it is set
- `tunnel_closed` of a connection that died: before, exit 0. After, `reason` is `session_closed` with `ok: false` and exit 74
- `updated` of `vps-edited`: before, 19 names. After, 20, because `tls_ca` joined them
- `ssh-cli tls acme issue --json`: before, only the DNS record to create. After, `next_command` brings the `ssh-cli tls acme complete` call to run next
- Except for `skipped`, `forwards_failed` and `next_command`, which are always there, the new fields are absent when they do not apply, so a consumer that ignores unknown fields keeps working

### 0.5.6 — before and after
- `ssh-cli schema` catalog: before, 22 documents. After, 25, because `vps-edit.schema.json`, `vps-rename.schema.json` and `vps-import.schema.json` joined
- `ssh-cli vps doctor --json`, object `local`: before, no directory fields. After, three fields, shown here as measured on a fresh config directory

```json
{"local":{"config_dir_exposed":false,"config_dir_permissions":"0700","invalid_host_names":[]}}
```

- `--dry-run` plans of `ssh-cli vps edit`, `ssh-cli vps rename` and `ssh-cli vps remove`: before, no target echo. After, the four target fields, shown here for `ssh-cli vps remove` without its `config_path` field

```json
{"ok":true,"event":"dry-run","operation":"vps-remove","name":"h1","dry_run":true,"executed":false,"target_resolved":"h1","target_source":"argv","host_resolved":"h1","host_source":"argv"}
```

- `ssh-cli vps edit --json`: before, no `updated` list and no schema. After, `updated` is always present and `vps-edit.schema.json` types it
- The 19 names `updated` can hold are `host`, `port`, `user`, `password`, `key_path`, `key_passphrase`, `use_agent`, `agent_socket`, `timeout_ms`, `max_command_chars`, `max_output_chars`, `sudo_password`, `su_password`, `disable_sudo`, `tls`, `tls_sni`, `tls_client_cert`, `tls_client_key` and `tags`
- `ssh-cli vps edit h1 --agent-socket S` on a password host, as measured

```json
{"ok":true,"event":"vps-edited","name":"h1","target_resolved":"h1","target_source":"argv","host_resolved":"h1","host_source":"argv","updated":["use_agent","password","agent_socket"]}
```

- `ssh-cli vps rename` and `ssh-cli vps edit --name`: both emit `vps-renamed` with `name`, `previous_name`, `active_rewritten`, `updated`, `target_resolved` and `target_source`, and `vps-rename.schema.json` types it
- `ssh-cli vps import --json`: before, no list of overwritten hosts. After, `replaced` is a sorted array, always present, and `vps-import.schema.json` types it

```json
{"ok":true,"event":"vps-import","imported":1,"replaced":["h1"]}
```

- `ssh-cli vps export`: before, the body carried no agent fields. After, each host carries `use_agent` and `agent_socket`, and `vps-export.schema.json` declares both
- `ssh-cli vps export -o FILE --json`: before, `vps-export.schema.json` required `schema_version` and `hosts`, so a validator rejected the summary that `-o` prints. After, `oneOf` accepts exactly one of two shapes, the body (`schema_version` and `hosts`) or the summary (`path` and `format`), as measured

```json
{"ok":true,"event":"vps-export","format":"json","include_secrets":false,"path":"rel.json"}
```

- `error-envelope` on stderr: the shape is unchanged, and a strict-name refusal arrives with exit 64 and `error_code` `invalid_argument`, such as `invalid VPS name 'bad;x'` on `ssh-cli vps rename` and `ssh-cli vps edit --name`, while `ssh-cli vps add` leaves the quoted name out of the message
- Two auth flags in one `vps edit` exit 2 with the clap usage text and no JSON envelope, because the refusal happens at parse time
- JSON never escapes control or bidi characters beyond what `serde_json` does, because JSON is for machines

### After 0.3.4+ host fields
- `timeout_ms`
- `max_command_chars`
- `max_output_chars`
- `key_path`
- `key_passphrase` (masked)
- `disable_sudo`
- `schema_version` 2 (historical writes only, current wire is schema v3)

### At-rest secrets (0.3.6 era, still current)
- Password/sudo/su/passphrase fields may store `sshcli-enc:v2:…` blobs, and legacy `sshcli-enc:v1:…` blobs are still read
- Prefer CLI flags: `--allow-plaintext-secrets`, `--secrets-key-file`, `--use-keyring`
- Primary-key sources: CLI `--secrets-key-file` / `--use-keyring`, or XDG `secrets.key`
- `SSH_CLI_SECRETS_KEY` and `SSH_CLI_SECRETS_KEY_FILE` are never used as a key, and a command that loads the primary key exits 64 with `are not supported` while either is set, unless `--secrets-key-file` gives the key
- That covers `ssh-cli doctor`, `ssh-cli secrets status` and `ssh-cli secrets reencrypt`, and `ssh-cli vps list`, `ssh-cli vps show`, `ssh-cli vps export`, `ssh-cli vps edit` and `ssh-cli exec` when the registry holds a secret
- It also covers `ssh-cli vps add` and `ssh-cli vps edit` when they write a secret
- Commands that touch no secret exit 0 with the variable set: `ssh-cli vps path`, `ssh-cli locale show`, `ssh-cli schema` and `ssh-cli commands`

### Masking (0.4.0)
- Empty password → JSON `null`
- Non-empty → the masked string
- Human text show still prints "(not set)" for an empty password

### Transfer / tunnel events (0.4.0 / 0.4.1+)
- SCP success JSON includes required `event: "scp-transfer"` (IO-009)
- Tunnel still emits `event: "tunnel_listening"` after bind
- SCP success: `docs/schemas/scp-transfer.schema.json`
- Tunnel listening: `docs/schemas/tunnel-listening.schema.json`
- Failures in JSON mode: `docs/schemas/error-envelope.schema.json` on stderr


## Compatibility Notes
- Existing TOML hosts load and migrate field defaults on read/save paths
- Legacy alias `--maxChars` maps to command input limit
- Prefer `--max-command-chars` and `--max-output-chars`, because `--max-chars` is itself only a legacy alias of the command limit
- Default timeout is 60000 ms for agent automation
- Always-trust host key behavior is gone in release builds
- Default encryption is on
- Plaintext requires explicit CLI opt-out `--allow-plaintext-secrets` only (no environment variable is used as a key)
- Default tracing is error
- INFO prose is not expected on agent stderr
- SCP remains file-only by design in 0.4.0+ (still true in 0.5.7, not a temporary limitation)
- SFTP integrity requires 0.5.3+ (G1)
- Do not rely on pre-0.5.3 SFTP upload without destination checksum proof
- Existing `config.toml` files keep loading in 0.5.7, and a stored host name with spaces, accents, control or bidi characters is accepted, listed by `ssh-cli doctor` and repairable with `ssh-cli vps rename`
- A legacy record with control characters in a tag, `host` or `user` still exits 65, because only the host NAME is tolerant
- A legacy name does not log a warning on load, so `ssh-cli doctor` is the place that lists it
- Parsers that matched raw bytes of text mode output must expect `\u{1b}`-style escapes, while JSON keeps every character raw
- Error bodies stay in English by design
- Remote `ssh-cli exec` stdout and stderr are not escaped by design, and they are converted to UTF-8 text, so read `stdout_base64` and `stderr_base64` when they are present and you need the exact bytes
- The project follows Semantic Versioning 2.0.0 on a 0.x line, so a release may carry BREAKING changes, and 0.5.4, 0.5.5, 0.5.6 and 0.5.7 each list some
- A deprecation is recorded in the `Deprecated` section of the CHANGELOG entry of the release that introduces it, and the 0.5.6 and 0.5.7 entries have none
- The repository sets no minimum number of minor releases for a deprecated API, and the 0.5.5 rename of `ssh_cli::telemetry` shipped without an alias
- Exit codes and JSON schemas are not frozen across 0.5.x releases, because 0.5.4 moved the partial multi-host failure from exit 65 to exit 1, 0.5.6 added three schemas and 0.5.7 added optional fields, so read the BREAKING lines before every upgrade
- The global `--select` reduces the `ssh-cli doctor` object, while `--filter` and `--count-only` do nothing there and are named in `agent_shape.ignored`
- Windows and macOS are only type-checked by the `cross-targets` gate, and the `0700` mode and the `getuid` check were never executed there


## Rollback
- Reinstall a previous version with an exact version pin if required
- Keep a redacted export via `ssh-cli vps export` before major experiments
- A redacted export restores the host skeleton only, so also keep `config.toml` and `secrets.key` offline
- If rolling back below 0.3.6, encrypted blobs need the matching primary-key or a plaintext re-export while still on 0.3.6+
- If rolling back to 0.3.9, do not expect working SCP wire (upgrade again to 0.4.0+ for transfers)
- If rolling back below 0.5.3, do not trust SFTP upload integrity without external checksum (G1)
- Going back from 0.5.7 to 0.5.6 starts with 0.5.7 still installed, because only it can do the steps below
- Finish a key rotation that was cut: when `secrets.key.next` exists, run `ssh-cli secrets init --force` and check that the file is gone, because 0.5.6 does not read it and it can be the only key that opens the registry
- With the key in the OS keyring there is no such file to see, so after a cut rotation repeat `ssh-cli secrets init --force --keyring` until it succeeds
- Run `ssh-cli vps edit <NAME> --no-tls-ca` on each host with `--tls-ca`, because 0.5.6 exits 65 on that field and opens no host. In 0.5.6 a server signed by your own CA is refused over TLS
- When `config.toml` is a link, put the real file in the place of the link, because the first save of 0.5.6 replaces the link with a regular file and the real one keeps the old content
- Finish a pending certificate with `ssh-cli tls acme complete`, because 0.5.6 does not read the private key that 0.5.7 saved for that order
- Then copy `config.toml` and `secrets.key` to a safe place, and run `cargo install ssh-cli --version 0.5.6 --locked --force`
- In 0.5.6 pass the absolute path in `--config-dir` when the key is in the OS keyring, because 0.5.7 stores it under the absolute path and 0.5.6 looks for the path as you typed it
- Do not rotate the key in 0.5.6: a `secrets init --force` that fails or is killed in the middle can lose every stored password there
- 0.5.6 says `retryable: true` after a timeout and does not end the remote process, so a wrapper that obeys `retryable` can run a command twice there
- 0.5.6 wraps every command in `sh -c`, does not log in with an RSA key, and does not know `stdout_base64`, `stderr_base64`, `remote_process_may_be_running`, `remote_refused` or `not_attempted`
- 0.5.6 brings back the security defects fixed in 0.5.7, listed in the `Security` part of the [CHANGELOG](../CHANGELOG.md)
- Rolling back from 0.5.6 to 0.5.5 keeps `schema_version` 3 in `config.toml`, but no test covers that rollback, so keep a redacted export first
- 0.5.5 has no `ssh-cli vps rename`, no clear flags and no `--lock-wait-ms`, and it exits 64 when you switch the auth method of a host
- Wrappers written for 0.5.6 find no `vps-renamed`, no `updated` and no `local.config_dir_exposed` on 0.5.5
- A host created with a strict 0.5.6 name loads on older versions, and a legacy name repaired with `ssh-cli vps rename` stays repaired


## Wire format: schema v3: introduced in 0.5.3, current through 0.5.7
- Current `schema_version` for new writes is 3 (not 2)
- New writes use English TOML keys: `name`, `port`, `username`, `password`, `added_at`, …
- Loads still accept legacy Portuguese keys (`nome`, `porta`, `usuario`, `senha`, `adicionado_em`), dual-read EN serialize / PT load aliases
- `added_at` is optional on import (defaults to now when missing)
- `ssh-cli vps export` body follows the resolved format: the agent envelope (`event: "vps-export"`) on any non-TTY stdout, even into a `.toml` filename
- `--output-format text` is the only route to a TOML body
- Auto JSON non-TTY applies to export like everywhere else
- `ssh-cli vps import` accepts TOML (EN + PT aliases) or JSON `vps-export` envelopes
- `--allow-incomplete` for redacted/skeleton hosts
- When stdout is not a terminal, `--include-secrets` requires `-o`/`--output` or `--i-understand-secrets-on-stdout`, and on a terminal it prints the secrets on the screen. A JSON body carries the passwords in clear text, even with `-o x.toml`, and only the TOML of `--output-format text` keeps them encrypted when the registry is
- Secrets control is CLI/XDG only: `--allow-plaintext-secrets`, `--secrets-key-file`, `--use-keyring`, or XDG `secrets.key` (no environment variable is used as a key)
- Preferred term for the at-rest key is primary-key
- Legacy keyring entries labeled master-key are still readable
- `ssh-cli secrets init --json` → `event: "secrets-init"`
- `ssh-cli secrets reencrypt --json` → `event: "secrets-reencrypt"`
- First secret write may set `secrets_key_auto_created: true` on the same success JSON (one document)
- CRUD success JSON events when JSON is effective: `vps-added`, `vps-edited`, `vps-renamed`, `vps-removed`, `vps-connected`, `vps-import`
- Tunnel `--bind` defaults to `127.0.0.1` (loopback)
- Exit 65 covers `TomlDe` / bad import data
- Exit 77 is auth/host-key/permission
- Missing SCP file is exit 66 with `file not found: <path>`
- Graduated verbosity `-v`/`-vv`/`-vvv` (info/debug/trace), always crate-scoped (G2/G14)
- SFTP upload integrity fixed (G1)
- SETSTAT atime+mtime (G3)
- Fail-closed `set_metadata` (G4)
- Perm mask (G12)
- Batch cancel cardinality (G5/G17)
- Explicit Target Designation (0.5.5): the single-host `ssh-cli exec`/`ssh-cli sudo-exec`/`ssh-cli su-exec` envelope gained `target_resolved` and `target_source`, bind new consumers to those
- `host_resolved`/`host_source` are read aliases written from the same value, never an independent source of truth
- `active_fallback` is the boolean shortcut for `target_source == "active_marker"`, so a shell pipeline can branch without knowing how the enum is spelled
- The provenance trio is absent, never empty, on the error envelope when the failure predates target resolution: absence says no host was chosen, while `""` would assert one was chosen and is nameless
- A lone positional on the exec family is now a usage error (exit 64)
- Reach the marker `ssh-cli connect` wrote with the explicit `--use-active <COMMAND>`, which exits 66 when no marker exists
- With a fleet selector `scp-batch` and `sftp-batch` carry `target_source: "selector"`, and `exec-batch` and `health-check-batch` carry no `target_source`
- Transfers never read the marker, so they report `argv` or `selector` only
- `ssh-cli doctor` reports `local.active_vps`, so the marker is auditable without reading the file behind the CLI's back
- Suites: `tests/gaps_v042_integration.rs` + `tests/gaps_v051_integration.rs` + `tests/gaps_v057_sftp.rs` + `tests/gaps_v058_e2e_residual.rs`
- Target designation under `tests/gaps_v065_exec_target_designation.rs` and `tests/gaps_v066_transfer_target_designation.rs`
- Packaging reach under `tests/gaps_v067_packaging_reach.rs`
- Official e2e E01–E21
- Product line: 0.5.7


## See Also
- [HOW_TO_USE.md](HOW_TO_USE.md): end-user command surface
- [AGENTS.md](AGENTS.md): agent contracts and exit routing
- [COOKBOOK.md](COOKBOOK.md): copy-paste recipes
- [schemas/README.md](schemas/README.md): JSON schema index
- [TESTING.md](TESTING.md): test suites and gate battery
- [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md): release gates
- [CROSS_PLATFORM.md](CROSS_PLATFORM.md): target matrix and config directory modes
- [../CHANGELOG.md](../CHANGELOG.md): full release notes


## Release Notes
### 0.5.7 — Windows servers and real abort release
- `ssh-cli exec` sends the command as written, so the login shell of the server runs it and a Windows server no longer receives `sh -c`
- A timeout, Ctrl+C, SIGTERM or SIGHUP ends the remote process, and the error says so when that could not be confirmed
- Bytes that are not UTF-8 come back in `stdout_base64` and `stderr_base64`
- A fleet stops the steps of a host whose step zero exits 127
- Windows and macOS servers were not executed in this release

### 0.5.6 — edit and rename release
- `ssh-cli vps rename <NAME> <NEW_NAME>` and `ssh-cli vps edit <NAME> --name <NEW>` rename natively, so the export/edit/import detour is no longer needed
- The detour was never equivalent, because `ssh-cli vps export` redacts secrets and an import of that skeleton had to be re-filled by hand
- The export also carried no `use_agent`/`agent_socket`, so a host authenticated by agent came back unauthenticated
- Every credential stays readable under the new name: the record seals with an unbound context, so the associated data carries no host name and the rename has nothing to re-seal
- Eight clear flags remove a field instead of overwriting it
- `--dry-run` now covers eight operations
- The config lock waits a bounded `--lock-wait-ms` before exiting 69 instead of hanging forever

### 0.5.5 — target-designation security release
- Fixes GAP-SSH-EXEC-ARGC-001: `ssh-cli exec`/`ssh-cli sudo-exec`/`ssh-cli su-exec` decided the target host by positional count
- So `ssh-cli exec <HOST> --step <CMD>` executed the host name as a remote binary on whatever host `ssh-cli connect` last selected
- BREAKING: a lone positional is now a usage error
- Reach the active marker with the new `--use-active <COMMAND>`
- The single-host envelope gained `target_resolved` and `target_source`, so bind new consumers to those
- `host_resolved` and `host_source` are the 0.5.5 read aliases
- The envelope also gained `active_fallback`, and `ssh-cli doctor` now reports `local.active_vps`

### 0.5.4 — security and agent-native release
- Fixes a remote pre-auth DoS in the SSH banner path (A1)
- Stops server-sent setuid bits landing on downloaded files (A3)
- Closes the world-readable window on ACME/mTLS private keys (A2)
- Adds payload-shaping flags applied before serialization: `--select`, `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only`, `--truncate-content`, `--max-output-bytes`
- BREAKING: partial multi-host failure now exits 1 (was 65)
- BREAKING: a non-loopback `--bind` requires `--i-accept-network-exposure`
- New `tunnel_closed` event
