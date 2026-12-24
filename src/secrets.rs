// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe` permitted (crate root allows only OS FFI / test env).
#![forbid(unsafe_code)]
//! At-rest encryption of secrets in `config.toml` (GAP-009 / R-SECRETS-DEFAULT).
//!
//! Primary-key resolution order (32 bytes), 0.5.1:
//! 1. CLI flags (`--secrets-key-file`, `--use-keyring`, `--allow-plaintext-secrets`)
//! 2. OS keyring when enabled (`service=ssh-cli`, `user=secrets-primary-key`; legacy read alias)
//! 3. XDG `secrets.key` file (next to `config.toml`), auto-created on first write
//! 4. OS keyring without the flag; one that does not answer is an error, never "no key"
//!
//! **Env-as-store is forbidden (G-ERR-13 / G-UNSAFE):** if `SSH_CLI_SECRETS_KEY` or
//! `SSH_CLI_SECRETS_KEY_FILE` is present, load **fails closed** with a clear error
//! pointing to XDG `secrets.key` or `--secrets-key-file`.
//!
//! Plaintext at-rest opt-out: **only** CLI `--allow-plaintext-secrets` (no env store).
//!
//! With a key: serialization writes `sshcli-enc:v2:<base64(nonce||ciphertext)>`.
//!
//! # Blob versions (A7)
//!
//! `v1` blobs were sealed **without** associated data, so the AEAD tag only
//! proved "encrypted by this key" and said nothing about *where* the blob
//! belongs. Anyone able to edit `config.toml` could move a `password` blob to
//! another host, or paste it into `su_password`, and decryption would still
//! succeed — context confusion with no detection.
//!
//! `v2` binds the ciphertext to a [`SecretContext`] (host name + field name) via
//! AEAD associated data, so a relocated blob fails tag verification.
//!
//! Compatibility is deliberate and dual-read:
//! - `v1` is still accepted on read (existing configs must keep working).
//! - `v2` is always written.
//! - A `v2` blob sealed under [`SecretContext::unbound`] — the context used by
//!   call sites not yet passing host/field — is accepted under any context. That
//!   keeps the migration monotonic: today's writes are no weaker than `v1`, and
//!   once a call site passes a real context the rewritten blob becomes strictly
//!   bound and can never be relocated afterwards.
//!
//! **Never** log or return the key or plaintext in public errors.

use crate::constants::{
    APP_NAME, ENV_SECRETS_KEY, ENV_SECRETS_KEY_FILE, PRIMARY_KEY_HEX_LEN, PRIMARY_KEY_LEN_BYTES,
    SECRETS_KEY_FILE_NAME,
};
use crate::errors::{SshCliError, SshCliResult};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use zeroize::{Zeroize, Zeroizing};

mod aead;
mod init_key;
mod key_scope;
mod keyring_store;
mod next_key;

pub use aead::SecretContext;
use aead::{decrypt_secret, encrypt_secret};
pub(crate) use key_scope::{
    all_sealed, open_sealed, opened_key, opened_key_for_save, opened_source, remember_opened, seal,
};
pub use keyring_store::{delete_key_from_keyring, write_key_to_keyring};
use keyring_store::{read_keyring, require_requested_store};
use next_key::{absent_when_unreachable, SEALED_PREFIX};
pub(crate) use next_key::{
    finish_cut_rotation, next_key_path, refuse_first_seal_behind_link, refuse_key_behind_link,
    refuse_key_shared_with_sibling, sealed_with, KeyHome,
};

/// Prefix for legacy encrypted blobs without associated data (read-only).
pub const ENC_PREFIX: &str = "sshcli-enc:v1:";

/// Prefix for context-bound encrypted blobs (written by this version).
pub const ENC_PREFIX_V2: &str = "sshcli-enc:v2:";

/// Primary key material that scrubs itself on drop.
///
/// A8: the bare `[u8; 32]` is `Copy`, so every hand-off between
/// `load_primary_key` → `ensure_key_for_write` → `serialize_secret` left a
/// residual copy on a stack frame that no `.zeroize()` call could reach —
/// zeroizing the last binding cleaned one copy and no more. Wrapping the array
/// makes it move-only in practice: each frame owns exactly one value and drops
/// it scrubbed.
pub type PrimaryKey = Zeroizing<[u8; PRIMARY_KEY_LEN_BYTES]>;

