// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! Files that keep a profile working, which no export or download may replace.

use crate::constants::{
    ACTIVE_VPS_FILE_NAME, CONFIG_FILE_NAME, KNOWN_HOSTS_FILE_NAME, LANG_PREFERENCE_FILE_NAME,
    TLS_DIR_NAME,
};
use crate::errors::{SshCliError, SshCliResult};
use crate::secrets::{
    explicit_key_file, next_key_path, registry_path, secrets_config_dir, secrets_key_path,
};
use std::path::{Component, Path, PathBuf};

/// Refuses a local destination that is a file of the profile in use.
///
/// The real files are compared, so a link, `..` or a relative path does not hide one.
/// The TLS folder is refused as a whole, even before it exists.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] for such a file, and the errors of resolving the
/// folder of the profile.
pub(crate) fn refuse_profile_destination(path: &Path) -> SshCliResult<()> {
    let folder = secrets_config_dir()?;
    let real = real_path(path);
    let is_tls_material = real_path(&folder.join(TLS_DIR_NAME))
        .is_some_and(|tls| real.as_ref().is_some_and(|real| real.starts_with(tls)));
    let is_profile_file = profile_files(&folder)?
        .iter()
        .any(|own| (real.is_some() && real_path(own) == real) || is_same_file(own, path));
    if is_tls_material || is_profile_file {
        return Err(SshCliError::InvalidArgument(format!(
            "local destination is a file of the ssh-cli profile in use: {}; choose another path",
            path.display()
        )));
    }
    Ok(())
}

/// Every file of the profile outside its TLS folder, whether it exists or not.
fn profile_files(folder: &Path) -> SshCliResult<Vec<PathBuf>> {
    let mut files = vec![registry_path()?, secrets_key_path()?, next_key_path()?];
    files.extend(explicit_key_file());
    for name in [
        CONFIG_FILE_NAME,
        KNOWN_HOSTS_FILE_NAME,
        ACTIVE_VPS_FILE_NAME,
        LANG_PREFERENCE_FILE_NAME,
    ] {
        files.push(folder.join(name));
    }
    for locked in [CONFIG_FILE_NAME, KNOWN_HOSTS_FILE_NAME] {
        files.push(folder.join(format!("{locked}.lock")));
    }
    files.push(super::config_io::save_temp_path(folder));
    Ok(files)
}

/// `path` without links or `..`. Any part of it may not exist yet.
///
/// It goes folder by folder, because a missing one is created before the file is written,
/// and a `..` after it then leads back to where it was.
fn real_path(path: &Path) -> Option<PathBuf> {
    let mut real = PathBuf::new();
    for part in std::path::absolute(path).ok()?.components() {
        match part {
            Component::ParentDir => {
                real.pop();
            }
            Component::Normal(name) => {
                real.push(name);
                if let Ok(found) = std::fs::canonicalize(&real) {
                    real = found;
                }
            }
            root => real.push(root),
        }
    }
    Some(real)
}

/// True for two names of one file, hard links included.
#[cfg(unix)]
fn is_same_file(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let id = |path: &Path| std::fs::metadata(path).ok().map(|m| (m.dev(), m.ino()));
    id(a).is_some_and(|a| id(b) == Some(a))
}

/// The standard library has no stable file identity here, so hard links are not seen.
#[cfg(not(unix))]
fn is_same_file(_: &Path, _: &Path) -> bool {
    false
}
