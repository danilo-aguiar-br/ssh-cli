// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! XDG layout for TLS material (no product env for cert storage).

use std::path::{Path, PathBuf};

use crate::constants::{
    TLS_ACME_ACCOUNT_FILE_NAME, TLS_ACME_DIR_NAME, TLS_ACME_ORDER_FILE_NAME, TLS_CERT_FILE_NAME,
    TLS_DIR_NAME, TLS_KEY_FILE_NAME, TLS_MTLS_DIR_NAME,
};
use crate::errors::{SshCliError, SshCliResult};
use crate::paths::{validate_and_normalize, xdg_config_dir};

/// Private key of a pending ACME order, kept from before the request is sent.
const ACME_ORDER_KEY_FILE_NAME: &str = "order-key.json";

/// Resolves the TLS root directory under the active config dir.
///
/// Priority: explicit `config_override` (its parent when it names the `.toml` file) →
/// XDG config dir for the app.
///
/// # Errors
/// Returns an error when no XDG configuration directory can be determined.
pub fn resolve_tls_root(config_override: Option<&Path>) -> SshCliResult<PathBuf> {
    let base = if let Some(dir) = config_override {
        crate::vps::config_dir_for_override(dir)
    } else {
        xdg_config_dir()?
    };
    Ok(base.join(TLS_DIR_NAME))
}

/// Same as [`resolve_tls_root`] (alias for call-site clarity).
///
/// # Errors
/// Returns the errors of [`resolve_tls_root`].
pub fn tls_root_dir(config_override: Option<&Path>) -> SshCliResult<PathBuf> {
    resolve_tls_root(config_override)
}

/// `…/tls/mtls/<name>/`
///
/// # Errors
/// Returns `SshCliError::InvalidArgument` when `name` is not a valid identity name, and the
/// errors of [`resolve_tls_root`].
pub fn mtls_identity_dir(config_override: Option<&Path>, name: &str) -> SshCliResult<PathBuf> {
    let safe = validate_and_normalize(name)
        .map_err(|e| SshCliError::InvalidArgument(format!("invalid mTLS identity name: {e}")))?;
    Ok(resolve_tls_root(config_override)?
        .join(TLS_MTLS_DIR_NAME)
        .join(safe.as_str()))
}

/// `…/tls/acme/account.json`
///
/// # Errors
/// Returns the errors of [`resolve_tls_root`].
pub fn acme_account_path(config_override: Option<&Path>) -> SshCliResult<PathBuf> {
    Ok(resolve_tls_root(config_override)?
        .join(TLS_ACME_DIR_NAME)
        .join(TLS_ACME_ACCOUNT_FILE_NAME))
}

/// `…/tls/acme/<domain>/` — domain leaf is NFC-normalized validated name.
///
/// # Errors
/// Returns an error when `domain` is rejected by the leaf sanitizer, and the errors of
/// [`resolve_tls_root`].
pub fn acme_domain_dir(config_override: Option<&Path>, domain: &str) -> SshCliResult<PathBuf> {
    // Domains may contain dots — use a conservative sanitizer (no traversal).
    let leaf = sanitize_domain_leaf(domain)?;
    Ok(resolve_tls_root(config_override)?
        .join(TLS_ACME_DIR_NAME)
        .join(leaf))
}

/// Certificate PEM path under a domain or identity directory.
#[must_use]
pub fn cert_pem_path(dir: &Path) -> PathBuf {
    dir.join(TLS_CERT_FILE_NAME)
}

/// Private key PEM path under a domain or identity directory.
#[must_use]
pub fn key_pem_path(dir: &Path) -> PathBuf {
    dir.join(TLS_KEY_FILE_NAME)
}

/// Pending ACME order JSON path.
#[must_use]
pub fn order_json_path(dir: &Path) -> PathBuf {
    dir.join(TLS_ACME_ORDER_FILE_NAME)
}

/// Path of the private key saved for the pending ACME order.
#[must_use]
pub fn order_key_json_path(dir: &Path) -> PathBuf {
    dir.join(ACME_ORDER_KEY_FILE_NAME)
}