/// File name of the primary key in the config directory (XDG sibling of `config.toml`).
pub const KEY_FILE_NAME: &str = SECRETS_KEY_FILE_NAME;

// Compile-time invariants (const/static rules).
const _: () = assert!(!ENC_PREFIX.is_empty());
const _: () = assert!(!ENC_PREFIX_V2.is_empty());
const _: () = assert!(!KEY_FILE_NAME.is_empty());
const _: () = assert!(PRIMARY_KEY_LEN_BYTES == 32);

/// Locks a process-global `Mutex`, recovering from poison explicitly.
///
/// Poison means a previous holder panicked; the data is still usable for this
/// one-shot CLI, so we take `into_inner()` rather than silently skipping updates.
/// Recovery is **logged** (Rules Rust: never silence `PoisonError` without log).
///
/// Critical sections using this helper must stay short and **never** hold the
/// guard across `.await` or blocking I/O (clone/copy under lock, then release).
fn lock_global<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| {
        tracing::warn!(
            "secrets process-global mutex was poisoned; recovering via into_inner (one-shot CLI)"
        );
        poisoned.into_inner()
    })
}

/// Config directory override (e.g. `--config-dir`) to align `secrets.key`.
///
/// Concurrent access: `std::sync::Mutex` (const ctor) — single composite state
/// (`Option<PathBuf>`); not split into uncoordinated atomics. Poison recovered
/// via [`lock_global`]. Never held across await.
static DIR_CONFIG_OVERRIDE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// CLI runtime overrides (flags). Env remains as deprecated fallback.
#[derive(Debug, Default, Clone)]
struct RuntimeSecretsFlags {
    allow_plaintext: bool,
    secrets_key_file: Option<PathBuf>,
    use_keyring: bool,
}

/// Process-wide secrets CLI flags (set once after parse).
///
/// Single `Mutex` keeps the three fields consistent (Rules: do not protect a
/// multi-field invariant with independent atomics). See [`lock_global`].
static RUNTIME_FLAGS: Mutex<RuntimeSecretsFlags> = Mutex::new(RuntimeSecretsFlags {
    allow_plaintext: false,
    secrets_key_file: None,
    use_keyring: false,
});

/// Set when `secrets.key` is auto-created during this process (GAP-AUD-007).
///
/// Concurrent access: independent status bit; `Ordering::Relaxed` (no dependent
/// data fence — isolated flag, not paired with other memory).
static AUTO_KEY_CREATED: AtomicBool = AtomicBool::new(false);

/// Sets the config directory used to resolve `secrets.key` (one-shot; called from `dispatch`).
pub fn set_config_dir(dir: Option<PathBuf>) {
    *lock_global(&DIR_CONFIG_OVERRIDE) = dir;
}

/// Applies one-shot CLI flags for secrets resolution (GAP-AUD-006).
pub fn set_runtime_flags(
    allow_plaintext: bool,
    secrets_key_file: Option<PathBuf>,
    use_keyring: bool,
) {
    {
        let mut g = lock_global(&RUNTIME_FLAGS);
        g.allow_plaintext = allow_plaintext;
        g.secrets_key_file = secrets_key_file;
        g.use_keyring = use_keyring;
    }
    AUTO_KEY_CREATED.store(false, Ordering::Relaxed);
}

/// True when the keyring was requested by either surface that can request it.
///
/// Two flags select the store: the global `--use-keyring` and the leaf
/// `secrets init --keyring`. Resolution already honoured the global flag, but
/// `init_primary_key` received only the leaf one, so `--use-keyring secrets init`
/// wrote `secrets.key` and reported `key_source: xdg_file` — a request silently
/// answered by a different store. Reading the runtime state here keeps the two
/// surfaces from diverging again.
#[must_use]
pub fn keyring_requested() -> bool {
    lock_global(&RUNTIME_FLAGS).use_keyring
}

