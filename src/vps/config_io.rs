// SPDX-License-Identifier: MIT OR Apache-2.0
// G-UNSAFE-10: config path/load/save/permissions extracted from monolith vps/mod (SRP).
#![forbid(unsafe_code)]
//! Atomic TOML config I/O under XDG (load/save/flock/0o600).

pub(crate) use super::config_load::load;
use super::model::VpsRecord;
use crate::errors::{SshCliError, SshCliResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Full configuration file.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigFile {
    /// File schema version.
    #[serde(default)]
    pub schema_version: u32,
    /// Host map keyed by VPS name.
    #[serde(default)]
    pub hosts: BTreeMap<String, VpsRecord>,
}

/// Resolves the config file path from an optional override.
///
/// Takes `Option<&Path>` (not `Option<PathBuf>`) so callers can share one
/// override without cloning — ownership of the path stays with the caller.
///
/// # Errors
/// Returns the errors of [`default_config_path`] when no override is given.
pub fn resolve_config_path(override_path: Option<&Path>) -> SshCliResult<PathBuf> {
    match override_path {
        Some(p) => {
            if p.is_dir() {
                return Ok(p.join(crate::constants::CONFIG_FILE_NAME));
            }
            if p.extension().and_then(|e| e.to_str())
                == Some(crate::constants::CONFIG_FILE_EXTENSION)
            {
                return Ok(p.to_path_buf());
            }
            Ok(p.join(crate::constants::CONFIG_FILE_NAME))
        }
        None => default_config_path(),
    }
}

/// Returns the config file path under XDG (`--config-dir` wins at call sites).
///
/// G-AUD-12: no `SSH_CLI_HOME` env store — use `--config-dir` for overrides.
///
/// # Errors
/// Returns an error when no XDG configuration directory can be determined.
pub fn default_config_path() -> SshCliResult<PathBuf> {
    Ok(crate::paths::xdg_config_dir()?.join(crate::constants::CONFIG_FILE_NAME))
}

/// Winning configuration layer (doctor).
#[derive(Debug, Clone)]
pub struct ConfigLayer {
    /// Layer name.
    pub name: &'static str,
    /// Resolved path.
    pub path: PathBuf,
}

/// Resolves and describes the winning config layer.
///
/// # Errors
/// Returns the errors of [`resolve_config_path`] or [`default_config_path`].
pub fn winning_layer(override_path: Option<&Path>) -> SshCliResult<ConfigLayer> {
    if override_path.is_some() {
        return Ok(ConfigLayer {
            name: "--config-dir",
            path: resolve_config_path(override_path)?,
        });
    }
    Ok(ConfigLayer {
        name: "XDG ProjectDirs",
        path: default_config_path()?,
    })
}

/// Name in `folder` of the file a registry save writes before it takes the final name.
///
/// It is fixed, like the lock, so the next save consumes what a killed process left.
pub(super) fn save_temp_path(folder: &Path) -> PathBuf {
    folder.join(format!("{}.tmp", crate::constants::CONFIG_FILE_NAME))
}

/// Writes bytes to `path` atomically (tempfile + fsync + rename + 0o600).
///
/// `export -o` may target any user folder: only the levels created here are made `0o700`.
///
/// # Errors
/// Returns an I/O error when the parent directories, the temporary file, the rename or the
/// permission change fail.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> SshCliResult<()> {
    if let Some(parent_dir) = path.parent() {
        crate::fs_perm::create_missing_private_dirs(parent_dir)?;
    }
    let parent_dir = path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    replace_with(tempfile::NamedTempFile::new_in(&parent_dir)?, path, bytes)
}

/// Fills `tmp`, which is in the folder of `path`, and gives it that name.
fn replace_with(mut tmp: tempfile::NamedTempFile, path: &Path, bytes: &[u8]) -> SshCliResult<()> {
    tmp.write_all(bytes)?;
    tmp.as_file().sync_data()?;
    tmp.persist(path).map_err(|e| SshCliError::Io(e.error))?;
    apply_permissions_600(path)?;
    crate::fs_perm::sync_parent_dir(path.parent().unwrap_or_else(|| Path::new(".")));
    Ok(())
}

