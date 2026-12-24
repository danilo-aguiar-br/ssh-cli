// SPDX-License-Identifier: MIT OR Apache-2.0
//! One-to-one regression for the AUD-E2E gaps closed in 0.4.2.
//! (TUN-003, IO-010, UX-001, REL-007, ENV-001, DOC-042, SCP-024, REL-008).

use assert_cmd::Command;
use predicates::prelude::*;
use serial_test::serial;
use std::path::PathBuf;
use tempfile::TempDir;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Reads every `.rs` under a subsystem directory as one string.
///
/// Source gates pinned to a hand-picked file list go green when the code they
/// guard simply moves to a sibling module; reading the directory asserts the
/// contract instead of the layout.
fn read_subsystem(dir_rel: &str) -> String {
    let dir = root().join(dir_rel);
    let mut out = String::new();
    let entries = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("read dir {dir_rel}: {e}"));
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "rs") {
            out.push_str(&std::fs::read_to_string(&path).expect("read module"));
            out.push('\n');
        }
    }
    assert!(
        !out.is_empty(),
        "{dir_rel} produced no sources — the walk is broken, not the product"
    );
    out
}

fn cmd(tmp: &TempDir) -> Command {
    let llvm_profile_file = std::env::var_os("LLVM_PROFILE_FILE");
    let mut c = Command::new(env!("CARGO_BIN_EXE_ssh-cli"));
    c.env_clear();
    c.env("PATH", std::env::var_os("PATH").unwrap_or_default());
    if let Some(value) = llvm_profile_file {
        c.env("LLVM_PROFILE_FILE", value);
    }
    c.env("HOME", tmp.path());
    c.env("XDG_CONFIG_HOME", tmp.path());
    c.arg("--config-dir").arg(tmp.path());
    c
}

// --- version / packaging ---

#[test]
fn gap_version_042() {
    let v = env!("CARGO_PKG_VERSION");
    // Suite closed at 0.4.2; product line advanced to 0.5.0 (EN/API rename + force-init fix).
    assert!(
        v == "0.5.0" || v.starts_with("0.5.") || v == "0.4.2",
        "Cargo.toml product line must be 0.5.x (got {v})"
    );
}

#[test]
#[serial]
fn gap_version_cli_reports_042() {
    let tmp = TempDir::new().unwrap();
    cmd(&tmp)
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains(env!("CARGO_PKG_VERSION")));
}

// --- TUN-003 ---

#[test]
fn gap_tun_003_source_local_addr() {
    // G-QA-R01: this used to `read_to_string("src/tunnel.rs")` and assert the text
    // contained `local_addr()` and `effective_port`. That passes when the strings
    // appear in a comment, keeps passing after the behaviour is deleted, and — as
    // the 0.5.4 module split proved — fails for the one reason that is not a
    // regression: the code moved to a sibling file. It now drives the real accept
    // loop with an injected client and reads the port the product published.
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");

    rt.block_on(async {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;

        // No `reset_flags_for_tests` here: that helper is `#[cfg(test)]` and so
        // exists only inside the library's own test binary. It is also unnecessary —
        // the cancel flags are process-wide, and this integration binary contains no
        // other test that sets them, which is exactly the isolation the unit-test
        // side has to buy with `#[serial]`.
        let stats = Arc::new(ssh_cli::tunnel::TunnelStats::default());
        let bound = Arc::new(AtomicBool::new(false));

        let handle = tokio::spawn({
            let stats = Arc::clone(&stats);
            let bound = Arc::clone(&bound);
            async move {
                let client: Box<dyn ssh_cli::ssh::client::SshClientTrait> =
                    Box::new(tunnel_stub::Stub);
                // Port 0: the OS assigns, so the published value can only be right
                // if the product actually read it back after bind.
                ssh_cli::tunnel::run_tunnel_with_client_stats(
                    ssh_cli::tunnel::ServeContext {
                        vps_name: "stub-vps".to_string(),
                        local_port: 0,
                        timeout_ms: 60_000,
                        json: false,
                        bind_addr: "127.0.0.1".to_string(),
                        bound_flag: Some(bound),
                        stats: Some(stats),
                    },
                    "localhost",
                    5432,
                    client,
                )
                .await
            }
        });

        let mut attempts = 0;
        while !bound.load(Ordering::Acquire) && attempts < 200 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            attempts += 1;
        }
        assert!(
            bound.load(Ordering::Acquire),
            "tunnel must publish the bound flag after listening"
        );
        let port = stats.effective_port.load(Ordering::Acquire);
        assert_ne!(
            port, 0,
            "TUN-003: the OS-assigned port must reach the event, not the requested 0"
        );

        handle.abort();
        let _ = handle.await;
    });
}