/// Returns true once if a key was auto-created since the last flag reset (consume).
#[must_use]
pub fn take_auto_key_created() -> bool {
    // RMW on an independent flag — Relaxed is enough (no data publish).
    AUTO_KEY_CREATED.swap(false, Ordering::Relaxed)
}

/// Returns true if a key was auto-created (non-consuming).
#[must_use]
pub fn auto_key_created() -> bool {
    AUTO_KEY_CREATED.load(Ordering::Relaxed)
}

/// Primary-key source (without exposing material).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    /// No key source available (plaintext at-rest with opt-out or before first write).
    Absent,
    /// Reserved: env key material is **rejected** (fail-closed); never a success source.
    Env,
    /// File from CLI `--secrets-key-file`.
    ConfigFile,
    /// OS keyring.
    Keyring,
    /// XDG / config-dir `secrets.key` file.
    XdgFile,
}

impl KeySource {
    /// Stable name for JSON/doctor.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Absent => "none",
            Self::Env => "env",
            Self::ConfigFile => "file",
            Self::Keyring => "keyring",
            Self::XdgFile => "xdg_file",
        }
    }
}

/// Secrets mode report (no sensitive material).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretsStatus {
    /// Primary-key source.
    pub source: KeySource,
    /// If true, serialization encrypts secrets.
    pub encryption_active: bool,
    /// Path of `secrets.key` (may not exist yet).
    pub key_file_path: PathBuf,
    /// If true, plaintext opt-out is active.
    pub plaintext_opt_out: bool,
}

/// True if plaintext opt-out is active (CLI flag only — G-ERR-13, no env store).
#[must_use]
pub fn plaintext_allowed() -> bool {
    lock_global(&RUNTIME_FLAGS).allow_plaintext
}

/// Config directory used for `secrets.key` (CLI/test override > XDG).
///
/// # Errors
/// [`SshCliError::XdgDirectory`] when XDG cannot be resolved and no override is set.
pub fn secrets_config_dir() -> SshCliResult<PathBuf> {
    if let Some(d) = lock_global(&DIR_CONFIG_OVERRIDE).clone() {
        return Ok(crate::vps::config_dir_for_override(&d));
    }
    crate::paths::xdg_config_dir()
}

/// Registry in use, resolved from the same override as [`secrets_config_dir`].
///
/// # Errors
/// Returns the errors of [`crate::vps::resolve_config_path`].
pub(crate) fn registry_path() -> SshCliResult<PathBuf> {
    let dir = lock_global(&DIR_CONFIG_OVERRIDE).clone();
    crate::vps::resolve_config_path(dir.as_deref())
}

/// Canonical path of the local primary-key file.
///
/// # Errors
/// Returns the errors of [`secrets_config_dir`].
pub fn secrets_key_path() -> SshCliResult<PathBuf> {
    Ok(secrets_config_dir()?.join(KEY_FILE_NAME))
}

/// Path given by `--secrets-key-file`.
pub(crate) fn explicit_key_file() -> Option<PathBuf> {
    lock_global(&RUNTIME_FLAGS).secrets_key_file.clone()
}

/// Fails closed when key material comes from the environment (G-ERR-13).
fn refuse_env_key() -> SshCliResult<()> {
    if std::env::var_os(ENV_SECRETS_KEY).is_some()
        || std::env::var_os(ENV_SECRETS_KEY_FILE).is_some()
    {
        return Err(SshCliError::InvalidArgument(format!(
            "{ENV_SECRETS_KEY} / {ENV_SECRETS_KEY_FILE} are not supported; use XDG `{KEY_FILE_NAME}` \
             (`{APP_NAME} secrets init`) or --secrets-key-file"
        )));
    }
    Ok(())
}

/// Reads a key file of the profile, or `None` when there is no such file.
///
/// G-ERR-R01: failing to *read* the file is I/O and garbage inside it is a usage error,
/// because the two need different fixes. Too big, not text or a folder is garbage too.
fn read_key_file(path: &Path) -> SshCliResult<Option<PrimaryKey>> {
    let text = match crate::paths::read_text_capped(path, crate::paths::MAX_SECRETS_KEY_FILE_BYTES)
    {
        Ok(text) => Zeroizing::new(text),
        Err(e) => {
            use std::io::ErrorKind;
            return match e.kind() {
                ErrorKind::NotFound => Ok(None),
                ErrorKind::InvalidData | ErrorKind::IsADirectory => Err(
                    SshCliError::InvalidArgument(format!("invalid {}: {e}", path.display())),
                ),
                _ => Err(SshCliError::Io(e).at_path("cannot read the primary-key", path)),
            };
        }
    };
    parse_hex_key(&text)
        .map(Some)
        .map_err(|e| SshCliError::InvalidArgument(format!("invalid {}: {e}", path.display())))
}

