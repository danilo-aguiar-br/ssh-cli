// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! One key for a whole registry read or write.
//!
//! serde visits the secrets one by one, and a rotation can finish between two of them.
//! A scope fixes the key before the first secret, so a registry is never opened or sealed
//! with two keys.
//!
//! The registry is also saved with the key that opened it. After a rotation cut in the
//! middle that key is the staged one, not the one `secrets.key` still holds.

use super::keyring_store::{require_requested_store, StoreEntry};
use super::next_key::KeyHome;
use super::{
    ensure_key_for_write, explicit_key_file, is_encrypted_blob, load_primary_key, lock_global,
    read_key_file, refuse_env_key, secrets_key_path, KeySource, PrimaryKey,
};
use crate::errors::{SshCliError, SshCliResult, UnavailableService};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

thread_local! {
    /// Scope of the read or write running on this thread.
    static SCOPE: RefCell<Option<Scope>> = const { RefCell::new(None) };
}

struct Scope {
    key: ScopedKey,
    /// A sealed value met no key that opens it.
    unopened: bool,
    /// Typed error of a secret that was not sealed, which serde would flatten into text.
    failure: Option<SshCliError>,
}

enum ScopedKey {
    /// `None`: there is no key.
    Fixed(Option<PrimaryKey>),
    /// Resolved by the first secret, so a registry without secrets never creates a key.
    OnFirstUse,
    /// Nothing is opened: only whether every stored secret is sealed. `None`: none seen.
    Survey(Option<bool>),
}

impl Scope {
    fn new(key: ScopedKey) -> Self {
        Self {
            key,
            unopened: false,
            failure: None,
        }
    }
}

/// Puts the outer scope back, even when the closure panics.
struct Restore(Option<Scope>);

impl Drop for Restore {
    fn drop(&mut self) {
        let outer = self.0.take();
        SCOPE.with_borrow_mut(|slot| *slot = outer);
    }
}

fn run_in_scope<T>(scope: Scope, run: impl FnOnce() -> T) -> (T, Option<Scope>) {
    let _restore = Restore(SCOPE.with_borrow_mut(|slot| slot.replace(scope)));
    let value = run();
    (value, SCOPE.with_borrow_mut(Option::take))
}

/// Answer of the running scope: `None` when it has not settled on one.
fn scoped_key() -> Option<Option<PrimaryKey>> {
    SCOPE.with_borrow(|slot| match slot.as_ref().map(|scope| &scope.key) {
        Some(ScopedKey::Fixed(key)) => Some(key.clone()),
        Some(ScopedKey::OnFirstUse | ScopedKey::Survey(_)) | None => None,
    })
}

/// Key to open a value with: the one of the scope, or the profile key outside a scope.
pub(super) fn opening_key() -> SshCliResult<Option<PrimaryKey>> {
    match scoped_key() {
        Some(key) => Ok(key),
        None => Ok(load_primary_key()?.0),
    }
}

/// Whether every secret that `read` finds is sealed, or `None` when it finds none.
///
/// It needs no key, so it also answers for a registry that does not open.
///
/// # Errors
/// The error of `read`.
pub(crate) fn all_sealed<T>(read: impl FnOnce() -> SshCliResult<T>) -> SshCliResult<Option<bool>> {
    let (result, scope) = run_in_scope(Scope::new(ScopedKey::Survey(None)), read);
    result?;
    Ok(match scope.map(|scope| scope.key) {
        Some(ScopedKey::Survey(state)) => state,
        _ => None,
    })
}

/// Notes a stored secret for [`all_sealed`]. True means that it must not be opened.
pub(super) fn surveyed(stored: &str) -> bool {
    SCOPE.with_borrow_mut(|slot| match slot.as_mut().map(|scope| &mut scope.key) {
        Some(ScopedKey::Survey(state)) => {
            if !stored.is_empty() {
                *state = Some(is_encrypted_blob(stored) && state.unwrap_or(true));
            }
            true
        }
        _ => false,
    })
}