/// Minimal `SshClientTrait` implementation for the accept-loop test above.
mod tunnel_stub {
    use ssh_cli::errors::SshCliError;
    use ssh_cli::ssh::client::{
        ConnectionConfig, ExecutionOutput, SshClientTrait, TransferResult, TunnelChannel,
    };
    use std::path::Path;

    pub struct Stub;

    #[async_trait::async_trait]
    impl SshClientTrait for Stub {
        async fn connect(_cfg: ConnectionConfig) -> Result<Box<Self>, SshCliError> {
            Ok(Box::new(Stub))
        }
        async fn run_command(
            &mut self,
            _cmd: &str,
            _max: usize,
            _stdin: Option<Vec<u8>>,
        ) -> Result<ExecutionOutput, SshCliError> {
            unreachable!("the bind path never runs a command")
        }
        async fn upload(&self, _l: &Path, _r: &Path) -> Result<TransferResult, SshCliError> {
            unreachable!("the bind path never transfers")
        }
        async fn download(&self, _r: &Path, _l: &Path) -> Result<TransferResult, SshCliError> {
            unreachable!("the bind path never transfers")
        }
        async fn open_tunnel_channel(
            &self,
            _h: &str,
            _p: u16,
            _o: &str,
            _po: u16,
        ) -> Result<Box<dyn TunnelChannel>, SshCliError> {
            Err(SshCliError::channel_msg("stub"))
        }
        async fn disconnect(&self) -> Result<(), SshCliError> {
            Ok(())
        }
    }
}

#[test]
fn gap_tun_003_schema_min_1() {
    let schema =
        std::fs::read_to_string(root().join("docs/schemas/tunnel-listening.schema.json")).unwrap();
    assert!(
        schema.contains("\"minimum\": 1") || schema.contains("\"minimum\":1"),
        "tunnel-listening local_port minimum must be 1"
    );
    assert!(
        schema.contains("TUN-003") || schema.contains("ephemeral"),
        "schema should document TUN-003 / ephemeral port"
    );
}

// --- IO-010 ---

#[test]
fn gap_io_010_source_classificar() {
    // Reads the whole `ssh` subsystem: the SCP wire helpers were extracted out
    // of the client monolith once already. The `no such file` operand matched
    // any doc comment, so only the real symbol is kept.
    let src = read_subsystem("src/ssh");
    assert!(
        src.contains("classify_scp_message"),
        "SCP client must classify remote missing messages"
    );
    assert!(
        src.contains("FileNotFound"),
        "SCP path must map to FileNotFound for missing remote"
    );
}

// --- UX-001 ---