/// Exclusive hold on the config file for a whole read-modify-write cycle.
///
/// `flock` around the write alone was not enough: two one-shot invocations could both
/// [`load`], mutate their own copy and write in turn, so the second one silently
/// dropped the first one's host. Callers that mutate must take this guard **before**
/// `load` and keep it until [`ConfigGuard::save`] returns.
///
/// The guard must never be held across network I/O — `flock` is process-wide and a
/// blocked peer would wait for an SSH round trip. Drop it (or scope it) before any
/// connect. Re-locking while holding it would deadlock: the second `flock` on a new
/// file descriptor blocks on the first.
#[derive(Debug)]
pub struct ConfigGuard {
    /// Lock file of the profile folder and, when the registry is a link, the lock of the
    /// folder it leads to. Each `flock` is released on drop with its descriptor.
    lock_files: Vec<std::fs::File>,
    /// What the registry was when the lock was asked for: a link to a file, no link, or a
    /// link that a save refuses to follow.
    target: Result<Option<PathBuf>, ()>,
}

impl ConfigGuard {
    /// Writes the file while still holding the lock (see [`save`] for the standalone form).
    ///
    /// # Errors
    /// Returns an error if serialization, atomic write, or permission hardening fails, and
    /// [`SshCliError::Unavailable`] when the registry led to another file after the lock.
    pub fn save(&self, path: &Path, file: &ConfigFile) -> SshCliResult<()> {
        let key = crate::secrets::opened_key_for_save(path)?;
        self.save_locked(path, &sealed_toml(key, file)?)
    }

    /// Same as [`Self::save`], sealing every secret with `key`.
    ///
    /// # Errors
    /// Same as [`Self::save`].
    pub(super) fn save_with_key(
        &self,
        path: &Path,
        file: &ConfigFile,
        key: &crate::secrets::PrimaryKey,
    ) -> SshCliResult<()> {
        self.save_locked(path, &sealed_toml(Some(key.clone()), file)?)
    }

    /// Writes a serialized registry atomically, to the file whose folder is locked.
    fn save_locked(&self, path: &Path, text: &str) -> SshCliResult<()> {
        let folder = path.parent().unwrap_or_else(|| Path::new("."));
        crate::fs_perm::ensure_config_dir(folder)?;
        let target = Ok(crate::fs_perm::own_link_target(path)?);
        if target != self.target {
            tracing::debug!(path = %path.display(), "the registry link changed after the lock");
            return Err(SshCliError::unavailable(
                crate::errors::UnavailableService::ConfigLock,
            ));
        }
        if let Ok(Some(target)) = &self.target {
            crate::secrets::refuse_first_seal_behind_link(target, text)?;
            // Random temporary name: the fixed one may be a file of the user in that folder.
            return write_atomic(target, text.as_bytes())
                .map_err(|e| e.at_path("cannot save the registry, which is a link to", target));
        }
        let tmp_path = save_temp_path(folder);
        // Whoever left it is gone, because the lock is held. It is never opened: it may be
        // a link.
        crate::fs_perm::remove_if_present(&tmp_path)?;
        let tmp = tempfile::Builder::new()
            .prefix(tmp_path.file_name().unwrap_or_default())
            .rand_bytes(0)
            .tempfile_in(folder)?;
        replace_with(tmp, path, text.as_bytes())
    }
}

impl Drop for ConfigGuard {
    fn drop(&mut self) {
        for lock_file in &self.lock_files {
            let _ = fs2::FileExt::unlock(lock_file);
        }
    }
}