/// Records that a sealed value did not open, so [`open_sealed`] tries another key.
pub(super) fn note_unopened() {
    SCOPE.with_borrow_mut(|slot| {
        if let Some(scope) = slot {
            scope.unopened = true;
        }
    });
}

/// Key to seal a value with, resolved once per scope.
pub(super) fn sealing_key() -> SshCliResult<Option<PrimaryKey>> {
    if let Some(key) = scoped_key() {
        return Ok(key);
    }
    let (key, _) = ensure_key_for_write().map_err(keep_typed)?;
    SCOPE.with_borrow_mut(|slot| {
        if let Some(scope) = slot {
            scope.key = ScopedKey::Fixed(key.clone());
        }
    });
    Ok(key)
}

/// Hands `error` to [`seal`], which returns it instead of the text serde makes of it.
pub(super) fn keep_typed(error: SshCliError) -> SshCliError {
    SCOPE.with_borrow_mut(|slot| match slot {
        Some(scope) => {
            scope.failure = Some(error);
            SshCliError::crypto("key")
        }
        None => error,
    })
}

/// Where a key that may open the registry comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyOrigin {
    /// The key every command resolves.
    Current,
    /// Staged by a rotation that did not finish.
    Next(KeyHome),
    /// `secrets.key`, hidden by the store under `--use-keyring`.
    File,
    /// Entry of the store, hidden by `secrets.key` or by an entry that answers first.
    Store(StoreEntry),
}

impl KeyOrigin {
    pub(super) const ALL: &'static [Self] = &[
        Self::Current,
        Self::Next(KeyHome::File),
        Self::Next(KeyHome::Store),
        Self::File,
        Self::Store(StoreEntry::Own),
        Self::Store(StoreEntry::AsTyped),
        Self::Store(StoreEntry::Unscoped),
        Self::Store(StoreEntry::Legacy),
    ];

    /// Key of this origin, and the source it was found in.
    pub(super) fn read(self) -> SshCliResult<(Option<PrimaryKey>, KeySource)> {
        Ok(match self {
            Self::Current => load_primary_key()?,
            Self::Next(home @ KeyHome::File) => (home.read_next()?, KeySource::XdgFile),
            Self::Next(home @ KeyHome::Store) => (home.read_next()?, KeySource::Keyring),
            Self::File => (read_key_file(&secrets_key_path()?)?, KeySource::XdgFile),
            Self::Store(entry) => (entry.read()?, KeySource::Keyring),
        })
    }
}

/// How a registry was opened. It names the key and never holds it.
pub(crate) type OpenedBy = (KeyOrigin, KeySource);

/// Times the registry and its keys are read: a rotation that finishes between the two
/// makes the first reading fail and the second one work.
const READ_PASSES: usize = 2;

/// Runs `read` with each key of the profile until the sealed values open.
///
/// `read` must fetch the text itself, because each attempt starts over. The second value
/// is `None` when nothing was sealed. Nothing is ever promoted or deleted here.
///
/// # Errors
/// The error of `read`, or of the key that should have opened the values.
/// [`missing_key`] when every place answered that it has none. [`SshCliError::Unavailable`]
/// when only a store that does not answer may have it, or when `--use-keyring` selects one.
pub(crate) fn open_sealed<T>(
    mut read: impl FnMut() -> SshCliResult<T>,
) -> SshCliResult<(T, Option<OpenedBy>)> {
    // Without a key first: most reads need none, and asking the OS store costs a D-Bus trip.
    if let Ok(value) = attempt(None, &mut read)? {
        return Ok((value, None));
    }
    let mut failure = missing_key();
    // A wrong `--secrets-key-file` must be reported, not worked around.
    let origins = if explicit_key_file().is_some() {
        &KeyOrigin::ALL[..1]
    } else {
        refuse_env_key()?;
        KeyOrigin::ALL
    };
    for _ in 0..READ_PASSES {
        let mut first_error = None;
        for origin in origins {
            let error = match origin.read() {
                Ok((None, _)) => continue,
                Ok((key, source)) => match attempt(key, &mut read)? {
                    Ok(value) => return Ok((value, Some((*origin, source)))),
                    Err(e) => e,
                },
                Err(e) => e,
            };
            first_error.get_or_insert(error);
        }
        if let Some(error) = first_error {
            failure = error;
        }
    }
    // The key may be in the silent store, so a `secrets.key` that did not open says little.
    require_requested_store()?;
    Err(failure)
}