/// Sanitizes a DNS name for use as a single path component.
///
/// Allows letters, digits, `.`, `-`, `_`. Rejects empty, `..`, separators.
fn sanitize_domain_leaf(domain: &str) -> SshCliResult<String> {
    let d = domain.trim().to_ascii_lowercase();
    if d.is_empty() {
        return Err(SshCliError::InvalidArgument(
            "domain cannot be empty".into(),
        ));
    }
    if d.contains("..") || d.contains('/') || d.contains('\\') {
        return Err(SshCliError::InvalidArgument(format!(
            "invalid domain path leaf: {domain}"
        )));
    }
    if !d
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
    {
        return Err(SshCliError::InvalidArgument(format!(
            "domain contains forbidden characters: {domain}"
        )));
    }
    Ok(d)
}

/// Ensures directory exists with restrictive permissions on Unix.
pub(crate) fn ensure_dir(path: &Path) -> SshCliResult<()> {
    // New levels are born `0o700`; the leaf is then forced to `0o700` even when it
    // already existed, because a TLS directory holds private keys.
    if !path.is_dir() {
        crate::fs_perm::ensure_config_dir(path).map_err(|e| e.at_path("create", path))?;
    }
    // Best-effort secret dir mode (matches prior ignore-on-error chmod).
    let _ = crate::fs_perm::set_secret_dir_mode(path);
    Ok(())
}

/// Writes bytes atomically with `0o600` on Unix (ACME / mTLS private keys).
///
/// A2: the previous implementation used [`std::fs::write`], which creates the temp
/// file at `0644` under the default umask and only chmod'ed afterwards — with the
/// error discarded. That left a real window in which an ACME or mTLS private key was
/// readable by any local user. Delegates to the shared helper that creates at `0600`
/// via `O_EXCL` and propagates permission failures instead of swallowing them.
pub(crate) fn write_secret_file(path: &Path, data: &[u8]) -> SshCliResult<()> {
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }
    crate::fs_perm::write_secret_file_atomic(path, data).map_err(|e| e.at_path("write", path))
}

/// Replaces the certificate and the private key of `dir`, one right after the other.
///
/// Both files are complete on disk before the first rename, so a full disk or a denied
/// write leaves the pair in use untouched.
pub(crate) fn write_pem_pair(dir: &Path, cert_pem: &[u8], key_pem: &[u8]) -> SshCliResult<()> {
    ensure_dir(dir)?;
    let cert = stage_secret(dir, cert_pem).map_err(|e| e.at_path("write into", dir))?;
    let key = stage_secret(dir, key_pem).map_err(|e| e.at_path("write into", dir))?;
    for (staged, target) in [(cert, cert_pem_path(dir)), (key, key_pem_path(dir))] {
        staged
            .persist(&target)
            .map_err(|e| SshCliError::Io(e.error).at_path("replace", &target))?;
    }
    Ok(())
}

/// Writes `data` to a private temporary file in `dir` and flushes it to disk.
fn stage_secret(dir: &Path, data: &[u8]) -> SshCliResult<tempfile::NamedTempFile> {
    use std::io::Write;

    let mut staged = tempfile::NamedTempFile::new_in(dir)?;
    staged.write_all(data)?;
    staged.as_file().sync_all()?;
    crate::fs_perm::set_secret_file_mode(staged.path())?;
    Ok(staged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn sanitize_domain_ok() {
        assert_eq!(sanitize_domain_leaf("Example.COM").unwrap(), "example.com");
    }

    #[test]
    fn sanitize_domain_rejects_traversal() {
        assert!(sanitize_domain_leaf("../etc").is_err());
        assert!(sanitize_domain_leaf("a/b").is_err());
    }

    #[test]
    fn mtls_dir_layout() {
        let t = TempDir::new().unwrap();
        let d = mtls_identity_dir(Some(t.path()), "agent-1").unwrap();
        assert!(d.ends_with("tls/mtls/agent-1") || d.ends_with(r"tls\mtls\agent-1"));
    }
}
