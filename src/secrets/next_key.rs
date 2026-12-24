// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! The staged key of a rotation: `secrets.key.next`, or a second entry of the OS store.
//!
//! At every instant some key on disk or in the store opens the registry. The new key is
//! therefore staged before the registry is saved with it, and the old one goes away only
//! after that. A staged key never leaves the store it is bound to.

use super::aead::decrypt_secret;
use super::key_scope::KeyOrigin;
use super::keyring_store::{
    delete_key_from_keyring, delete_next_from_keyring, read_keyring, read_next_from_keyring,
    write_key_to_keyring, write_next_to_keyring,
};
use super::{
    generate_hex_key, keyring_requested, parse_hex_key, read_key_file, secrets_key_path,
    write_key_file, PrimaryKey, SecretContext, KEY_FILE_NAME,
};
use crate::constants::CONFIG_FILE_EXTENSION;
use crate::errors::{SshCliError, SshCliResult};
use crate::fs_perm::{own_link_target, remove_if_present, sync_parent_dir};
use std::path::{Path, PathBuf};
use zeroize::{Zeroize, Zeroizing};

/// Suffix that turns the name of the key file into the name of the staged one.
const NEXT_SUFFIX: &str = ".next";

/// What every sealed value starts with, whatever its version.
pub(super) const SEALED_PREFIX: &str = "sshcli-enc:";

/// Path of the staged key file.
pub(crate) fn next_key_path() -> SshCliResult<PathBuf> {
    Ok(secrets_key_path()?.with_file_name(format!("{KEY_FILE_NAME}{NEXT_SUFFIX}")))
}

/// Where a profile keeps its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyHome {
    /// `secrets.key` in the configuration folder.
    File,
    /// Keyring of the operating system.
    Store,
}

impl KeyHome {
    /// Key staged in this home.
    pub(super) fn read_next(self) -> SshCliResult<Option<PrimaryKey>> {
        match self {
            Self::File => read_key_file(&next_key_path()?),
            Self::Store => read_next_from_keyring(),
        }
    }

    /// Creates a key and stages it, leaving the key in use alone.
    ///
    /// # Errors
    /// Returns an error when the key cannot be generated or stored.
    pub(crate) fn stage(self) -> SshCliResult<PrimaryKey> {
        let hex = Zeroizing::new(generate_hex_key()?);
        match self {
            Self::File => write_key_file(&next_key_path()?, &hex, true)?,
            Self::Store => write_next_to_keyring(&hex)?,
        }
        parse_hex_key(&hex).map_err(|_| SshCliError::software("key_encoding"))
    }

    /// Puts the staged `key` in use and retires every other key of the profile.
    ///
    /// The staged entry of the store goes last: while an old `secrets.key` exists it
    /// answers first, and only the staged entry still opens the registry.
    ///
    /// # Errors
    /// Returns an error when the promotion or the retirement fails. The staged key, or
    /// the promoted one, still opens the registry.
    pub(crate) fn promote(self, key: &PrimaryKey) -> SshCliResult<()> {
        let key_path = secrets_key_path()?;
        let folder = key_path.parent().unwrap_or_else(|| Path::new("."));
        match self {
            Self::File => {
                std::fs::rename(next_key_path()?, &key_path)?;
                sync_parent_dir(folder);
                retire_store()?;
            }
            Self::Store => {
                write_key_to_keyring(&to_hex(key))?;
                remove_if_present(&key_path)?;
                sync_parent_dir(folder);
                Self::File.discard_next();
            }
        }
        Self::Store.discard_next();
        Ok(())
    }

    /// Drops a staged key that opens nothing. A leftover is harmless, so a failure only logs.
    pub(crate) fn discard_next(self) {
        let dropped = match self {
            Self::File => next_key_path().and_then(|path| remove_if_present(&path)),
            Self::Store => delete_next_from_keyring(),
        };
        if let Err(e) = dropped {
            tracing::debug!(err = %e, home = ?self, "staged key not removed");
        }
    }
}

