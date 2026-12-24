// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! rustls [`ClientConfig`] construction (library-safe: no `install_default`).

use std::path::Path;
use std::sync::Arc;

use rustls::{ClientConfig, RootCertStore};

use super::pem::{load_cert_chain, load_private_key};
use super::provider::ensure_provider;
use crate::errors::{SshCliError, SshCliResult};

/// Inputs for building a shared [`ClientConfig`].
#[derive(Debug, Clone, Default)]
pub struct TlsClientOptions {
    /// Client certificate PEM path (mTLS).
    pub client_cert: Option<std::path::PathBuf>,
    /// Client private key PEM path (mTLS).
    pub client_key: Option<std::path::PathBuf>,
    /// PEM file of the only CAs to trust. `None` trusts the public ones of webpki-roots.
    pub root_ca: Option<std::path::PathBuf>,
}

/// Reads the CAs of a PEM file, which may hold several.
///
/// # Errors
/// [`SshCliError::FileNotFound`] when `path` does not exist, and
/// [`SshCliError::InvalidArgument`] when it holds no certificate or one that is not valid.
pub(super) fn load_root_store(path: &Path) -> SshCliResult<RootCertStore> {
    let mut roots = RootCertStore::empty();
    for cert in load_cert_chain(path)? {
        roots.add(cert).map_err(|e| {
            SshCliError::InvalidArgument(format!("CA certificate {}: {e}", path.display()))
        })?;
    }
    Ok(roots)
}

/// Builds an [`Arc<ClientConfig>`] with the trusted CAs and optional mTLS.
///
/// A private CA replaces the public ones: next to them, a wrong file would go unnoticed on
/// a server with a public certificate, and any public CA could still vouch for the host.
///
/// Uses the process default [`rustls::crypto::CryptoProvider`] (must be
/// installed by the binary via [`super::install_default_provider`]). Falls back
/// to installing `aws_lc_rs` once if missing (tests / embedders).
///
/// # Errors
/// Provider missing after ensure, PEM load failure, or rustls config error.
pub fn build_client_config(opts: &TlsClientOptions) -> SshCliResult<Arc<ClientConfig>> {
    ensure_provider()?;

    let roots = match &opts.root_ca {
        Some(path) => load_root_store(path)?,
        None => webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect(),
    };

    let builder = ClientConfig::builder().with_root_certificates(roots);

    let config = match (&opts.client_cert, &opts.client_key) {
        (Some(cert), Some(key)) => {
            let chain = load_cert_chain(cert)?;
            let key_der = load_private_key(key)?;
            builder.with_client_auth_cert(chain, key_der).map_err(|e| {
                SshCliError::InvalidArgument(format!(
                    "mTLS client certificate {} with key {}: {e}",
                    cert.display(),
                    key.display()
                ))
            })?
        }
        (None, None) => builder.with_no_client_auth(),
        _ => {
            return Err(SshCliError::InvalidArgument(
                "mTLS requires both client_cert and client_key".into(),
            ));
        }
    };

    Ok(Arc::new(config))
}

/// Loads only roots (no client auth) — used by unit tests / library defaults.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn root_only_config() -> SshCliResult<Arc<ClientConfig>> {
    build_client_config(&TlsClientOptions::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_only_builds() {
        let cfg = root_only_config().expect("client config");
        // ClientConfig is opaque; Arc refcount proves construction.
        assert!(Arc::strong_count(&cfg) >= 1);
    }
}
