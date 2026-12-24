// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe` permitted.
#![forbid(unsafe_code)]
//! OS keyring access for the primary key.
//!
//! Isolated because it is the only part of the secrets subsystem that talks to an
//! external service, and therefore the only part whose failures are transient
//! (exit 69, G-ERR-R01) rather than caused by the caller's input. Keeping it beside
//! pure file and AEAD logic is what let those failures inherit the wrong
//! classification for so long.
//!
//! # Why the store is checked before the call
//!
//! A `keyring` build without a store feature has no producer at all, and every
//! operation answered `Ok` from an in-process mock while nothing reached the system.
//! `Entry::store_status()` is the only honest signal: it reports the one-time store
//! initialization, so a missing backend fails closed with exit 69 instead of returning
//! success for a write that never happened.
//!
//! # Why the entry is scoped by profile
//!
//! The OS store is machine-wide, while `secrets.key` and `config.toml` are per config
//! directory. Without a scope, an isolated run with `--config-dir` would overwrite the
//! key of the real profile, and two profiles would read each other's key. The user name
//! carries a digest of the resolved config directory, so a profile only ever finds its
//! own entry.
//!
//! # Why the calls run on their own thread
//!
//! The Linux store talks D-Bus through `zbus`, whose blocking API parks the calling
//! thread on an `async-io` reactor. `dispatch_impl` is async and runs inside the
//! multi-thread Tokio runtime, so the call is handed to a scoped OS thread instead of
//! occupying a runtime worker. It happens at most once per process.

use super::{parse_hex_key, PrimaryKey};
use crate::constants::{
    FAN_OUT_SIGNAL_POLL_INTERVAL_MS, KEYRING_SERVICE, KEYRING_USER_LEGACY, KEYRING_USER_PRIMARY,
};
use crate::errors::{SshCliError, SshCliResult, UnavailableService};
use crate::signals::{exit_with_signal_code, should_stop, SHUTDOWN_LIMIT};
use std::sync::mpsc::{sync_channel, RecvTimeoutError};
use std::time::{Duration, Instant};
use zeroize::Zeroize;

/// User name of the staged key of a rotation, before the profile scope.
const USER_NEXT: &str = "secrets-primary-key-next";

/// Digest of the profile directory that scopes the keyring entry.
///
/// FNV-1a over the normalized path: no dependency, no allocation churn and stable
/// across runs. It is an identifier, not a secret, so it does not need to resist
/// attack. Normalization keeps the same profile addressable on Windows, where the
/// separator and the case of a path are not significant.
fn scope_key(dir: &std::path::Path) -> String {
    let text = dir.to_string_lossy().replace('\\', "/");
    let text = if cfg!(windows) {
        text.to_lowercase()
    } else {
        text
    };
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Entry of the store that may hold the key in use, in the order they answer.
///
/// Only [`Self::Own`] is ever written or deleted. The others keep profiles of earlier
/// versions working, and may belong to another profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StoreEntry {
    /// Scoped by the absolute folder of the profile.
    Own,
    /// Scoped by the folder as it was typed, which two profiles can share.
    AsTyped,
    /// Primary key without a scope.
    Unscoped,
    /// Master key without a scope.
    Legacy,
}

impl StoreEntry {
    const ALL: [Self; 4] = [Self::Own, Self::AsTyped, Self::Unscoped, Self::Legacy];

    /// User name of the entry, or `None` when this profile has no such entry.
    fn user(self) -> Option<String> {
        match self {
            Self::Own => scoped_user(KEYRING_USER_PRIMARY)
                .inspect_err(|e| tracing::debug!(err = %e, "no scoped keyring entry"))
                .ok(),
            Self::AsTyped => {
                let typed = super::secrets_config_dir().ok()?;
                let user = format!("{KEYRING_USER_PRIMARY}:{}", scope_key(&typed));
                (Self::Own.user().as_ref() != Some(&user)).then_some(user)
            }
            Self::Unscoped => Some(KEYRING_USER_PRIMARY.to_string()),
            Self::Legacy => Some(KEYRING_USER_LEGACY.to_string()),
        }
    }