/// Resolves primary key and source (does not auto-create).
///
/// # Errors
/// Returns an error if a configured key source exists but cannot be read or parsed, and
/// [`SshCliError::Unavailable`] when only a store that does not answer may hold the key.
pub fn load_primary_key() -> SshCliResult<(Option<PrimaryKey>, KeySource)> {
    // CLI flag: --secrets-key-file
    if let Some(path) = explicit_key_file() {
        let key = read_key_file(&path)?.ok_or_else(|| {
            SshCliError::InvalidArgument(format!(
                "--secrets-key-file does not exist: {}",
                path.display()
            ))
        })?;
        return Ok((Some(key), KeySource::ConfigFile));
    }

    refuse_env_key()?;

    if keyring_requested() {
        match read_keyring() {
            Ok(Some(key)) => return Ok((Some(key), KeySource::Keyring)),
            Ok(None) => {}
            Err(e) => {
                tracing::warn!(err = %e, "keyring unavailable; trying secrets.key");
            }
        }
    }

    if let Some(key) = read_key_file(&secrets_key_path()?)? {
        return Ok((Some(key), KeySource::XdgFile));
    }

    // No file and no flag: a key stored by a previous `secrets init --keyring` is still
    // the primary key of this profile, so it must be found without repeating the flag.
    Ok(match read_keyring()? {
        Some(key) => (Some(key), KeySource::Keyring),
        None => (None, KeySource::Absent),
    })
}

/// Ensures a key for **write**: loads existing or auto-creates `secrets.key`
/// (unless plaintext opt-out).
///
/// # Errors
/// Returns an error if auto-creating `secrets.key` fails when encryption is required, and
/// [`SshCliError::Unavailable`] when `--use-keyring` selects a store that does not answer.
pub fn ensure_key_for_write() -> SshCliResult<(Option<PrimaryKey>, KeySource)> {
    require_requested_store()?;
    let (existing, source) =
        absent_when_unreachable(load_primary_key(), (None, KeySource::Absent))?;
    if existing.is_some() {
        return Ok((existing, source));
    }
    if plaintext_allowed() {
        return Ok((None, KeySource::Absent));
    }
    let path = secrets_key_path()?;
    let hex = Zeroizing::new(generate_hex_key()?);
    if let Err(e) = write_key_file(&path, &hex, false) {
        // Another process created the key first: that one is the key of the profile.
        return match read_key_file(&path)? {
            Some(key) => Ok((Some(key), KeySource::XdgFile)),
            None => Err(e),
        };
    }
    AUTO_KEY_CREATED.store(true, Ordering::Relaxed);
    tracing::info!(
        path = %path.display(),
        "secrets.key auto-created (event secrets-key-auto-created)"
    );
    // G-ERR-R01: this key was produced by `generate_hex_key` three lines up, so failing
    // to parse it back is an internal contradiction, not bad user input. Exit 65 told
    // the caller to fix data they never supplied.
    let key = parse_hex_key(&hex).map_err(|e| {
        tracing::error!(err = %e, "generated key failed round-trip parse");
        SshCliError::software("key_encoding")
    })?;
    Ok((Some(key), KeySource::XdgFile))
}

/// Current status (without loading material into logs).
///
/// # Errors
/// Returns the errors of [`secrets_key_path`] and [`load_primary_key`]. Without
/// `--use-keyring`, a store that does not answer only means that there is no key.
pub fn secrets_status() -> SshCliResult<SecretsStatus> {
    // A8: dropping the `Zeroizing` scrubs the material; no manual call needed.
    let (_, source) = absent_when_unreachable(load_primary_key(), (None, KeySource::Absent))?;
    status_with(source)
}