/// Promotes a staged key when it is the one that opened the registry.
///
/// Without this, a second rotation after a cut one would overwrite the only key that
/// opens the registry. A silent store is skipped only when the new key goes to the file,
/// because then nothing is staged over what the store may hold.
///
/// # Errors
/// Returns the errors of reading a staged key and of [`KeyHome::promote`].
pub(crate) fn finish_cut_rotation(opened: &PrimaryKey) -> SshCliResult<()> {
    for home in [KeyHome::File, KeyHome::Store] {
        let next = absent_when_unreachable(home.read_next(), None)?;
        if next.is_some_and(|next| *next == **opened) {
            tracing::info!(?home, "finishing a key rotation that was cut in the middle");
            return home.promote(opened);
        }
    }
    Ok(())
}

/// True when some sealed value of `text` opens with `key`.
#[must_use]
pub(crate) fn sealed_with(text: &str, key: &PrimaryKey) -> bool {
    text.match_indices(SEALED_PREFIX).any(|(start, _)| {
        let rest = &text[start..];
        let end = rest
            .find(|c: char| {
                !(c.is_ascii_alphanumeric() || matches!(c, '-' | ':' | '+' | '/' | '='))
            })
            .unwrap_or(rest.len());
        decrypt_secret(key, &rest[..end], SecretContext::unbound())
            .map(|mut plain| plain.zeroize())
            .is_ok()
    })
}

/// Refuses a rotation that would leave the old key at the other end of a link.
///
/// A rotation replaces or removes `secrets.key` by name, so the target of a link keeps the
/// old key, and whatever makes the link again locks the registry. A registry saved through
/// a link would also stop opening beside the key of its own folder.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] naming the file, or the error of following the link.
pub(crate) fn refuse_key_behind_link(registry: &Path) -> SshCliResult<()> {
    let key_path = secrets_key_path()?;
    if key_path.is_symlink() {
        return Err(SshCliError::InvalidArgument(format!(
            "{} is a link, and what it points to would keep the old key; put the file itself \
             there, then rotate",
            key_path.display()
        )));
    }
    let Some(target) = own_link_target(registry)? else {
        return Ok(());
    };
    if let Some(beside) = foreign_key_beside(&target)? {
        return Err(SshCliError::InvalidArgument(format!(
            "the registry is a link to {}, and {} would keep the old key; remove that key or \
             the link, then rotate",
            target.display(),
            beside.display()
        )));
    }
    Ok(())
}

/// Refuses to put the first sealed secret where the key of that folder does not open it.
///
/// `target` is the file behind the link that the registry is, and `text` is what it is
/// about to hold. It opens beside its own key only while nothing in it is sealed.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] naming both files, or the error of reading `target`.
pub(crate) fn refuse_first_seal_behind_link(target: &Path, text: &str) -> SshCliResult<()> {
    if !text.contains(SEALED_PREFIX) {
        return Ok(());
    }
    let Some(beside) = foreign_key_beside(target)? else {
        return Ok(());
    };
    // It may hold plaintext secrets.
    let current = crate::paths::read_text_capped(target, crate::paths::MAX_CONFIG_TOML_BYTES)
        .map(Zeroizing::new)
        .map_err(|e| SshCliError::Io(e).at_path("cannot read the registry", target))?;
    // A key that cannot be read opens nothing.
    let opens = |key: Option<PrimaryKey>| key.is_some_and(|key| sealed_with(text, &key));
    if current.contains(SEALED_PREFIX) || read_key_file(&beside).is_ok_and(opens) {
        return Ok(());
    }
    Err(SshCliError::InvalidArgument(format!(
        "the registry is a link to {}, and {} would not open the secret; use the folder of \
         that file, or remove that key",
        target.display(),
        beside.display()
    )))
}

