# Cross Platform


> Escape OS-specific SSH glue with one portable Rust binary.

- Read this document in [Portuguese (pt-BR)](CROSS_PLATFORM.pt-BR.md)
- Product line: 0.5.7


## The Pain You Already Know
- Node daemon wrappers differ by host package manager and runtime version
- Shell-only SSH scripts leak secrets into history and process lists
- Path conventions diverge between Linux, macOS, and Windows config homes
- Agents need one command surface that dies after each run everywhere


## Support Matrix
### Targets
- Six of the eight target triples below are named by `Cross.toml`, `scripts/dist_multiarch.py` or `scripts/check_cross_targets.py`, `x86_64-unknown-linux-gnu` is the host build and `aarch64-apple-darwin` is listed only to say that nothing covers it
- A row claims only what a script in this repository covers
- Re-check the type-check rows with `python3 scripts/check_cross_targets.py`

| Target triple | Platform | Status | Covered by | Release binary size |
| --- | --- | --- | --- | --- |
| `x86_64-unknown-linux-gnu` | Linux x86_64 gnu | Supported, primary target | Host build, full test suite and `scripts/check_all_gates.py` | 9048976 bytes |
| `x86_64-unknown-linux-musl` | Linux x86_64 musl | Supported (cross build) | `Cross.toml` image and `scripts/dist_multiarch.py`, plus `--features musl-allocator` when needed | Not measured |
| `aarch64-unknown-linux-musl` | Linux arm64 musl | Supported (cross build) | `Cross.toml` image and `scripts/dist_multiarch.py` | Not measured |
| `aarch64-unknown-linux-gnu` | Linux arm64 gnu | Supported (cross build) | `Cross.toml` image and `scripts/dist_multiarch.py` | Not measured |
| `x86_64-pc-windows-msvc` | Windows x86_64 | Supported (type-checked) | Gate `cross-targets` with `--no-default-features` | Not measured |
| `aarch64-pc-windows-msvc` | Windows arm64 | Supported (type-checked) | Gate `cross-targets` with `--no-default-features` | Not measured |
| `x86_64-apple-darwin` | macOS Intel | Supported (type-checked) | Gate `cross-targets` with `--no-default-features` | Not measured |
| `aarch64-apple-darwin` | macOS Apple Silicon | Not covered by any gate | Nothing in this repository builds or checks it | Not measured |

- Binary size: the 9048976 bytes were measured with `stat` on the installed binary of an intermediate 0.5.6 build of the primary target, built with the size-minimised `release` profile, with sha256 `a4c2079731cbbd8dc4a0d212baa87e904d5d507ff458f6726de96599cd728536`
- The measurement is valid only for this host and this build
- Nothing in this tree builds the other seven targets, so their sizes are not measured and none is claimed
- Type-checked means `cargo check` passes, and the Windows and macOS binaries were never executed by these gates
- The `--no-default-features` build leaves out the `ssh-real` and `tls` features, so it type-checks without `russh`, `rustls` and `aws-lc-sys`, the crate that compiles C and would need a cross C toolchain
- No native Windows or macOS run is recorded by these gates

### Environments

| Environment | Status | Notes |
| --- | --- | --- |
| WSL1 / WSL2 | Supported | Detected via `WSL_DISTRO_NAME`, `WSL_INTEROP` or `/proc/version`, so treat it as Linux |
| Containers | Supported | Mount the config dir or pass `--config-dir`, and `doctor` reports `local.runtime.is_container` |
| Termux (Android) | Best-effort | Detected via `TERMUX_VERSION` or `TERMUX_APK_RELEASE` as `local.runtime.is_termux`, and no gate builds an Android target |
| WASM / WASI | Not shipped | `russh` needs real sockets, so it is not a product target |
| Browser automation | N/A | No Chrome/chromedriver discovery, because this is an SSH-only product |


## Two Systems in Every Call
### Machine where the CLI runs
- The support matrix above speaks only about this machine, never about the server being accessed
- The check for other systems uses `--no-default-features`, so it does not cover the real SSH client, which sits behind the `ssh-real` feature
- Windows and macOS: NOT VALIDATED, because the CLI never ran on either

### Behavior by system of that machine
- Only the Linux column belongs to a system where the CLI ran, and the other two were read in the code: NOT VALIDATED

| Behavior | Linux | macOS | Windows |
| --- | --- | --- | --- |
| `config.toml` that is a link of your own | A save writes to the file it points to, keeps the link and locks both folders | Same code as Linux | No link is followed, and a save puts a regular file in its place |
| `secrets.key` that is a link | `secrets init --force` exits 64 | Same code as Linux | Same code as Linux |
| Mode of what the CLI writes in the profile | `0600` for a file and `0700` for a folder | Same code as Linux | No mode exists, so the profile ACL decides |
| `--key` file that the group or others can access | Exit 64 | Same code as Linux | Not checked |
| Mode of a transferred file | Sent in an upload and applied in a download | Same code as Linux | `scp upload` announces `0644`, `sftp upload` sends none and a download ignores the received one |
| Download or export over a hard link to a profile file | Exit 64 | Same code as Linux | Not detected |
| Ctrl+C | Exit 130 | Same code as Linux | Same code as Linux |
| SIGTERM | Exit 143 | Same code as Linux | The signal does not exist |
| Closed terminal (SIGHUP) | Exit 129 after ending the remote command, and `nohup` protects the call | Not handled: the CLI ends at once and the remote command keeps running | The signal does not exist, and the code does nothing for a closed console |
| SSH agent | Unix socket given in `--agent-socket` or stored in the host | Same code as Linux | Named pipe, `\\.\pipe\openssh-ssh-agent` when none is given |
| OS keyring | Secret Service | Keychain | Credential Manager |
| Local FIFO as the destination of a download | Exit 64 | Same code as Linux | A folder there holds no FIFO |
| Upload of a local file in `/proc` or `/sys` | `scp upload` exits 64 for `/proc`, `sftp upload` sends it, and both exit 74 for `/sys` | Those folders do not exist | Those folders do not exist |
| `durable` of an `scp download` | `true` when the folder was flushed to disk | Same code as Linux | Always `false` |