/// Takes the exclusive config lock for a read-modify-write cycle.
///
/// There is one lock per folder, `config.toml.lock`, whatever the registry is called:
/// the primary key belongs to the folder, and a rotation must exclude every save that
/// uses that key. A registry that is a link also needs the lock of the folder it leads to,
/// which is the one that a save through that folder takes.
///
/// Waits up to [`lock_wait_ms`] using full-jitter backoff instead of blocking
/// forever: a peer holding the lock must not turn a one-shot into a hang.
///
/// # Errors
/// Returns an error if a lock file cannot be created, hardened or locked;
/// [`SshCliError::Unavailable`] (exit 69, retryable) when the deadline, one for both
/// locks, expires. A received signal wins over the deadline and exits 130/143.
pub fn lock_config(path: &Path) -> SshCliResult<ConfigGuard> {
    if let Some(parent_dir) = path.parent() {
        crate::fs_perm::ensure_config_dir(parent_dir)?;
    }
    // A link that a save refuses to follow adds no lock: the save reports it, and a command
    // that saves nothing keeps working.
    let target = crate::fs_perm::own_link_target(path).map_err(drop);
    let lock_files = open_locks(path, target.as_ref().ok().and_then(Option::as_deref))?;
    acquire_with_deadline(&lock_files)?;
    Ok(ConfigGuard { lock_files, target })
}

/// Opens the lock files that a save to `path` needs, in the order to take them.
///
/// The order comes from the files themselves, so two profiles that link to each other do
/// not wait for each other. Outside Unix `target` is always `None`.
fn open_locks(path: &Path, target: Option<&Path>) -> SshCliResult<Vec<std::fs::File>> {
    let own = open_profile_lock(path)?;
    #[cfg(unix)]
    if let Some(target) = target {
        use std::cmp::Ordering;
        let behind = open_target_lock(target)?;
        return Ok(
            match file_number(&own.metadata()?).cmp(&file_number(&behind.metadata()?)) {
                Ordering::Less => vec![own, behind],
                Ordering::Greater => vec![behind, own],
                // Two names of one file, which would wait for itself.
                Ordering::Equal => vec![own],
            },
        );
    }
    #[cfg(not(unix))]
    let _ = target;
    Ok(vec![own])
}

/// Device and number of a file. Two names of one file have the same.
#[cfg(unix)]
fn file_number(meta: &std::fs::Metadata) -> (u64, u64) {
    use std::os::unix::fs::MetadataExt;
    (meta.dev(), meta.ino())
}

fn lock_path_beside(registry: &Path) -> PathBuf {
    registry.with_file_name(format!("{}.lock", crate::constants::CONFIG_FILE_NAME))
}

/// Opens the lock of the folder of `target`, where other accounts may write.
///
/// It is the lock file of that folder or, when the system denies it, the folder itself: the
/// lock file may belong to another account, or the folder may accept no new file.
///
/// # Errors
/// [`SshCliError::Io`] naming the path, for example when the lock file is a link.
#[cfg(unix)]
fn open_target_lock(target: &Path) -> SshCliResult<std::fs::File> {
    use std::io::ErrorKind::{PermissionDenied, ReadOnlyFilesystem};
    let lock_path = lock_path_beside(target);
    let (opened, locked) = match open_without_following(&lock_path) {
        Err(e) if matches!(e.kind(), PermissionDenied | ReadOnlyFilesystem) => {
            let folder = target.parent().unwrap_or_else(|| Path::new("/"));
            (std::fs::File::open(folder), folder)
        }
        opened => (opened, lock_path.as_path()),
    };
    opened.map_err(|e| SshCliError::Io(e).at_path("cannot lock the registry with", locked))
}

/// Opens a file, or creates it private, but never what a link in its place points to.
///
/// The permission of a file that already exists is not ours to change.
#[cfg(unix)]
fn open_without_following(path: &Path) -> std::io::Result<std::fs::File> {
    use std::io::ErrorKind::{AlreadyExists, InvalidInput, NotFound};
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = std::fs::OpenOptions::new();
    options
        .read(true)
        .write(true)
        .mode(crate::constants::SECRET_FILE_MODE_UNIX)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits().cast_signed());
    loop {
        match options.clone().create_new(true).open(path) {
            Err(e) if e.kind() == AlreadyExists => {}
            created => return created,
        }
        let file = match options.open(path) {
            // Removed between the two steps.
            Err(e) if e.kind() == NotFound => continue,
            opened => opened?,
        };
        if file.metadata()?.is_file() {
            return Ok(file);
        }
        return Err(std::io::Error::new(
            InvalidInput,
            "it is not a regular file",
        ));
    }
}