/// Status of a profile whose key comes from `source`.
pub(crate) fn status_with(source: KeySource) -> SshCliResult<SecretsStatus> {
    Ok(SecretsStatus {
        source,
        encryption_active: source != KeySource::Absent,
        key_file_path: secrets_key_path()?,
        plaintext_opt_out: plaintext_allowed(),
    })
}

/// True if the string is already an encrypted blob (any supported version).
#[must_use]
pub fn is_encrypted_blob(value: &str) -> bool {
    value.starts_with(ENC_PREFIX) || value.starts_with(ENC_PREFIX_V2)
}

/// Serializes a secret for TOML: encrypts if a key exists (or is auto-created); otherwise plaintext.
///
/// Empty secret never becomes a blob `sshcli-enc` (GAP-SSH-EXP-001): export redacted zera
/// passwords and must store readable `""`, not ciphertext of empty string (which fools import
/// on another machine without the primary-key and fakes "secret present").
///
/// # Errors
/// Returns an error if key resolution, RNG, or AEAD encryption fails.
pub fn serialize_secret(plaintext: &str) -> SshCliResult<String> {
    serialize_secret_in_context(SecretContext::unbound(), plaintext)
}

/// Serializes a secret bound to `ctx` (A7): writes a `v2` blob sealed with AAD.
///
/// # Errors
/// Returns an error if key resolution, RNG, or AEAD encryption fails, and
/// [`SshCliError::InvalidArgument`] for a plaintext that would be read back as a blob.
pub fn serialize_secret_in_context(
    ctx: SecretContext<'_>,
    plaintext: &str,
) -> SshCliResult<String> {
    if plaintext.is_empty() {
        return Ok(String::new());
    }
    match key_scope::sealing_key()? {
        // The registry would not open again, because no key opens such a value.
        None if plaintext.starts_with(SEALED_PREFIX) => Err(key_scope::keep_typed(
            SshCliError::InvalidArgument(format!(
                "a secret that starts with `{SEALED_PREFIX}` cannot be stored in plaintext, \
                 because it would be read back as an encrypted one; run without \
                 --allow-plaintext-secrets; nothing was saved"
            )),
        )),
        None => Ok(plaintext.to_string()),
        // `key` is dropped scrubbed at the end of this arm (A8).
        Some(key) => encrypt_secret(&key, plaintext, ctx),
    }
}

/// Deserializes from TOML: decrypts `sshcli-enc:` blobs; otherwise returns as-is.
///
/// Uses [`SecretContext::unbound`], so it accepts `v1` blobs and `v2` blobs that
/// were themselves sealed unbound, but rejects a `v2` blob bound to a concrete
/// host/field. Call sites that know the owner must use
/// [`deserialize_secret_in_context`] to get the relocation check.
///
/// # Errors
/// Same as [`deserialize_secret_in_context`] with an unbound context: a missing primary
/// key, a malformed blob, or a failed AEAD verification.
pub fn deserialize_secret(stored: &str) -> SshCliResult<String> {
    deserialize_secret_in_context(SecretContext::unbound(), stored)
}

/// Deserializes a secret expected to belong to `ctx`.
///
/// Fails when a `v2` blob was sealed for a different host or a different field:
/// the AEAD tag no longer verifies, which is the whole point of A7.
///
/// # Errors
/// Missing primary key, malformed blob, or AEAD verification failure.
pub fn deserialize_secret_in_context(ctx: SecretContext<'_>, stored: &str) -> SshCliResult<String> {
    if key_scope::surveyed(stored) {
        return Ok(String::new());
    }
    if !is_encrypted_blob(stored) {
        return Ok(stored.to_string());
    }
    let opened = match key_scope::opening_key()? {
        Some(key) => decrypt_secret(&key, stored, ctx),
        None => Err(key_scope::missing_key()),
    };
    if opened.is_err() {
        key_scope::note_unopened();
    }
    opened
}