- The BSDs take the macOS column, with Secret Service as the keyring
- SIGHUP is handled only where `/proc/self/status` tells that the call did not start with that signal ignored, so a Linux without `/proc` takes the macOS column in that row
- The process list made with `ps`, the Unix socket of `--remote-socket`, and a FIFO or a `/proc` file on the other side depend on the server and not on this machine

### Server being accessed
- The CLI reads the identification the server sends when the SSH session opens, and separates OpenSSH for Windows, any other OpenSSH and any other server
- Only the prefix `SSH-2.0-OpenSSH_for_Windows` marks a Windows server, so a different SSH server on Windows gets the Unix rules
- `exec` sends the command text as written on every server, and the shell of the server interprets it
- `sudo-exec` and `su-exec` are refused on a Windows server with exit 64, before the elevation password is sent, and in a fleet only that host fails
- `--description` is not sent to a Windows server, because `#` is not a comment in `cmd`
- On any other server that comment goes on a line of its own before the command, so the line numbers in shell errors go up by 1
- `scp` puts the path on a Windows server between double quotes, and refuses a path with straight or curly double quotes, `%`, `$`, a backtick, `*`, `?`, `[` or control characters, so use `sftp` for it
- The local name of a file downloaded from a Windows server comes from the text after the last `/` or `\`
- A download from a Windows server ignores the received mode, over `scp` and `sftp`, and keeps the mode of the existing local file or the system default
- An upload to a Windows server still sends the mode, and the server only turns the read-only attribute on or off, so a read-only local file is expected to become read-only there
- The exit 127 guard of `--step` does not protect on a Windows server, where a command that does not exist returns 1
- `scp` recognizes a missing remote file only from an English message, on any server
- No Windows rule above ran on a real Windows server, at most against a simulated server that sends the Windows identification, and no macOS server was accessed

### End of the remote command
- On timeout, SIGHUP, SIGINT or SIGTERM the CLI ends the remote command with TERM and then KILL, with up to 2 seconds for each, and a known process still alive gets one last KILL with 2 more seconds
- After a timeout the answer can therefore come up to 6 seconds past the deadline of that command
- A command that obeys TERM on a server under normal load answers in tenths of a second after the deadline
- When only a process detached with `setsid` is left, the warning comes at once and the rest of that time is not spent
- The text that arrives after the deadline, while the CLI ends the command, is discarded
- The text the command had already produced is not lost: it goes to stdout like a normal result, with `exit_code` `null`, and the error comes after it
- In that result `truncated_stdout` and `truncated_stderr` are `true` unless the server had already reported the end of the output, as for a command that closes its own output and keeps running
- In a fleet the interrupted host carries that partial output in its own result
- The connection with authentication has its own deadline equal to `--timeout`, and the command and each `--step` get another full one
- A connection with no answer from the server for about 60 seconds is closed with any `--timeout`, while a command that only prints nothing is not affected, because the server still answers
- So the worst case for the outer process, for each host, is `--timeout` × (1 + number of commands) + 6 seconds
- SIGHUP, SIGINT and SIGTERM start this right away, without waiting for the deadline, and exit 129, 130 and 143, and a call started with `nohup` ignores SIGHUP
- That holds for SIGHUP only on Linux: on macOS and the BSDs a closed terminal ends the CLI at once, without ending the remote command, and a temporary file can remain
- These signals also take effect right away during the connection and the authentication, when there is no remote command to end yet
- A session that drops before the exit code arrives is exit 74 with `error_code` `channel_failed`, `retryable: false` and `remote_process_may_be_running: true`
- On a Unix server that identifies itself as OpenSSH the CLI opens other channels of the same connection, lists the processes of the remote command with `ps`, and sends TERM and KILL to them by number
- For `sudo-exec` and `su-exec` it sends those signals with the same elevation, with the password on channel stdin, so the abort reaches the elevated processes
- When that elevation fails the CLI does not try the password again, and the error carries `remote_process_may_be_running: true`
- A refused password is tried only once per command, even when the deadline expires during the refusal, because the abort sends it again only after the server accepted it
- It can still count as two failures in `sudo-exec`, because `sudo` asks again and finds the end of the input, and as more when a helper program of the login becomes root without a session of its own or the `ps` of the server does not show the real user
- When `sudo` asks for a password and the marker of `sudo-exec` arrives only after the deadline or a stop signal, the password is not sent and the command does not run, but `sudo` counts one failed login on the account, even with the right password, so raise `--timeout` before you repeat it, while `su-exec` counts none
- With `--step` each step sends the password again, so a wrong one counts once per step
- On that server the end is confirmed only when the channel closed and one more listing of the whole server shows no process of the command, so a process created during the abort is ended too
- A command that ends on its own before the first signal counts as ended, what it left in the background is not checked, and the error has `retryable: false`, because a repetition would run it twice
- When the server does not list its processes in time, lists only a part of them or shows none of the command, the error carries `remote_process_may_be_running: true` even if the command already ended, because there is no proof, and on a very loaded server or a slow network the 6 seconds of the abort can end before the last KILL and leave an elevated command alive, so check the server before you repeat it
- A server that shows some processes of the command and hides the others can still make the CLI report an end that did not happen
- On any other server the CLI sends only the SSH signals, and a channel that closes after them never confirms the end, so a timeout always carries `remote_process_may_be_running: true`, unless the command ended by itself before the first signal
- Without that confirmation the error carries `remote_process_may_be_running: true` and `retryable: false`, and text mode prints a warning
- A command that started and was cut by the deadline or a signal always has `retryable: false`, even with a confirmed end, because part of its work may be done
- After a signal on one host the envelope has `error_code` `cancelled`, and a confirmed end prints no error, only the partial output if there is any
- A fleet stopped by a signal prints the batch instead, with the warning on each host whose end was not confirmed
- A second signal, SIGINT or SIGTERM, sends KILL and returns right away on one host and within about 2 seconds in a fleet: the text already received is kept, the error carries `remote_process_may_be_running: true` and the remote process can still be alive
- The abort does not reach a forced command that ignores the requested one, for example with `ForceCommand`, and the process lookup runs that forced command again
- `sudo-exec` and `su-exec` send the password only after a marker that the server prints before `sudo` or `su`, so a forced command that ignores the requested one does not receive it, and the call exits 74, with `remote_refused` when that command ends or with `ssh_timeout` when it waits for its input until the deadline
- A forced command that records its input and passes the requested command on without a terminal still receives the password
- With a forced command, exit 0 of `exec`, or of `sudo-exec` with no password, does not prove that the requested command ran, because the code is the one of the forced command
- A forced command that accepts only a text that starts with `sudo` or `su` refuses `sudo-exec` and `su-exec` with a password, because an `echo` comes first
- A forced command that runs the requested one inside a terminal, as `script` and other session recorders do, does not work with `sudo-exec` and `su-exec` with a password: the marker comes back with another line ending, so the password is not sent, on purpose, because the terminal would repeat it in the output
- That call exits 74, with `ssh_timeout` at the deadline when `sudo` or `su` asks for the password, or with `remote_refused` right away when `sudo` does not ask for one, and then the command has already run, so remove the stored password with `vps edit <NAME> --clear-sudo-password`
- Without a `ps` that accepts `-A` and `-o` on the server only the SSH signals are sent, so the error always carries the warning, unless the command ended by itself before the first signal
- A server that is not OpenSSH gives the same answer, and a Dropbear server ends a single process, so children of a compound command can survive
- In a plain `exec` with a passwordless `sudo` inside, as in `exec host 'sudo x'`, TERM reaches `x` through `sudo` itself, but if `x` ignores TERM it can survive, with the warning, so prefer `sudo-exec`
- The abort also ends a process with a process group of its own in the same session, as in `exec host 'cd /x && timeout 100 y'`
- In a plain `exec` a process that you moved to another session, with `setsid` for example, stays alive on purpose, and the error carries the warning, unless it had already lost its parent, as with `setsid -f`
- In `sudo-exec` and `su-exec` the abort also reaches such a process while it still descends from the command
- A process of the same session that lost its parent and has a group of its own is also left alive, and the error carries the warning
- A process that moved to a session of its own and lost its parent before a listing saw it can also escape, without the warning, and so does one that lost its parent and has a group of its own where the `ps` of the server does not show the session, as on macOS

### Elevation and transfers on the server
- `sudo-exec` puts `exec </dev/null; ` before the command when it sends a password, so the command never reads it, and a `sudoers` rule with the exact text of the command must include that prefix, and also the comment line when you pass `--description`
- When `sudo` asks no password, `log_input` in `sudoers` can record in the log of the server the one the CLI sent, so remove the stored one with `vps edit <NAME> --clear-sudo-password`
- `su-exec` puts `cat >/dev/null; ` before the command to empty its input, so the command does not read the password, but the login files of root, such as `.bashrc`, run before that and can still read it
- `sudo-rs`, BusyBox, the `su` of shadow, csh and fish on the server: NOT VALIDATED, because no command of this release ran on them
- A device that never sends an exit code gives `exit_status_missing`, with exit 74 and `retryable: false`
- `sftp upload` of a new file needs a server that accepts a rename, and a folder that refuses it gets the direct write, which can leave half of the file after an interruption
- `scp` always writes straight to the final name, and an upload to a FIFO there stays blocked until the deadline
- After that deadline the `scp` of the server can still be waiting on the FIFO, and the error does not say so, so check the server before you repeat it
- `sftp` refuses with exit 64 a FIFO or a device on the server, and an `sftp` server that stops answering ends in `ssh_timeout`, because `--timeout` also limits the opening of the session
- Two `scp` uploads to the same file at the same time can both succeed with the content mixed, so send under another name and then run `exec` with `mv -f`
- Each transfer or command uses one channel, so `--scp-file-concurrency` must not pass the `MaxSessions` of the server


## Crypto / transport (G-TLS)
- Same crypto stack on every supported OS: SSH-2 via `russh` 0.67 on plain TCP with the `aws-lc-rs` backend
- RSA keys work from a file and from an agent, with 2048 bits or more and SHA-512 or SHA-256 signatures, and SHA-1 is refused
- The optional SSH-over-TLS path, where TLS is Transport Layer Security, covers mutual TLS (mTLS) and the Automatic Certificate Management Environment (ACME), and uses `rustls` with the `aws_lc_rs` provider only
- SSH-over-TLS trusts the public CAs built into the binary and not the certificate store of the system, on every OS, and `--tls-ca <PATH>` replaces them with your own CA for that host
- `Cargo.toml` asks for `rustls` 0.23.25, and `ssh-cli tls provider` prints the security floor as `min_rustls` 0.23.18
- Building from source needs a C compiler on every OS, because `aws-lc-sys` 0.47 compiles the AWS-LC C and assembly sources
- On Windows x86 and x86_64 that build also needs NASM, unless `AWS_LC_SYS_PREBUILT_NASM=1` selects the prebuilt objects shipped inside `aws-lc-sys`
- A move to a pure-Rust crypto backend was tried in 0.5.6 and reverted, because crates.io had no pure-Rust backend for the `russh` 0.65 of that release or for `instant-acme` 0.8
- Forbidden stacks: OpenSSL, `native-tls`, `libssh2-sys` and `ring`
- Host keys: trust on first use (TOFU) file under the platform config dir (`directories`, and XDG Base Directory or XDG on Linux)
- SSH channel compression is `none` only (no zlib) on all platforms
- Release gates for this policy are local scripts: `cargo deny` and `scripts/check_advisory_hits.py`


## Linux
- Prefer `cargo install ssh-cli --locked` into `~/.cargo/bin`
- Expect XDG config under `~/.config/ssh-cli/` by default
- The command-line interface (CLI) creates a new config directory with mode `0700` and writes `config.toml` and `secrets.key` with mode `0600`
- Default at-rest encryption stores blobs in `config.toml`
- Keep `secrets.key` offline-backed up, and make a new copy after each `secrets init --force`
- With `--use-keyring` or `secrets init --keyring` the primary key goes to Secret Service over zbus, which needs a session bus, and a store that does not answer exits 69 on a write, and on a read that `secrets.key` cannot serve
- On a machine with no session bus and without those flags, the key is created in `secrets.key` as before
- Give the socket of the SSH agent with `--agent-socket <PATH>`, in the call or in the host record, because the CLI does not read `SSH_AUTH_SOCK`
- When the OS keyring hangs with no answer, a SIGINT, SIGTERM or SIGHUP makes the CLI wait up to 4 seconds for it and leave with the code of the signal and no JSON envelope, and the stored passwords still open


## macOS
- Same cargo install path as Linux
- Clear quarantine with `xattr -d com.apple.quarantine` when Gatekeeper blocks the binary
- Expect config under the macOS application support/project dirs resolved by `directories` 6
- The keyring backend for the primary key is Keychain, selected by `--use-keyring` or by `secrets init --keyring`, and both write to the same profile-scoped entry
- The SSH agent needs `--agent-socket <PATH>`, as on Linux
- Only `x86_64-apple-darwin` is type-checked by a gate, and `aarch64-apple-darwin` is not covered (see the target table)


## Windows
- Install through Rustup and cargo on a supported toolchain (minimum supported Rust version or MSRV 1.89, which `russh` 0.67 requires)
- The keyring backend for the primary key is Credential Manager, reached by the same `--use-keyring` and `secrets init --keyring`
- The SSH agent is reached through a named pipe, `\\.\pipe\openssh-ssh-agent` when `--agent-socket` gives no other
- At process start the binary sets console code page 65001 (UTF-8) and enables `ENABLE_VIRTUAL_TERMINAL_PROCESSING` so ANSI colors work under conhost / PowerShell 5.1
- Use PowerShell completions from `ssh-cli completions powershell`
- A leading `~/` in a key path expands from `HOME` and falls back to `USERPROFILE`, but explicit paths are safer
- Config/project dirs come from `directories`
- Use `ssh-cli vps doctor --json` to see which config directory won (`local.config_path` and `local.layer`)
- The CLI does not refuse a long local path: only `ssh-cli doctor` checks the path of `config.toml`, and it writes a log warning, visible with `-v`, when a component passes 255 bytes
- On Windows the same warning comes when that whole path nears the legacy `MAX_PATH` (260) without the `\\?\` extended prefix, and no command is refused for it
- New VPS registry names are strict ASCII: letters, digits, dot, hyphen and underscore, alphanumeric first, at most 255 bytes
- Windows reserved devices (`CON`, `NUL`, `COM1`, …) are refused too, while reading an older `config.toml` stays lenient
- Windows has no chmod, so the `0700` mode does not exist there and the config directory relies on the profile access control list (ACL)
- `doctor` omits `local.config_dir_permissions` on Windows and reports `local.config_dir_exposed` as `false`
- The CLI does not check there who can read the private key file of `--key`
- The `0700` mode and the `getuid` check were only type-checked for Windows and macOS and never executed there
- Run scripts as `py -3 scripts/<name>.py`, because the `.sh` scripts no longer exist


## Config Directory Modes
- On Unix one single helper creates the config directory, and each new level is born with mode `0700`
- An existing default XDG directory is tightened to `0700` only when it is not a symlink and belongs to the current user
- Any other existing directory, such as a `--config-dir` you created, is never chmodded
- That directory writes a log warning (visible with `-v`) and shows as `local.config_dir_exposed` in `ssh-cli doctor --json`
- Read it with `ssh-cli doctor --json --select local.config_dir_exposed`, because `--select` also reduces the single `doctor` object
- `local.config_dir_permissions` holds the four-digit octal mode, such as `0700`, and is absent off Unix
- `--config-dir something.toml` makes the parent folder the config directory for every file: `secrets.key`, `known_hosts`, `active`, `lang` and the TLS files sit next to `config.toml`
- When that parent does not exist, the CLI creates the parent and never a folder named `something.toml`
- `vps export -o new/deep/e.json` creates the missing folders with mode `0700` and never changes an existing one
- `known_hosts.lock`, `config.toml.lock` and `lang` are born with mode `0600`, with no window before a chmod
- ACME and mTLS private keys are created with mode `0600`


## Text, Names and UTF-8
- Text mode escapes control and bidi characters as `\u{1b}`-style text on every OS: messages, errors, `list`, `show`, `health-check`, `doctor` and batch output
- `sftp ls` and `sftp stat` also escape `\n` and `\t` in remote names
- JSON keeps the original characters because it is for machines, and remote `exec` output is not escaped
- Remote bytes that are not valid UTF-8 become replacement characters in `stdout` and `stderr`, and the exact bytes come in `stdout_base64` and `stderr_base64`
- Text mode has no field for those bytes, so it prints a warning that they were replaced
- New host names accept only ASCII letters, digits, dot, hyphen and underscore on every OS
- A legacy name with spaces, accents or control characters still loads, and `vps rename '<old name>' <new name>` repairs it
- `doctor` lists legacy names that fail the strict charset in `local.invalid_host_names`
- `tls mtls import --name` refuses control, formatting and bidi characters with exit 64, while `serviço-1` is still accepted
- Files and config use UTF-8, and the Windows console is switched to code page 65001 at boot
- Turn colors off with `--no-color` on every OS, because it wins over any terminal detection


## Containers
- Copy the binary into distroless or distro images without Node
- Persist config dir (or pass `--config-dir`) for multi-run host memory (`config.toml`, `known_hosts`, `secrets.key`, `active`)
- Keep one-shot semantics
- Do not wrap the CLI as a long-lived sidecar unless tunnel timeout is set
- Never bake live secrets or `secrets.key` into image layers
- Runtime markers (`/.dockerenv`, `/run/.containerenv`, `KUBERNETES_SERVICE_HOST`, `container=`) surface as `local.runtime.is_container` in `vps doctor --json`


## Runtime diagnostics
- `ssh-cli vps doctor --json` embeds `local.runtime`: `os`, `arch`, `is_wsl`, `is_container`, `is_ci`, `is_termux`, `sandbox` (`flatpak` | `snap` | null)
- A run under Flatpak or Snap logs a warning, visible with `-v`, because the filesystem and the keyring may differ there, and `local.runtime.sandbox` says the same in JSON
- Detection never shells out (`uname` and `systemd-detect-virt` are not used)


## External processes (G-PROC)
- Runtime product code never spawns local children: SSH, Secure Copy Protocol (SCP) and tunnels run in-process through `russh`, so the agent host needs no OpenSSH `ssh`, `scp` or `ssh-keygen`
- Remote elevation packs `sudo`/`su` + `sh -c` on the target host via the SSH channel only, quoted and with passwords on channel stdin
- That elevation is refused when the server identifies itself as OpenSSH for Windows, because this packing needs a Unix server
- That is not local `Command`
- Build-time optional: `git` in `build.rs` for short HEAD
- The hash resolves in the order env, git, `.commit_hash`, `unknown`
- The file holds `<short hash> <version>`, and when that version is not the package's the hash comes out as `<short hash>-dirty`
- `unknown` appears only when there is no env, no git and no valid file
- Explicit `Stdio` null/piped
- No shell
- Test-time optional: `ssh-keygen` fixtures for real OpenSSH keys
- Skip if missing
- Toolchain MSRV 1.89 ≥ 1.77.2 (CVE-2024-24576 BatBadBut)
- Product does not invoke `.bat`/`.cmd`
- Job Objects / process groups for local trees: N/A
- Remote commands reject NUL bytes before exec packing
- Multi-line CR/LF allowed


## Shell Support
- Completions via `clap_complete`: Bash, Zsh, Fish, PowerShell, Elvish (`ssh-cli completions <shell>`)
- Nushell is not in the default `clap_complete::Shell` enum
- Generate via external tooling if needed
- Prefer explicit argv arrays in agent runtimes over shell string eval
- Prefer stdin secret flags over embedding passwords in shell history


## File Paths and XDG
- Resolve the winner with `ssh-cli vps doctor --json` (includes `secrets_*` fields)
- Override with `--config-dir` (the product does not read `SSH_CLI_HOME`)
- Keep `known_hosts`, `active`, and `secrets.key` as sibling files of `config.toml`
- Outside Windows a `config.toml` that is a link of your own stays a link: a save writes to the file it points to, leaves a `config.toml.lock` in that folder too, and exits 74 with nothing changed when that file belongs to another user or cannot be written
- `secrets init --force` exits 64 when `secrets.key` is a link, or when `config.toml` is a link and the folder of the real file has another `secrets.key`
- `secrets.key.next` is the new key of a rotation that was cut and can be the only one that opens the registry, so never delete it, and run `secrets init --force` again to finish the change
- Atomic writes + flock protect concurrent one-shot processes on the same config
- A peer holding `config.toml.lock` makes the CLI wait `--lock-wait-ms` (default 5000) and then exit 69
- No product `.env` runtime store for secrets, language, or config home
- `locale show|set|clear` works on all platforms (XDG / ProjectDirs via `directories`)
- `tls mtls/*` and `tls acme/*` material lives under the platform config dir `tls/` (XDG on Linux)


## Full CLI surface (OS-agnostic)
- Command inventory is identical on every supported OS
- Discover at runtime with `ssh-cli commands` / `ssh-cli schema`

| Surface | Commands |
| --- | --- |
| VPS registry | `ssh-cli vps add` `ssh-cli vps list` `ssh-cli vps remove` `ssh-cli vps rename` `ssh-cli vps edit` `ssh-cli vps show` `ssh-cli vps path` `ssh-cli vps doctor` `ssh-cli vps export` `ssh-cli vps import` |
| Session | `ssh-cli connect` |
| Remote exec | `ssh-cli exec` `ssh-cli sudo-exec` `ssh-cli su-exec` |
| SCP | `ssh-cli scp upload` `ssh-cli scp download` (regular files only) |
| SFTP | `ssh-cli sftp upload` `ssh-cli sftp download` `ssh-cli sftp ls` `ssh-cli sftp mkdir` `ssh-cli sftp rmdir` `ssh-cli sftp rm` `ssh-cli sftp stat` `ssh-cli sftp rename` |
| Network | `ssh-cli tunnel` (local, `--reverse`, `--socks5`, `--remote-socket`) `ssh-cli health-check` |
| Secrets | `ssh-cli secrets status` `ssh-cli secrets init` `ssh-cli secrets reencrypt` |
| Discovery | `ssh-cli completions` `ssh-cli commands` `ssh-cli schema` `ssh-cli doctor` (root alias of `ssh-cli vps doctor`) |
| Locale | `ssh-cli locale show` `ssh-cli locale set` `ssh-cli locale clear` |
| TLS | `ssh-cli tls provider` `ssh-cli tls paths` |
| TLS mTLS | `ssh-cli tls mtls list` `ssh-cli tls mtls import` `ssh-cli tls mtls show` `ssh-cli tls mtls remove` |
| TLS ACME | `ssh-cli tls acme account create` `ssh-cli tls acme account show` `ssh-cli tls acme issue` `ssh-cli tls acme complete` `ssh-cli tls acme status` `ssh-cli tls acme list` |

### Global flags (all platforms)
- Output and logging: `--lang`, `-v`/`-vv`/`-vvv` (crate-scoped G2/G14, ambient `RUST_LOG` ignored), `-q`, `--no-color`, `--output-format`, `--json`
- Payload shaping: `--select` (alias `--fields`), `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only`, `--truncate-content`, `--max-output-bytes`
- Run control: `--no-input`, `--dry-run`, `--lock-wait-ms`, `--timeout`, `--max-concurrency` (fleet fan-out 1..=64), `--fail-fast`, `--scp-file-concurrency`
- Config and secrets: `--config-dir`, `--disable-sudo`, `--replace-host-key`, `--allow-plaintext-secrets`, `--secrets-key-file`, `--use-keyring`
- `--disable-sudo` disables `sudo-exec` and `su-exec` for that one invocation, and its alias `--disableSudo` is accepted before the subcommand and after every subcommand except `vps add` and `vps edit`
- On `vps add` and `vps edit` the same flag saves the choice in the host record whether it comes before or after the subcommand, and `vps edit --enable-sudo` undoes it
- `vps add` and `vps edit` have their own `--disable-sudo`, so clap refuses the alias `--disableSudo` after them with exit 2
- Use product line 0.5.3 as the floor for SSH File Transfer Protocol (SFTP) on every platform (G1 upload integrity)
- Verify destination with checksum
- No product `.env`: XDG / ProjectDirs / `--config-dir` / CLI flags only

### Per-leaf flags (identical on every platform)
- This table is the same list `ssh-cli commands --json` publishes, so a flag that exists here exists everywhere
- The auth set is `--password`, `--password-stdin`, `--key`, `--key-passphrase`, `--key-passphrase-stdin`, `--use-agent` and `--agent-socket`
- The global flags above come with every command, so the table leaves them out

| Command | Arguments | Auth set | Own flags |
| --- | --- | --- | --- |
| `ssh-cli vps add` | none | yes | `--name`, `--host`, `--port`, `--user`, `--timeout`, `--max-command-chars`, `--max-output-chars`, `--max-chars`, `--sudo-password`, `--sudo-password-stdin`, `--su-password`, `--su-password-stdin`, `--disable-sudo`, `--tag`, `--tls`, `--tls-sni`, `--tls-client-cert`, `--tls-client-key`, `--tls-ca`, `--check` |
| `ssh-cli vps list` | none | no | `--tag` |
| `ssh-cli vps remove` | `<NAME>` | no | none |
| `ssh-cli vps rename` | `<NAME> <NEW_NAME>` | no | none |
| `ssh-cli vps edit` | `<NAME>` | yes | `--name`, `--host`, `--port`, `--user`, `--timeout`, `--max-command-chars`, `--max-output-chars`, `--max-chars`, `--sudo-password`, `--sudo-password-stdin`, `--su-password`, `--su-password-stdin`, `--disable-sudo`, `--enable-sudo`, `--tls`, `--no-tls`, `--tls-sni`, `--tls-client-cert`, `--tls-client-key`, `--tls-ca`, `--tag`, `--clear-tags`, `--no-key`, `--no-agent-socket`, `--clear-sudo-password`, `--clear-su-password`, `--no-tls-sni`, `--no-tls-client-cert`, `--no-tls-client-key`, `--no-tls-ca` |
| `ssh-cli vps show` | `<NAME>` | no | none |
| `ssh-cli vps path` | none | no | none |
| `ssh-cli vps doctor` | none | no | `--probe-ssh`, `--hosts` |
| `ssh-cli vps export` | none | no | `--include-secrets`, `--output`, `--i-understand-secrets-on-stdout` |
| `ssh-cli vps import` | none | no | `--file`, `--allow-incomplete` |
| `ssh-cli connect` | `<NAME>` | no | none |
| `ssh-cli exec` | `<VPS> <COMMAND>` | yes | `--all`, `--hosts`, `--tags`, `--use-active`, `--step`, `--timeout`, `--description` |
| `ssh-cli sudo-exec` | `<VPS> <COMMAND>` | yes | `--all`, `--hosts`, `--tags`, `--use-active`, `--step`, `--sudo-password`, `--sudo-password-stdin`, `--timeout`, `--description` |
| `ssh-cli su-exec` | `<VPS> <COMMAND>` | yes | `--all`, `--hosts`, `--tags`, `--use-active`, `--step`, `--su-password`, `--su-password-stdin`, `--timeout`, `--description` |
| `ssh-cli scp upload` | `[VPS] [LOCAL] [REMOTE]...` | yes | `--all`, `--hosts`, `--src`, `--dest`, `--timeout` |
| `ssh-cli scp download` | `[VPS] [REMOTE] [LOCAL]...` | yes | `--all`, `--hosts`, `--src`, `--dest`, `--timeout` |
| `ssh-cli sftp upload` | `[VPS] [LOCAL] [REMOTE]...` | yes | `--all`, `--hosts`, `--src`, `--dest`, `--recursive`, `--timeout` |
| `ssh-cli sftp download` | `[VPS] [REMOTE] [LOCAL]...` | yes | `--all`, `--hosts`, `--src`, `--dest`, `--recursive`, `--timeout` |
| `ssh-cli sftp ls` | `<VPS_NAME> <REMOTE>` | yes | `--timeout` |
| `ssh-cli sftp mkdir` | `<VPS_NAME> <REMOTE>` | yes | `--timeout` |
| `ssh-cli sftp rmdir` | `<VPS_NAME> <REMOTE>` | yes | `--timeout` |
| `ssh-cli sftp rm` | `<VPS_NAME> <REMOTE>` | yes | `--timeout` |
| `ssh-cli sftp stat` | `<VPS_NAME> <REMOTE>` | yes | `--timeout` |
| `ssh-cli sftp rename` | `<VPS_NAME> <FROM> <TO>` | yes | `--timeout` |
| `ssh-cli tunnel` | `<VPS_NAME> <LOCAL_PORT> [REMOTE_HOST] [REMOTE_PORT]` | yes | `--socks5`, `--remote-socket`, `--reverse`, `--timeout-ms`, `--bind`, `--i-accept-network-exposure` |
| `ssh-cli health-check` | `[VPS_NAME]` | yes | `--all`, `--hosts`, `--use-active`, `--timeout` |
| `ssh-cli secrets status` | none | no | none |
| `ssh-cli secrets init` | none | no | `--keyring`, `--force` |
| `ssh-cli secrets reencrypt` | none | no | none |
| `ssh-cli completions` | `<SHELL>` | no | none |
| `ssh-cli commands` | none | no | none |
| `ssh-cli schema` | `[NAME]` | no | none |
| `ssh-cli doctor` | none | no | `--probe-ssh`, `--hosts` |
| `ssh-cli locale show` | none | no | none |
| `ssh-cli locale set` | `<LOCALE>` | no | none |
| `ssh-cli locale clear` | none | no | none |
| `ssh-cli tls provider` | none | no | none |
| `ssh-cli tls paths` | none | no | none |
| `ssh-cli tls mtls list` | none | no | none |
| `ssh-cli tls mtls import` | none | no | `--name`, `--cert`, `--key` |
| `ssh-cli tls mtls show` | `<NAME>` | no | none |
| `ssh-cli tls mtls remove` | `<NAME>` | no | none |
| `ssh-cli tls acme account create` | none | no | `--staging`, `--contact`, `--force` |
| `ssh-cli tls acme account show` | none | no | none |
| `ssh-cli tls acme issue` | none | no | `--domain`, `--staging`, `--print-challenge` |
| `ssh-cli tls acme complete` | none | no | `--domain` |
| `ssh-cli tls acme status` | none | no | `--domain` |
| `ssh-cli tls acme list` | none | no | none |

- These flags are required: `--name`, `--host` and `--user` in `vps add`, `--file` in `vps import`, `--timeout-ms` in `tunnel`, `--name`, `--cert` and `--key` in `tls mtls import`, `--contact` in `tls acme account create`, and `--domain` in `tls acme issue` and `tls acme complete`
- The `--key` of `tls mtls import` is the private key of the certificate, while the one of the auth set is the SSH key
- `--check` in `vps add` runs `health-check` once right after registering the host
- `--max-chars` is the legacy alias of `--max-command-chars`
- `--keyring` in `secrets init` selects the same store as the global `--use-keyring`
- The long spellings `--verbose` and `--quiet` are accepted everywhere their short forms `-v` and `-q` are, and `--help` works on every leaf


## Tunnel mode portability
- All four `tunnel` modes are available on every supported OS: default local forward, `--reverse`, `--socks5` and `--remote-socket`
- `--remote-socket <PATH>` names a Unix socket on the server, not on this machine: locally the CLI only ever speaks TCP and asks the server to reach the socket
- The gate that matters for `--remote-socket` is the server's support for the `direct-streamlocal@openssh.com` extension, detected on the wire rather than guessed from the local platform
- On a server without that extension the mode does not work, whatever the client is
- The mode from a Windows client was not validated against any server
- `--remote-socket` validates only what cannot be valid on any POSIX host: empty path, relative path, or embedded NUL, each exit 64
- Checking local existence would be actively wrong, because the path belongs to a filesystem this machine cannot see
- `--socks5` binds a local TCP listener and speaks RFC 1928 no-auth CONNECT, so it has no platform-specific dependency at all
- `--reverse` asks the server to listen
- Whether the server permits that bind is governed by its `GatewayPorts` and `AllowTcpForwarding`, which are server-side settings and not a client platform trait
- The local `--bind` is parsed as an IP address by clap on every OS, so a typo fails at exit 2 before any SSH handshake
- Any routable bind requires `--i-accept-network-exposure` on every platform
- A reverse tunnel asked for on loopback (`localhost`, `::1` or any 127.0.0.0/8 address) needs no such flag and refuses connections from outside, even when `GatewayPorts yes` makes the server listen on the network
- The remote bind under `--reverse` is compared as text rather than parsed as an IP (RFC 4254 allows names and the empty string), so a typo there is exit 64 from the exposure guard
- Both behaviours are identical on every platform, because neither check consults the host OS
- Note also that `--bind` is accepted and then ignored under `--reverse` on every platform


## SCP portability
- SCP is regular files only on every platform (no recursive directory transfer)
- Use `sftp upload|download --recursive` for directory trees (no symlink follow)
- Failed or in-progress downloads use sibling path ending in `.ssh-cli.partial`, then rename into place (platform-agnostic atomic pattern)
- `kill -9`, a dead network, a second signal or, outside Linux, a closed terminal can leave a file with that suffix on this machine or, after an `sftp upload`, in the folder of the server, so remove it when no transfer is running
- Upload streams in 32 KiB chunks on every OS (avoids full-file RAM load)
- mtime/mode preserve follows OpenSSH-style remote `-p` / `T` line
- When the CLI runs on Unix, the local permission APIs apply the mode received from a Unix server
- When the server identifies itself as OpenSSH for Windows, the received mode is ignored and the local file keeps its previous mode or the system default
- When the CLI runs on Windows, permission bits may not match Unix octal semantics, so do not assume full POSIX ACL fidelity
- `scp upload` of a local file that announces size 0 and has content, as in `/proc` on Linux, exits 64 and leaves the file on the server as it was, while `sftp upload` sends the content
- A file in `/sys` has less content than it announces, so both uploads exit 74 with `retryable: false`, and the file on the server can be left changed, over `scp`, and over `sftp` when it already existed there
- Use product line 0.5.3 as the floor for SFTP on every platform (G1 upload integrity)
- Verify destination with checksum
- Real-SSH matrix E01–E21 (E10–E14 SCP, E17/E18 SFTP checksum/tree, E19/E20 payload shaping, E21 keyring rotation of a live profile) in `scripts/e2e_real_ssh.py` is primarily validated on Linux hosts
- `--local-sshd` is Unix-only, and on Windows the script stops with `FAIL E00: --local-sshd is Unix-only`
- Prefer local `sshd` / throwaway VPS
- Never run auth-failure storms on production hosts (fail2ban bans)


## Performance by Target
- Every call starts, answers and exits on every OS, so no process stays resident between calls
- musl builds may trade allocator characteristics
- Enable `musl-allocator` when needed
- Network round-trip time (RTT) dominates remote operations on every OS


## Agents Validated per Platform
- Linux hosts are the primary validation surface for agent subprocess runs
- macOS and Windows follow the same CLI contract and JSON schemas
- Root discovery aliases work on every OS: `ssh-cli doctor` (alias of `vps doctor`) and `ssh-cli schema` (embedded catalog / one schema body)
- JSON contracts (`scp-transfer` event, `tunnel_listening`, auth flags for tunnel/health) are identical on every OS
- See AGENTS.md and docs/schemas/
- Tunnel `--bind` defaults to `127.0.0.1` (loopback) on every platform
- Override only when intentionally exposing the listener
- Container agents must preserve exit codes and stdout/stderr separation
- Default tracing is error-level so agent stderr stays free of INFO prose unless `-v`/`-vv`/`-vvv` is set (crate-scoped, ambient `RUST_LOG` is ignored)
- Parse machine contracts from stdout only
- Treat stderr tracing as non-contract logs
- JSON error envelopes use stderr when JSON mode is active
- Real SSH E2E helpers live in `scripts/e2e_real_ssh.py` (anti-leak, local only, E01–E21, never production auth-failure storms)
- `ssh-cli --version` stamp (`Cargo` version + git hash + optional `-dirty`) is OS-agnostic
- No product `.env` runtime store: XDG / `--config-dir` / CLI flags only


## Multi-OS local matrix (G-E2E-18)
- Product code: `src/platform/{linux,macos,windows}.rs` modules, where only the Linux behavior is validated by local execution
- The Windows and macOS code only passes a type check
- Local multi-arch binaries via `scripts/dist_multiarch.py` (flags `--targets`, `--out-dir`, `--jobs`, `py -3` on Windows, and `Cross.toml`) when `cross` or a local cross linker and sysroot are installed
- Every gate is a local script run by hand, and maintainers validate on Linux primarily
- Check path length / agent socket notes on macOS and Windows before tagging a release


## Release Notes
- Only the 0.5.7 and 0.5.6 entries describe the current behavior, the older entries are history
### 0.5.7 — accessed server
- The rules that depend on the accessed server are in the section "Two Systems in Every Call"
- What depends on the machine where the CLI runs is in the table "Behavior by system of that machine"
- `exec` no longer wraps the command in `sh -c`, which a Windows server does not have
- Recognizing an OpenSSH for Windows server changes elevation, `--description`, `scp` paths, download modes and local file names
- Windows and macOS were not validated, neither as the machine where the CLI runs nor as the accessed server
### 0.5.6 — keyring and contract
- The keyring backend compiles a real store on all three systems: Keychain on macOS, Credential Manager on Windows and Secret Service over zbus on the other unix targets
- An unavailable store exits 69 on every platform instead of answering success, so a machine without a session bus reports the truth
- The minimum Rust version is 1.89 on all three targets, which russh 0.65 requires
- The installed Linux x86_64 release binary measures 9048976 bytes with sha256 `a4c2079731cbbd8dc4a0d212baa87e904d5d507ff458f6726de96599cd728536`
- macOS and Windows remain type-checked only, because the battery runs on Linux
### 0.5.6 — audit closure
- The TLS root store drops the distrusted `emSign ECC Root CA - G3` chain, and `scripts/check_advisory_hits.py` fails the battery when an advisory reaches the lockfile
- Single-record payloads accept `--select` and `--truncate-content`, and a reduced bare array reports its count on stderr
- No platform-specific change: the same three targets build and pass the same gates
- The pure-Rust crypto migration was reverted, so the TLS provider stays `aws_lc_rs` and a source build still needs a C compiler
### 0.5.6 — edit and rename
- `vps rename <NAME> <NEW_NAME>` and `vps edit <NAME> --name <NEW>` change a host name natively, with the credentials untouched
- The record seals each secret without associated data, so it stays readable under the new name
- Every save re-seals with a fresh nonce, which is normal and never touches the plaintext
- This replaces the export/edit/import detour, which silently dropped agent authentication because the export carried no agent fields
- Eight clear flags remove a field instead of overwriting it
- `--dry-run` covers both verbs
- The config lock waits a bounded `--lock-wait-ms` and then exits 69 instead of hanging
- `commands --json` publishes every argument
- Text mode escapes control, formatting and bidi characters on every OS, and JSON keeps them raw
- A new host name accepts only ASCII letters, digits, dot, hyphen and underscore, and an older `config.toml` with other names still loads
- A config directory the CLI creates is born `0700`, and an existing one is tightened only when it is the default XDG directory
- `--config-dir something.toml` makes the parent folder the config directory for every file

### 0.5.5 — target-designation security release
- Fixes GAP-SSH-EXEC-ARGC-001: `exec`/`sudo-exec`/`su-exec` decided the target host by positional count
- So `exec <HOST> --step <CMD>` executed the host name as a remote binary on whatever host `connect` last selected
- BREAKING: a lone positional is now a usage error
- Reach the active marker with the new `--use-active <COMMAND>`
- The single-host envelope gained `target_resolved` and `target_source`, so bind new consumers to those
- `host_resolved` and `host_source` are the 0.5.5 read aliases
- The envelope also gained `active_fallback`, and `doctor` now reports `local.active_vps`

### 0.5.4 — security and agent-native release
- Fixes a remote pre-auth denial of service (DoS) in the SSH banner path (A1)
- Stops server-sent setuid bits landing on downloaded files (A3)
- Closes the world-readable window on ACME/mTLS private keys (A2)
- Adds payload-shaping flags applied before serialization: `--select`, `--filter`, `--limit`, `--sort`, `--dedupe-by`, `--count-only`, `--truncate-content`, `--max-output-bytes`
- BREAKING: partial multi-host failure now exits 1 (was 65)
- BREAKING: a non-loopback `--bind` requires `--i-accept-network-exposure`
- New `tunnel_closed` event