/// Opens the lock file in the folder of `registry`, creating it when it is missing.
///
/// It may be a link: whoever keeps the profile in links may keep this file so too.
fn open_profile_lock(registry: &Path) -> SshCliResult<std::fs::File> {
    // Sibling lock file to serialize concurrent mutations (N one-shots).
    let lock_path = lock_path_beside(registry);
    let mut lock_options = std::fs::OpenOptions::new();
    lock_options
        .create(true)
        .truncate(false)
        .read(true)
        .write(true);
    // X3: on Unix the lock is born 0o600, so no umask-0644 window exists between
    // creation and the chmod below (which stays as the second line of defense).
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        lock_options.mode(crate::constants::SECRET_FILE_MODE_UNIX);
    }
    let lock_file = lock_options.open(&lock_path)?;
    // GAP-SSH-PERM-001: lock with 0o600 (not umask 0644).
    apply_permissions_600(&lock_path)?;
    Ok(lock_file)
}

/// Wait budget for the config lock, resolved from the `--lock-wait-ms` override.
#[must_use]
fn lock_wait_ms() -> u64 {
    crate::cli::lock_wait_ms()
}

/// Tries the exclusive locks until the deadline, reporting contention as 69.
fn acquire_with_deadline(lock_files: &[std::fs::File]) -> SshCliResult<()> {
    use std::time::Duration;
    let outcome = wait_for_lock(
        // Locking again a file already locked through the same descriptor does nothing.
        || {
            lock_files
                .iter()
                .try_for_each(fs2::FileExt::try_lock_exclusive)
        },
        || crate::signals::signal_exit_code().is_some(),
        Duration::from_millis(lock_wait_ms()),
        Duration::from_millis(crate::constants::LOCK_WAIT_SLICE_MS),
    )?;
    match outcome {
        LockWait::Acquired => Ok(()),
        // Ctrl-C during contention must exit 130/143, never 69: the operator
        // asked to stop, and a retryable code would invite a retry.
        LockWait::Interrupted => {
            let code = crate::signals::signal_exit_code().unwrap_or_default();
            Err(SshCliError::Io(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                format!("config lock wait interrupted (signal exit {code})"),
            )))
        }
        LockWait::DeadlineExpired => Err(SshCliError::unavailable(
            crate::errors::UnavailableService::ConfigLock,
        )),
    }
}

/// How a bounded wait for the config lock ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LockWait {
    /// The lock is held.
    Acquired,
    /// The wait budget ran out while a peer still held the lock.
    DeadlineExpired,
    /// The stop signal fired before the lock was acquired.
    Interrupted,
}

/// Retry loop behind [`acquire_with_deadline`], with every effect injected.
///
/// Full-jitter backoff decides how long to wait between attempts, but the wait
/// is spent in slices of at most `slice` and `should_stop` is consulted before
/// each one, so a signal turns into an exit within one slice instead of one
/// whole backoff delay. No sleep ever crosses the remaining `budget`, and the
/// deadline is checked before sleeping. A stop request wins over the deadline.
///
/// # Errors
/// Returns the I/O error from `try_lock` when it is not plain contention.
fn wait_for_lock(
    mut try_lock: impl FnMut() -> std::io::Result<()>,
    should_stop: impl Fn() -> bool,
    budget: std::time::Duration,
    slice: std::time::Duration,
) -> SshCliResult<LockWait> {
    use std::time::Instant;
    let start = Instant::now();
    let mut attempt: u32 = 0;
    loop {
        if should_stop() {
            return Ok(LockWait::Interrupted);
        }
        match try_lock() {
            Ok(()) => return Ok(LockWait::Acquired),
            Err(e) => {
                let would_block = e.kind() == std::io::ErrorKind::WouldBlock
                    || e.raw_os_error() == Some(11)
                    || e.raw_os_error() == Some(35);
                if !would_block {
                    return Err(SshCliError::Io(e));
                }
            }
        }
        let elapsed = start.elapsed();
        if elapsed >= budget {
            // The service id is a stable slug, not a sentence: the wait time is
            // carried by this log line, so the error code's identity never
            // depends on a number.
            tracing::debug!(
                target: "ssh_cli::vps::config_io",
                waited_ms = elapsed.as_millis(),
                "config lock deadline expired"
            );
            return Ok(LockWait::DeadlineExpired);
        }
        let delay = crate::retry::backoff_full_jitter(
            crate::constants::AGENT_RETRY_BASE_MS,
            attempt,
            crate::constants::AGENT_RETRY_MAX_DELAY_MS,
        );
        attempt = attempt.saturating_add(1);
        let sleep_end = Instant::now() + delay.min(budget.saturating_sub(elapsed));
        loop {
            if should_stop() {
                return Ok(LockWait::Interrupted);
            }
            let left = sleep_end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(slice));
        }
    }
}