/// Error of sealed values whose key is nowhere, although every place was asked.
///
/// Repeating never helps, unlike with a store that does not answer. A new key would not
/// open them, so the way out is the key that sealed them.
pub(super) fn missing_key() -> SshCliError {
    match secrets_key_path() {
        Ok(path) => SshCliError::Config(format!(
            "stored secrets are encrypted and this profile has no primary-key; restore {} or pass \
             --secrets-key-file PATH",
            path.display()
        )),
        Err(e) => e,
    }
}

/// One reading with one key. The inner error means that a sealed value did not open.
fn attempt<T>(
    key: Option<PrimaryKey>,
    read: impl FnOnce() -> SshCliResult<T>,
) -> SshCliResult<Result<T, SshCliError>> {
    let (result, scope) = run_in_scope(Scope::new(ScopedKey::Fixed(key)), read);
    let unopened = scope.is_some_and(|s| s.unopened);
    match result {
        Err(e) if unopened => Ok(Err(e)),
        other => other.map(Ok),
    }
}

/// Runs `write` with one key for every secret it seals.
///
/// Without `key`, the first secret resolves the profile key and creates it when needed.
///
/// # Errors
/// The typed error of that resolution, or of a secret that cannot be stored.
pub(crate) fn seal<T>(key: Option<PrimaryKey>, write: impl FnOnce() -> T) -> SshCliResult<T> {
    let key = match key {
        Some(key) => ScopedKey::Fixed(Some(key)),
        None => ScopedKey::OnFirstUse,
    };
    let (value, scope) = run_in_scope(Scope::new(key), write);
    match scope.and_then(|s| s.failure) {
        Some(typed) => Err(typed),
        None => Ok(value),
    }
}

/// Registry read by this process, and what opened it.
///
/// Only the origin stays here: a tunnel lives for hours, and the key must not.
static OPENED: Mutex<Option<(PathBuf, OpenedBy)>> = Mutex::new(None);

/// Records what opened `registry`; `None` when it had nothing sealed.
pub(crate) fn remember_opened(registry: &Path, opened: Option<OpenedBy>) {
    *lock_global(&OPENED) = opened.map(|opened| (registry.to_path_buf(), opened));
}

fn opened_by(registry: &Path) -> Option<OpenedBy> {
    match lock_global(&OPENED).as_ref() {
        Some((path, opened)) if path == registry => Some(*opened),
        _ => None,
    }
}

/// Source of the key that opened `registry` in this process, without reading it again.
pub(crate) fn opened_source(registry: &Path) -> Option<KeySource> {
    opened_by(registry).map(|(_, source)| source)
}

/// Key that opened `registry` in this process, or `None` when nothing in it was sealed.
///
/// # Errors
/// Returns the error of reading that key again, [`missing_key`] when it is gone, and
/// [`SshCliError::Unavailable`] when another place answered instead of the store. `None`
/// there would make the save seal with another key.
pub(crate) fn opened_key(registry: &Path) -> SshCliResult<Option<PrimaryKey>> {
    let Some((origin, source)) = opened_by(registry) else {
        return Ok(None);
    };
    match origin.read()? {
        (Some(key), found) if found == source => Ok(Some(key)),
        (Some(_), _) => Err(SshCliError::unavailable(UnavailableService::Keyring)),
        (None, _) => Err(missing_key()),
    }
}

/// Same as [`opened_key`], for a save of the registry.
///
/// # Errors
/// Same as [`opened_key`], and the errors of [`require_requested_store`].
pub(crate) fn opened_key_for_save(registry: &Path) -> SshCliResult<Option<PrimaryKey>> {
    let key = opened_key(registry)?;
    if key.is_some() {
        require_requested_store()?;
    }
    Ok(key)
}
