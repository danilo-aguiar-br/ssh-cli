// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! mTLS client identity store under XDG `tls/mtls/<name>/`.

use std::path::{Path, PathBuf};

use rustls::sign::CertifiedKey;

use super::paths::{cert_pem_path, key_pem_path, mtls_identity_dir, write_pem_pair};
use super::pem::{
    load_cert_chain, load_private_key, parse_cert_chain, parse_private_key, read_pem,
};
use crate::errors::{SshCliError, SshCliResult};

/// Named mTLS client identity on disk.
#[derive(Debug, Clone)]
pub struct MtlsIdentity {
    /// Logical name (XDG leaf).
    pub name: String,
    /// Absolute path to certificate chain PEM.
    pub cert_path: PathBuf,
    /// Absolute path to private key PEM.
    pub key_path: PathBuf,
}

/// Imports PEM cert+key into XDG as identity `name` (overwrites).
///
/// # Errors
/// Returns an error when the identity name is invalid, when either PEM file cannot be read
/// or parsed, when the key does not belong to the certificate, or when the identity
/// directory cannot be created or written.
pub fn mtls_import(
    config_override: Option<&Path>,
    name: &str,
    cert_src: &Path,
    key_src: &Path,
) -> SshCliResult<MtlsIdentity> {
    let dir = mtls_identity_dir(config_override, name)?;
    // Each file is read once, so the bytes that were checked are the bytes that are kept.
    let cert_pem = read_pem(cert_src)?;
    let key_pem = read_pem(key_src)?;
    let chain = parse_cert_chain(cert_src, &cert_pem)?;
    let key = parse_private_key(key_src, &key_pem)?;
    // `from_der` accepts a pair it cannot compare, so `keys_match` has to say yes as well.
    CertifiedKey::from_der(chain, key, &rustls::crypto::aws_lc_rs::default_provider())
        .and_then(|pair| pair.keys_match())
        .map_err(|e| {
            SshCliError::InvalidArgument(format!(
                "private key {} cannot be used with certificate {}: {e}",
                key_src.display(),
                cert_src.display()
            ))
        })?;

    write_pem_pair(&dir, &cert_pem, &key_pem)?;

    Ok(MtlsIdentity {
        name: name.to_owned(),
        cert_path: cert_pem_path(&dir),
        key_path: key_pem_path(&dir),
    })
}

/// Lists imported mTLS identity names.
///
/// # Errors
/// Returns an error when the TLS root cannot be resolved or its identity directory cannot
/// be read.
pub fn mtls_list(config_override: Option<&Path>) -> SshCliResult<Vec<String>> {
    let root =
        super::paths::resolve_tls_root(config_override)?.join(crate::constants::TLS_MTLS_DIR_NAME);
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    let unreadable = |e| SshCliError::Io(e).at_path("list", &root);
    for entry in std::fs::read_dir(&root).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            if let Some(n) = entry.file_name().to_str() {
                let cert = cert_pem_path(&entry.path());
                let key = key_pem_path(&entry.path());
                if cert.is_file() && key.is_file() {
                    names.push(n.to_owned());
                }
            }
        }
    }
    names.sort();
    Ok(names)
}

/// Shows paths for one identity.
///
/// # Errors
/// Returns `SshCliError::FileNotFound` when the identity lacks a certificate or key file,
/// and an error when either PEM file fails to parse.
pub fn mtls_show(config_override: Option<&Path>, name: &str) -> SshCliResult<MtlsIdentity> {
    let dir = mtls_identity_dir(config_override, name)?;
    let cert_path = cert_pem_path(&dir);
    let key_path = key_pem_path(&dir);
    if !cert_path.is_file() || !key_path.is_file() {
        return Err(SshCliError::FileNotFound(format!(
            "mTLS identity '{name}' not found under {}",
            dir.display()
        )));
    }
    // Parse to ensure integrity.
    let _ = load_cert_chain(&cert_path)?;
    let _ = load_private_key(&key_path)?;
    Ok(MtlsIdentity {
        name: name.to_owned(),
        cert_path,
        key_path,
    })
}

/// Removes an identity directory.
///
/// # Errors
/// Returns `SshCliError::FileNotFound` when the identity does not exist, and an error when
/// the directory cannot be removed.
pub fn mtls_remove(config_override: Option<&Path>, name: &str) -> SshCliResult<()> {
    let dir = mtls_identity_dir(config_override, name)?;
    if !dir.exists() {
        return Err(SshCliError::FileNotFound(format!(
            "mTLS identity '{name}' not found"
        )));
    }
    std::fs::remove_dir_all(&dir).map_err(|e| SshCliError::Io(e).at_path("remove", &dir))
}

/// Resolves mTLS paths: either explicit paths or an XDG identity name.
///
/// # Errors
/// Returns the errors of [`mtls_show`] when `identity` names a missing or unreadable
/// identity.
pub fn resolve_mtls_paths(
    config_override: Option<&Path>,
    identity: Option<&str>,
    cert: Option<&Path>,
    key: Option<&Path>,
) -> SshCliResult<(Option<PathBuf>, Option<PathBuf>)> {
    if let Some(id) = identity {
        let show = mtls_show(config_override, id)?;
        return Ok((Some(show.cert_path), Some(show.key_path)));
    }
    Ok((cert.map(Path::to_path_buf), key.map(Path::to_path_buf)))
}