    /// Key of this entry alone, if present.
    ///
    /// # Errors
    /// Same as [`read_keyring`].
    pub(super) fn read(self) -> SshCliResult<Option<PrimaryKey>> {
        match self.user() {
            Some(user) => read_first_entry(vec![user]),
            None => Ok(None),
        }
    }
}

/// Fails closed when the compiled-in credential store did not initialize.
///
/// # Errors
/// [`SshCliError::Unavailable`] (exit 69) when no store backend answers.
fn ensure_store() -> SshCliResult<()> {
    match keyring::Entry::store_status() {
        Ok(()) => Ok(()),
        Err(e) => {
            tracing::debug!(err = %e, "keyring credential store unavailable");
            Err(SshCliError::unavailable(UnavailableService::Keyring))
        }
    }
}

/// Checks the store and runs an operation on it, on a dedicated thread, and waits.
///
/// A panic inside the backend becomes exit 69 instead of aborting the whole command,
/// and the runtime worker is never parked on the external service. The check belongs on
/// that thread too: it is what opens the connection to the service.
///
/// A service that never answers cannot be cancelled. After a stop signal it gets
/// [`SHUTDOWN_LIMIT`], and then the process ends. It is not an error for the caller,
/// because some go on without the keyring when it fails. A cut is safe anywhere: some
/// stored key always opens the registry.
fn on_keyring_thread<T>(op: impl FnOnce() -> SshCliResult<T> + Send) -> SshCliResult<T>
where
    T: Send,
{
    let poll = Duration::from_millis(FAN_OUT_SIGNAL_POLL_INTERVAL_MS);
    let (sender, receiver) = sync_channel(1);
    std::thread::scope(|scope| {
        let worker = scope.spawn(move || {
            let _ = sender.send(ensure_store().and_then(|()| op()));
        });
        let mut stopped_at = None;
        loop {
            match receiver.recv_timeout(poll) {
                Ok(result) => return result,
                Err(RecvTimeoutError::Timeout) => {
                    if should_stop()
                        && stopped_at.get_or_insert_with(Instant::now).elapsed() >= SHUTDOWN_LIMIT
                    {
                        exit_with_signal_code();
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    // Joined here, or the scope would pass the panic on.
                    let _ = worker.join();
                    tracing::error!("keyring worker panicked");
                    return Err(SshCliError::unavailable(UnavailableService::Keyring));
                }
            }
        }
    })
}

/// Stores the primary key (hex) in the OS keyring. Never prints the key.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] for malformed hex; [`SshCliError::Unavailable`]
/// (exit 69) when the keyring service does not answer.
pub fn write_key_to_keyring(hex64: &str) -> SshCliResult<()> {
    write_entry(scoped_user(KEYRING_USER_PRIMARY)?, hex64)
}

/// Stores the staged key of a rotation in its own entry, next to the key in use.
///
/// # Errors
/// Same as [`write_key_to_keyring`].
pub(super) fn write_next_to_keyring(hex64: &str) -> SshCliResult<()> {
    write_entry(scoped_user(USER_NEXT)?, hex64)
}

/// `name` bound to the absolute folder of the profile.
///
/// Relative text is the same for two folders, and one profile would replace the key of
/// the other.
fn scoped_user(name: &str) -> SshCliResult<String> {
    let dir = std::path::absolute(super::secrets_config_dir()?)?;
    Ok(format!("{name}:{}", scope_key(&dir)))
}

fn write_entry(user: String, hex64: &str) -> SshCliResult<()> {
    let _ = parse_hex_key(hex64)
        .map_err(|e| SshCliError::InvalidArgument(format!("invalid key: {e}")))?;
    on_keyring_thread(move || {
        // G-ERR-R01: the keyring is a host *service*. Formatting its error into a
        // `Config` string also leaked the backend's own message into the envelope,
        // which on some Linux secret-service implementations echoes the label back.
        let entry = keyring::Entry::new(KEYRING_SERVICE, &user).map_err(|e| {
            tracing::debug!(err = %e, "keyring Entry::new failed");
            SshCliError::unavailable(UnavailableService::Keyring)
        })?;
        entry.set_password(hex64.trim()).map_err(|e| {
            tracing::debug!(err = %e, "keyring set failed");
            SshCliError::unavailable(UnavailableService::Keyring)
        })
    })
}

/// Removes the entry this profile wrote, and only that one.
///
/// The store is machine-wide, so deleting "every candidate name" would reach the unscoped
/// and legacy entries, which belong to whichever profile wrote them. A cleanup that
/// touches a name it cannot attribute is a cleanup that can destroy another profile's
/// key, so this removes the scoped name only and refuses to fall back.
///
/// # Errors
/// [`SshCliError::Unavailable`] when the store does not answer or the config directory
/// cannot be resolved, because without the scope there is no safe name to delete. A
/// missing entry is not an error: the caller asked for it to be gone, and it is.
pub fn delete_key_from_keyring() -> SshCliResult<()> {
    delete_entry(scoped_user(KEYRING_USER_PRIMARY)?)
}

/// Removes the staged key of a rotation.
///
/// # Errors
/// Same as [`delete_key_from_keyring`].
pub(super) fn delete_next_from_keyring() -> SshCliResult<()> {
    delete_entry(scoped_user(USER_NEXT)?)
}

fn delete_entry(user: String) -> SshCliResult<()> {
    on_keyring_thread(move || {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &user).map_err(|e| {
            tracing::debug!(err = %e, "keyring Entry::new failed");
            SshCliError::unavailable(UnavailableService::Keyring)
        })?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => {
                tracing::debug!(err = %e, "keyring delete failed");
                Err(SshCliError::unavailable(UnavailableService::Keyring))
            }
        }
    })
}