/// TOML of `file` for an export, sealed with the key that opened the registry at `path`.
///
/// # Errors
/// Returns an error when the key cannot be resolved or the serialization fails.
pub(super) fn registry_toml(
    path: &Path,
    file: &ConfigFile,
) -> SshCliResult<zeroize::Zeroizing<String>> {
    sealed_toml(crate::secrets::opened_key(path)?, file)
}

/// The text may hold plaintext secrets under `--allow-plaintext-secrets`, so it is scrubbed.
fn sealed_toml(
    key: Option<crate::secrets::PrimaryKey>,
    file: &ConfigFile,
) -> SshCliResult<zeroize::Zeroizing<String>> {
    crate::secrets::seal(key, || toml::to_string_pretty(file))?
        .map(zeroize::Zeroizing::new)
        .map_err(|e| SshCliError::Config(format!("failed to serialize TOML: {e}")))
}

/// Saves the configuration file atomically with flock and 0o600.
///
/// Takes the lock for the write only. Callers that read, mutate and write back must
/// use `lock_config` instead, or they race with a concurrent invocation.
///
/// # Errors
/// Returns an error if serialization, atomic write, or permission hardening fails.
pub fn save(path: &Path, file: &ConfigFile) -> SshCliResult<()> {
    let guard = lock_config(path)?;
    guard.save(path, file)
}

/// Expands leading `~` in a path (user home).
pub(crate) fn expand_tilde(path: &str) -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = home {
            return home.join(rest);
        }
    }
    if path == "~" {
        if let Some(home) = home {
            return home;
        }
    }
    PathBuf::from(path)
}

/// Header of a PKCS#8 key with a passphrase. Read without it, such a key fails as if its
/// content were damaged.
#[cfg(feature = "ssh-real")]
const ENCRYPTED_PKCS8_HEADER: &str = "-----BEGIN ENCRYPTED PRIVATE KEY-----";

/// Validates that `key_path` points to an existing local file (VAL-003)
/// and, with `ssh-real`, that the content is a parseable private key (VAL-004).
///
/// The passphrase is not needed here: a key that has one is accepted unopened.
pub(crate) fn validate_key_path_exists(key_path: &str) -> Result<(), SshCliError> {
    let p = expand_tilde(key_path);
    if !p.is_file() {
        return Err(SshCliError::FileNotFound(format!(
            "private key not found: {}",
            p.display()
        )));
    }
    #[cfg(feature = "ssh-real")]
    {
        match russh::keys::load_secret_key(&p, None) {
            Ok(_) => Ok(()),
            // The key may be fine: too many open files, for example, passes by itself.
            Err(russh::keys::Error::IO(e)) if crate::errors::io_error_is_retryable(&e) => {
                Err(SshCliError::Io(e).at_path("cannot read the private key", &p))
            }
            Err(e) => {
                let msg = e.to_string().to_lowercase();
                // Valid encrypted key without passphrase on the write-path.
                if msg.contains("password")
                    || msg.contains("passphrase")
                    || msg.contains("encrypted")
                    || msg.contains("decrypt")
                    || std::fs::read_to_string(&p)
                        .is_ok_and(|text| text.contains(ENCRYPTED_PKCS8_HEADER))
                {
                    return Ok(());
                }
                Err(SshCliError::InvalidArgument(format!(
                    "invalid private key at {}: {e}",
                    p.display()
                )))
            }
        }
    }
    #[cfg(not(feature = "ssh-real"))]
    {
        Ok(())
    }
}

fn apply_permissions_600(path: &Path) -> SshCliResult<()> {
    crate::fs_perm::set_secret_file_mode(path)
}

#[cfg(test)]
mod tests;
