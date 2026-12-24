// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! PEM load helpers via `rustls-pki-types` [`PemObject`] (no rustls-pemfile).

use std::path::Path;

use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};

use crate::errors::{SshCliError, SshCliResult};
use crate::paths::{read_bytes_capped, MAX_PEM_FILE_BYTES};

/// Reads a PEM file chosen by the operator, up to [`MAX_PEM_FILE_BYTES`].
///
/// # Errors
/// Missing path → [`SshCliError::FileNotFound`]. Oversized file →
/// [`SshCliError::InvalidArgument`]. Any other read failure → [`SshCliError::Io`].
pub(super) fn read_pem(path: &Path) -> SshCliResult<Vec<u8>> {
    read_bytes_capped(path, MAX_PEM_FILE_BYTES).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => SshCliError::FileNotFound(path.display().to_string()),
        std::io::ErrorKind::InvalidData => SshCliError::InvalidArgument(e.to_string()),
        _ => SshCliError::Io(e).at_path("read", path),
    })
}

/// Parses the CERTIFICATE blocks of `pem`, which was read from `path`.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when the PEM is invalid or holds no certificate.
pub(super) fn parse_cert_chain(
    path: &Path,
    pem: &[u8],
) -> SshCliResult<Vec<CertificateDer<'static>>> {
    let certs = CertificateDer::pem_slice_iter(pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| {
            SshCliError::InvalidArgument(format!("parse cert in {}: {e}", path.display()))
        })?;
    if certs.is_empty() {
        return Err(SshCliError::InvalidArgument(format!(
            "no certificates in {}",
            path.display()
        )));
    }
    Ok(certs)
}

/// Parses the first private key of `pem` (PKCS#8 / RSA / SEC1), which was read from `path`.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] when the PEM is invalid or holds no private key.
pub(super) fn parse_private_key(path: &Path, pem: &[u8]) -> SshCliResult<PrivateKeyDer<'static>> {
    PrivateKeyDer::from_pem_slice(pem)
        .map_err(|e| SshCliError::InvalidArgument(format!("parse key {}: {e}", path.display())))
}

/// Loads a certificate chain from a PEM file (one or more CERTIFICATE blocks).
///
/// # Errors
/// Returns the errors of [`read_pem`] and [`parse_cert_chain`].
pub fn load_cert_chain(path: &Path) -> SshCliResult<Vec<CertificateDer<'static>>> {
    parse_cert_chain(path, &read_pem(path)?)
}

/// Loads a single private key from a PEM file (PKCS#8 / RSA / SEC1).
///
/// # Errors
/// Returns the errors of [`read_pem`] and [`parse_private_key`].
pub fn load_private_key(path: &Path) -> SshCliResult<PrivateKeyDer<'static>> {
    parse_private_key(path, &read_pem(path)?)
}