/// Reads the primary key from the OS keyring, if present.
///
/// # Errors
/// [`SshCliError::Unavailable`] when the store does not say whether an entry exists, and
/// [`SshCliError::InvalidArgument`] when an entry holds something that is not a key.
pub fn read_keyring() -> SshCliResult<Option<PrimaryKey>> {
    read_first_entry(StoreEntry::ALL.iter().filter_map(|e| e.user()).collect())
}

/// Requires an answer of the store that `--use-keyring` selects, before a write.
///
/// A silent store may hold the key of the profile. Reading goes on with `secrets.key`, but
/// a write would seal with a second key.
///
/// # Errors
/// Same as [`read_keyring`].
pub(super) fn require_requested_store() -> SshCliResult<()> {
    if super::keyring_requested() && super::explicit_key_file().is_none() {
        read_keyring()?;
    }
    Ok(())
}

/// Reads the staged key of a rotation, if present.
///
/// # Errors
/// Same as [`read_keyring`].
pub(super) fn read_next_from_keyring() -> SshCliResult<Option<PrimaryKey>> {
    read_first_entry(vec![scoped_user(USER_NEXT)?])
}

/// Key of the first entry of `users` that exists. Only `NoEntry` means that one does not.
fn read_first_entry(users: Vec<String>) -> SshCliResult<Option<PrimaryKey>> {
    on_keyring_thread(move || {
        for user in users {
            let stored =
                keyring::Entry::new(KEYRING_SERVICE, &user).and_then(|entry| entry.get_password());
            match stored {
                Ok(mut s) => {
                    let key = parse_hex_key(&s).map_err(|e| {
                        SshCliError::InvalidArgument(format!("invalid keyring primary-key: {e}"))
                    });
                    s.zeroize();
                    return Ok(Some(key?));
                }
                Err(keyring::Error::NoEntry) => {}
                // It may hold the key in use, so no later entry can answer for it.
                Err(e) => {
                    tracing::debug!(err = %e, "keyring get failed");
                    return Err(SshCliError::unavailable(UnavailableService::Keyring));
                }
            }
        }
        Ok(None)
    })
}
