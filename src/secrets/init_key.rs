// SPDX-License-Identifier: MIT OR Apache-2.0
// G-COMP: primary-key initialization extracted from `secrets` (SRP; line budget).
#![forbid(unsafe_code)]
//! Primary-key initialization: one key per profile, in the OS store **or** the file.
//!
//! # Why this module exists
//!
//! `secrets init` writes one of two stores. Which store answers later is decided by
//! [`super::load_primary_key`], and that order is fixed: flag, then `secrets.key`, then
//! the OS store. A write that lands in the store while a file survives therefore loses
//! every later read, silently. The guard here keeps one primary key per profile, and
//! replacing that key is a rotation, which lives in `vps::key_rotation`.

use super::keyring_store::read_next_from_keyring;
use super::next_key::next_key_path;
use super::{
    explicit_key_file, generate_hex_key, read_keyring, refuse_env_key, secrets_key_path,
    secrets_status, write_key_file, write_key_to_keyring, SecretsStatus,
};
use crate::errors::{SshCliError, SshCliResult};
use std::path::Path;
use zeroize::Zeroizing;

/// Creates the primary key of a profile that has none. **Never** prints it.
///
/// The caller holds the lock of the folder, so no other process creates one meanwhile.
///
/// # Errors
/// Returns an error when the profile already has a key, when the RNG fails, or when the
/// selected store cannot be written.
pub fn init_primary_key(use_keyring: bool) -> SshCliResult<SecretsStatus> {
    // Reading the key back would refuse too, but only after the key was written.
    if explicit_key_file().is_none() {
        refuse_env_key()?;
    }
    let path = secrets_key_path()?;
    // The guard is about the profile, not about the destination: a second key in the
    // other store would answer some reads and make every stored secret undecryptable.
    if let Some(other) = existing_source(use_keyring, &path)? {
        return Err(SshCliError::InvalidArgument(format!(
            "profile already has a primary-key in {other}; use --force to rotate it"
        )));
    }
    let hex = Zeroizing::new(generate_hex_key()?);
    if use_keyring {
        write_key_to_keyring(&hex)?;
    } else {
        write_key_file(&path, &hex, false)?;
    }
    secrets_status()
}

/// Names the place that already holds a key of this profile, in use or staged.
///
/// Returns `None` only when the profile is genuinely empty. A store that cannot be
/// reached is an error when it is the destination, because writing over a source that
/// could not be read is how a second key gets minted over a live one.
fn existing_source(use_keyring: bool, path: &Path) -> SshCliResult<Option<String>> {
    // The files come first: they answer even when the store does not.
    for file in [path.to_path_buf(), next_key_path()?] {
        // Anything with that name counts, a broken link included.
        if std::fs::symlink_metadata(&file).is_ok() {
            return Ok(Some(file.display().to_string()));
        }
    }
    match store_has_key() {
        Ok(found) => Ok(found.then(|| "the OS keyring".to_string())),
        Err(e) if use_keyring => Err(e),
        // A store that does not answer cannot confirm the profile is empty, but the
        // caller is writing to the file, so this source is not the one at risk.
        // Failing here would make `secrets init` unusable on a host with no session
        // bus, which fails on a store the caller never asked for.
        Err(e) => {
            tracing::debug!(err = %e, "keyring not reachable while checking for an existing key");
            Ok(None)
        }
    }
}

fn store_has_key() -> SshCliResult<bool> {
    Ok(read_keyring()?.is_some() || read_next_from_keyring()?.is_some())
}