#[test]
#[serial]
fn gap_ux_001_export_json_help_and_flag() {
    let tmp = TempDir::new().unwrap();
    cmd(&tmp)
        .args(["vps", "export", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--json"));
}

#[test]
#[serial]
fn gap_ux_001_export_json_envelope() {
    let tmp = TempDir::new().unwrap();
    // empty registry still exports valid envelope
    let assert = cmd(&tmp)
        .args(["vps", "export", "--json"])
        .assert()
        .success();
    let out = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(
        out.contains("\"event\"") && out.contains("vps-export"),
        "export --json must emit event vps-export, got: {out}"
    );
    assert!(
        out.contains("\"ok\"") && out.contains("true"),
        "export --json must have ok:true"
    );
    assert!(
        !out.contains("sshcli-enc:"),
        "redacted export JSON must never contain sshcli-enc ciphertext"
    );
}

// --- REL-007 ---

#[test]
fn gap_rel_007_build_rs_precedence() {
    let src = std::fs::read_to_string(root().join("build.rs")).unwrap();
    assert!(
        src.contains("SSH_CLI_COMMIT_HASH"),
        "build.rs must honor SSH_CLI_COMMIT_HASH env"
    );
    assert!(
        src.contains(".commit_hash"),
        "build.rs must read .commit_hash pack file"
    );
    // Both operands were the same string, so the `||` added nothing.
    assert!(
        src.contains("rerun-if-changed=.commit_hash"),
        "build.rs must rerun on .commit_hash"
    );
    let ch = root().join(".commit_hash");
    assert!(
        ch.is_file(),
        ".commit_hash must exist for crates.io pack (REL-007)"
    );
    let raw = std::fs::read_to_string(&ch).unwrap();
    let tokens: Vec<&str> = raw.split_whitespace().collect();
    assert!(
        tokens.len() == 2,
        ".commit_hash must be exactly `<hash> <version>` (got {raw:?})"
    );
    let (file_hash, file_version) = (tokens[0], tokens[1]);
    assert!(
        (7..=40).contains(&file_hash.len()) && file_hash.chars().all(|c| c.is_ascii_hexdigit()),
        ".commit_hash hash must be 7-40 hex chars (got {file_hash:?})"
    );
    let semver_parts: Vec<&str> = file_version.split('.').collect();
    assert!(
        semver_parts.len() == 3
            && semver_parts
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())),
        ".commit_hash version must be semver MAJOR.MINOR.PATCH (got {file_version:?})"
    );

    // Behavior: without a checkout, the plain hash is shown only when the file names this
    // release. A file recorded for another version must surface as `<hash>-dirty`, which is
    // true about the base commit, never as a confidently wrong clean hash.
    // Skipped when the build env injected a hash, which outranks both git and the file.
    let env_injected = std::env::var("SSH_CLI_COMMIT_HASH").is_ok_and(|v| !v.trim().is_empty());
    if !root().join(".git").exists() && !env_injected {
        let tmp = TempDir::new().unwrap();
        let out = cmd(&tmp).arg("--version").output().unwrap();
        let version_out = String::from_utf8_lossy(&out.stdout).into_owned();
        if file_version == env!("CARGO_PKG_VERSION") {
            assert!(
                version_out.contains(file_hash),
                "matching .commit_hash must be shown (got {version_out:?})"
            );
        } else {
            assert!(
                version_out.contains(&format!("({file_hash}-dirty)")),
                "stale .commit_hash ({file_version}) must yield `{file_hash}-dirty`, never \
                 the clean hash (got {version_out:?})"
            );
        }
    }

    // Existing on disk is not enough. Inside a git checkout Cargo builds the package
    // file list from the index, so an untracked-and-ignored file is dropped from the
    // tarball while every assertion above stays green.
    //
    // Measured both ways on this repository: an external hygiene tool ran
    // `git rm --cached .commit_hash` and `cargo package --list` went 245 -> 244 with the
    // file gone; re-adding it with `git add -f`, while the ignore rule was still winning
    // by last-match, restored 245 with `.commit_hash` back at position 5. Tracking is
    // therefore the load-bearing condition and the ignore rule is not — asserting the
    // ignore ordering instead would fail permanently on a correctly packaged tree.
    //
    // Skipped when `.git` is absent, which is exactly the crates.io source build where
    // this file is the surviving evidence rather than something to re-verify.
    if root().join(".git").exists() {
        let tracked = std::process::Command::new("git")
            .arg("-C")
            .arg(root())
            .args(["ls-files", "--error-unmatch", ".commit_hash"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        if let Ok(st) = tracked {
            assert!(
                st.success(),
                ".commit_hash exists on disk but is not tracked by git, so Cargo drops it \
                 from the crates.io tarball and build.rs falls through to `unknown`. \
                 Re-add it with `git add -f .commit_hash` (REL-007)."
            );
        }
    }
}

// --- ENV-001 ---

#[test]
fn gap_env_001_e2e_script_auth_policy() {
    // The harness is split into three modules; the contract spans all of them.
    let script = ["e2e_real_ssh.py", "_e2e_sshd.py", "_e2e_cases.py"]
        .iter()
        .map(|name| std::fs::read_to_string(root().join("scripts").join(name)).unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        script.contains("ENV-001") || script.contains("fail2ban"),
        "e2e script must document fail2ban / ENV-001 policy"
    );
    assert!(
        script.contains("PROIBIDO") || script.contains("no máximo 1") || script.contains("max 1"),
        "e2e must forbid mass auth-fail loops"
    );
    assert!(
        script.contains("E13_EC") || script.contains("eq 66"),
        "E13 must assert exit 66 (IO-010)"
    );
    assert!(
        script.contains("E15") && script.contains("local_port"),
        "E15 tunnel port 0 case required"
    );
    assert!(
        script.contains("E16") && script.contains("symlink"),
        "E16 symlink case required"
    );
}

// --- DOC-042 ---

#[test]
fn gap_doc_042_tunnel_positional_skills() {
    let en = std::fs::read_to_string(root().join("skills/ssh-cli-en/SKILL.md")).unwrap();
    let pt = std::fs::read_to_string(root().join("skills/ssh-cli-pt/SKILL.md")).unwrap();
    // positional form in examples
    assert!(
        en.contains("tunnel prod ") || en.contains("tunnel <"),
        "EN skill must document positional tunnel args"
    );
    // Honesty notes may say "NEVER invent --local-port"; forbid documenting it as a real flag usage.
    for (label, body) in [("EN", &en), ("PT", &pt)] {
        let forbidden = body.lines().any(|l| {
            let t = l.trim();
            (t.contains("--local-port") || t.contains("—local-port"))
                && !(t.contains("NEVER")
                    || t.contains("NUNCA")
                    || t.contains("invent")
                    || t.contains("inventar")
                    || t.contains("DOC-042"))
        });
        assert!(
            !forbidden,
            "{label} skill must not document --local-port as a real CLI flag"
        );
    }
}

// --- REL-008 / product line ---

#[test]
fn gap_rel_008_changelog_042() {
    let ch = std::fs::read_to_string(root().join("CHANGELOG.md")).unwrap();
    assert!(
        // `[0.4.2]` was subsumed by the bare version; keep the heading form.
        ch.contains("[0.4.2]"),
        "CHANGELOG must have 0.4.2 section"
    );
    assert!(
        ch.contains("TUN-003") || ch.contains("local_port") || ch.contains("ephemeral"),
        "CHANGELOG 0.4.2 must mention TUN-003 / ephemeral port"
    );
    assert!(
        ch.contains("IO-010") || ch.contains("No such file") || ch.contains("exit 66"),
        "CHANGELOG 0.4.2 must mention IO-010 / exit 66"
    );
}

#[test]
fn gap_doc_product_line_042() {
    let readme = std::fs::read_to_string(root().join("README.md")).unwrap();
    let llms = std::fs::read_to_string(root().join("llms.txt")).unwrap();
    assert!(
        readme.contains("0.5.0") || readme.contains("0.4.2"),
        "README must mention product line 0.5.0 / 0.4.2 history"
    );
    assert!(
        llms.contains("0.5.0") || llms.contains("0.4.2"),
        "llms.txt must state product line 0.5.0 / 0.4.2 history"
    );
}

#[test]
fn gap_telemetry_false_doctor_source() {
    // Reads the whole `vps` subsystem: the doctor emitter has already been
    // split once, and the second operand only dropped the opening quote.
    let src = read_subsystem("src/vps");
    assert!(
        src.contains("\"telemetry\": false"),
        "doctor JSON must hardcode telemetry false"
    );
}

#[test]
fn gap_vps_export_schema_exists() {
    let p = root().join("docs/schemas/vps-export.schema.json");
    assert!(p.is_file(), "vps-export.schema.json must exist");
    let s = std::fs::read_to_string(p).unwrap();
    assert!(s.contains("vps-export"));
}