/// Key file in the folder of `target`, unless it is the one this profile uses.
fn foreign_key_beside(target: &Path) -> SshCliResult<Option<PathBuf>> {
    let beside = target.with_file_name(KEY_FILE_NAME);
    let is_ours = std::fs::canonicalize(secrets_key_path()?)
        .is_ok_and(|ours| std::fs::canonicalize(&beside).is_ok_and(|other| other == ours));
    let is_foreign = !is_ours && std::fs::symlink_metadata(&beside).is_ok();
    Ok(is_foreign.then_some(beside))
}

/// Refuses a rotation that would leave another registry of the folder without its key.
///
/// The key belongs to the folder, and a rotation seals only the registry it was asked for.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] naming the other file, or the I/O error that kept the
/// folder from being checked.
pub(crate) fn refuse_key_shared_with_sibling(
    registry: &Path,
    opened: Option<&PrimaryKey>,
) -> SshCliResult<()> {
    let folder = registry
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(SshCliError::Io(e)),
    };
    // The save replaces a link of somebody else, so what it points to keeps the old key.
    let own_file = if registry.is_symlink() {
        own_link_target(registry)?
    } else {
        std::fs::canonicalize(registry).ok()
    };
    let mut known_keys = None;
    for entry in entries {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some(CONFIG_FILE_EXTENSION)
            || path.file_name() == registry.file_name()
            || !path.is_file()
            || (own_file.is_some() && std::fs::canonicalize(&path).ok() == own_file)
        {
            continue;
        }
        let text = match crate::paths::read_text_capped(&path, crate::paths::MAX_CONFIG_TOML_BYTES)
        {
            Ok(text) => text,
            // Too big or not text: no registry of this program.
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => continue,
            Err(e) => return Err(SshCliError::Io(e).at_path("cannot check the key of", &path)),
        };
        if !text.contains(SEALED_PREFIX) {
            continue;
        }
        let keys = known_keys.get_or_insert_with(|| every_known_key(opened));
        if keys.iter().any(|key| sealed_with(&text, key)) {
            return Err(SshCliError::InvalidArgument(format!(
                "{} is sealed with the same primary-key and would stop opening; move it to its \
                 own folder together with a copy of {KEY_FILE_NAME}, then rotate",
                path.display()
            )));
        }
    }
    Ok(())
}

/// Every key that can be read now. One that cannot be read opens nothing.
fn every_known_key(opened: Option<&PrimaryKey>) -> Vec<PrimaryKey> {
    let mut keys: Vec<PrimaryKey> = opened.into_iter().cloned().collect();
    keys.extend(
        KeyOrigin::ALL
            .iter()
            .filter_map(|origin| origin.read().ok().and_then(|(key, _)| key)),
    );
    keys
}

/// Deletes the entry of the store after the key moved to the file.
///
/// A store that does not answer cannot be where the key came from.
fn retire_store() -> SshCliResult<()> {
    if let Err(SshCliError::Unavailable { .. }) = read_keyring() {
        tracing::debug!("keyring not reachable; no entry to retire");
        return Ok(());
    }
    delete_key_from_keyring()
}

/// `absent` in place of a store that did not answer, unless the store was asked for.
///
/// Without `--use-keyring`, a machine that has no store keeps its key in the file. With
/// it, the store may hold the key in use, so its silence is an error.
pub(super) fn absent_when_unreachable<T>(read: SshCliResult<T>, absent: T) -> SshCliResult<T> {
    match read {
        Err(SshCliError::Unavailable { .. }) if !keyring_requested() => Ok(absent),
        other => other,
    }
}

fn to_hex(key: &PrimaryKey) -> Zeroizing<String> {
    use std::fmt::Write;
    let mut hex = Zeroizing::new(String::with_capacity(crate::constants::PRIMARY_KEY_HEX_LEN));
    for byte in key.iter() {
        // Writing to a `String` cannot fail.
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}
