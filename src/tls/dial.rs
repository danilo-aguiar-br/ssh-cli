// SPDX-License-Identifier: MIT OR Apache-2.0
#![forbid(unsafe_code)]
//! TCP + rustls handshake for SSH-over-TLS.

use rustls::pki_types::ServerName;
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream as TokioTlsStream;
use tokio_rustls::TlsConnector;

use super::client_config::{build_client_config, TlsClientOptions};
use super::TlsConnectOptions;
use crate::errors::{SshCliError, SshCliResult};

/// Product TLS stream type (client half over TCP).
pub type TlsStream = TokioTlsStream<TcpStream>;

/// Dials `host:port`, completes TLS with SNI/`TlsConnectOptions`, returns the stream.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] for an invalid SNI, PEM or mTLS pair, before any
/// connection. DNS/TCP failure or a failed handshake otherwise; a handshake the peer or
/// our own verification refused is not retryable.
pub async fn dial_tls(host: &str, port: u16, opts: &TlsConnectOptions) -> SshCliResult<TlsStream> {
    let server_name = ServerName::try_from(opts.sni.trim())
        .map_err(|e| SshCliError::InvalidArgument(format!("invalid TLS SNI '{}': {e}", opts.sni)))?
        .to_owned();

    let client_opts = TlsClientOptions {
        client_cert: opts.client_cert.clone(),
        client_key: opts.client_key.clone(),
        root_ca: opts.root_ca.clone(),
    };
    let config = build_client_config(&client_opts)?;
    let connector = TlsConnector::from(config);

    let tcp = crate::net::dial_tcp(host, port).await.map_err(|e| {
        SshCliError::ConnectionFailed(format!("TCP dial failed for {host}:{port}: {e}"))
    })?;
    if let Err(e) = tcp.set_nodelay(true) {
        tracing::debug!(err = %e, "set_nodelay on TLS socket failed");
    }

    tracing::info!(
        host,
        port,
        sni = %opts.sni,
        mtls = opts.client_cert.is_some(),
        private_ca = opts.root_ca.is_some(),
        "starting TLS handshake (SSH-over-TLS)"
    );

    connector.connect(server_name, tcp).await.map_err(|e| {
        SshCliError::tls_failure(format!("TLS handshake failed for {host}:{port}: {e}"), e)
    })
}