/// Generates [`PRIMARY_KEY_LEN_BYTES`] random bytes as [`PRIMARY_KEY_HEX_LEN`] hex chars.
///
/// # Errors
/// Returns `SshCliError::Software` when the operating system CSPRNG cannot supply bytes.
pub fn generate_hex_key() -> SshCliResult<String> {
    let mut bytes = [0u8; PRIMARY_KEY_LEN_BYTES];
    // G-ERR-R01: a CSPRNG that cannot produce bytes is a broken host, not malformed
    // input. Reporting it as exit 65 told an agent to "fix the data" for a condition
    // no input change can resolve.
    getrandom::fill(&mut bytes).map_err(|_| SshCliError::software("rng"))?;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    bytes.zeroize();
    Ok(hex)
}

/// Writes hex key to file with 0o600 (when supported).
///
/// # Errors
/// Returns an error if the key is invalid, the file exists without force, or I/O fails.
pub fn write_key_file(path: &Path, hex64: &str, force: bool) -> SshCliResult<()> {
    let _ = parse_hex_key(hex64)
        .map_err(|e| SshCliError::InvalidArgument(format!("invalid key: {e}")))?;
    if !force && std::fs::symlink_metadata(path).is_ok() {
        return Err(key_file_exists(path));
    }
    if let Some(parent_dir) = path.parent() {
        crate::fs_perm::ensure_config_dir(parent_dir)?;
    }
    let parent_dir = path.parent().unwrap_or_else(|| Path::new("."));
    // G-ERR-R01: a full disk, a read-only mount or a missing XDG directory is I/O
    // (exit 74), not malformed data (exit 65). Every step below used to collapse into
    // `Config`, so `secrets init` on a read-only home reported "configuration error"
    // and an agent had no way to tell it apart from a corrupt registry file.
    let mut tmp = tempfile::NamedTempFile::new_in(parent_dir).map_err(SshCliError::Io)?;
    use std::io::Write;
    tmp.write_all(hex64.trim().as_bytes())
        .map_err(SshCliError::Io)?;
    tmp.write_all(b"\n").map_err(SshCliError::Io)?;
    tmp.as_file().sync_all().map_err(SshCliError::Io)?;
    crate::fs_perm::set_secret_file_mode(tmp.path())?;
    if !force {
        // Creates the name only when nobody holds it, whatever the check above saw.
        tmp = match tmp.persist_noclobber(path) {
            Ok(_) => {
                crate::fs_perm::sync_parent_dir(parent_dir);
                return Ok(());
            }
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(key_file_exists(path));
            }
            // Some filesystems have neither an exclusive rename nor hard links.
            Err(e) => e.file,
        };
    }
    // `PersistError` wraps the underlying `io::Error`; unwrapping it keeps the real
    // cause instead of flattening "permission denied" into a formatted string.
    tmp.persist(path).map_err(|e| SshCliError::Io(e.error))?;
    crate::fs_perm::sync_parent_dir(parent_dir);
    Ok(())
}

fn key_file_exists(path: &Path) -> SshCliError {
    SshCliError::InvalidArgument(format!(
        "{} already exists; use --force to overwrite",
        path.display()
    ))
}

/// Re-exported so callers keep using `secrets::init_primary_key`.
pub use init_key::init_primary_key;

fn parse_hex_key(hex: &str) -> Result<PrimaryKey, String> {
    let h = hex.trim();
    // A6: `len()` counts BYTES while `&h[i*2..i*2+2]` requires a char boundary. A key
    // file holding multi-byte UTF-8 that happens to total 64 bytes would slice mid-character
    // and panic instead of returning a typed error. Rejecting non-ASCII first makes byte
    // offsets and character boundaries the same thing, so the loop below cannot panic.
    if !h.is_ascii() || h.len() != PRIMARY_KEY_HEX_LEN {
        return Err(format!(
            "expected {PRIMARY_KEY_HEX_LEN} hex characters ({PRIMARY_KEY_LEN_BYTES} bytes)"
        ));
    }
    // A8: fill the protected buffer directly so no bare `[u8; 32]` copy is left
    // behind on this frame.
    let mut out: PrimaryKey = Zeroizing::new([0u8; PRIMARY_KEY_LEN_BYTES]);
    for i in 0..PRIMARY_KEY_LEN_BYTES {
        let byte =
            u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).map_err(|_| "invalid hex".to_string())?;
        out[i] = byte;
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
