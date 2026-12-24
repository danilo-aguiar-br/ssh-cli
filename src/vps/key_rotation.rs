// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! `secrets init --force`: replaces the primary key without ever losing the registry.
//!
//! The order is the whole point. At any instant, a crash included, some key on disk or in
//! the OS store opens the registry: the new key is staged, the registry is saved with it,
//! and only then the staged key takes over and the old one goes away.

use super::config_io::{ConfigFile, ConfigGuard};
use super::config_load::registry_exists;
use super::load;
use crate::errors::{SshCliError, SshCliResult};
use crate::secrets::{
    finish_cut_rotation, opened_key, refuse_key_behind_link, refuse_key_shared_with_sibling,
    sealed_with, KeyHome, PrimaryKey,
};
use std::path::Path;

/// Reads the registry a rotation will seal again, and the key that opened it.
///
/// # Errors
/// Returns an error when the registry does not open, or when another registry of the
/// folder uses the same key.
pub(super) fn read_for_rotation(path: &Path) -> SshCliResult<(ConfigFile, Option<PrimaryKey>)> {
    let file = load(path)?;
    let opened = opened_key(path)?;
    refuse_key_behind_link(path)?;
    refuse_key_shared_with_sibling(path, opened.as_ref())?;
    Ok((file, opened))
}

/// Replaces the key of the profile and returns how many hosts were sealed with the new one.
///
/// `--secrets-key-file` only opens the registry here. The new key always goes to `home`.
///
/// # Errors
/// Returns the errors of [`read_for_rotation`] and of each step. The registry still opens
/// after any of them.
pub(super) fn rotate(guard: &ConfigGuard, path: &Path, home: KeyHome) -> SshCliResult<usize> {
    let (file, opened) = read_for_rotation(path)?;
    if let Some(key) = &opened {
        finish_cut_rotation(key)?;
    }
    let next = home.stage()?;
    if registry_exists(path)? {
        if let Err(e) = guard.save_with_key(path, &file, &next) {
            settle_failed_save(path, home, &next);
            return Err(e);
        }
    }
    home.promote(&next)?;
    Ok(file.hosts.len())
}

/// Decides what to do with the staged key after a save that failed.
///
/// The save can fail after its rename, so the file on disk says which key it needs.
fn settle_failed_save(path: &Path, home: KeyHome, next: &PrimaryKey) {
    match crate::paths::read_text_capped(path, crate::paths::MAX_CONFIG_TOML_BYTES) {
        Ok(text) if sealed_with(&text, next) => {
            if let Err(e) = home.promote(next) {
                tracing::error!(err = %e, "the registry uses the staged key, which stays staged");
            }
        }
        Ok(_) => home.discard_next(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => home.discard_next(),
        Err(e) => {
            tracing::error!(
                err = %SshCliError::Io(e),
                "cannot tell which key the registry uses now; both keys were kept"
            );
        }
    }
}
