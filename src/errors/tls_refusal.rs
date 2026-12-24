// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe` permitted.
#![forbid(unsafe_code)]
//! Tells a TLS refusal, which repeats forever, from a connection that dropped.

use std::error::Error;

use super::SshCliError;

/// TLS errors in the chain of `err`, outermost first.
#[cfg(feature = "tls")]
fn tls_causes<'a>(err: &'a (dyn Error + 'static)) -> impl Iterator<Item = &'a rustls::Error> {
    super::transient_io::causes(err).filter_map(|cause| cause.downcast_ref::<rustls::Error>())
}

/// Whether TLS itself was refused somewhere in the chain of `err`.
///
/// A rejected certificate, an incompatible peer or an alert gives the same answer on
/// every attempt. A plain `std::io::Error` is a network failure and stays `false`.
/// Always `false` without the `tls` feature.
#[must_use]
pub fn is_tls_refusal(err: &(dyn Error + 'static)) -> bool {
    #[cfg(feature = "tls")]
    {
        tls_causes(err).any(|cause| {
            matches!(
                cause,
                rustls::Error::InvalidCertificate(_)
                    | rustls::Error::PeerIncompatible(_)
                    | rustls::Error::InvalidMessage(_)
                    | rustls::Error::NoApplicationProtocol
                    | rustls::Error::AlertReceived(_)
            )
        })
    }
    #[cfg(not(feature = "tls"))]
    {
        let _ = err;
        false
    }
}

/// Advice for a refusal whose cause has a fix of its own; `None` for any other.
///
/// The ACME commands get here too, so no text may assume a registered host. Turning TLS
/// off is only advised when the peer spoke another protocol, such as the banner of a plain
/// SSH server: said for any refusal, it would answer a forged certificate by removing the
/// check. Always `None` without the `tls` feature.
pub(super) fn refusal_advice(err: &(dyn Error + 'static)) -> Option<&'static str> {
    #[cfg(feature = "tls")]
    {
        use rustls::{CertificateError::UnknownIssuer, InvalidMessage::InvalidContentType};
        tls_causes(err).find_map(|cause| match cause {
            rustls::Error::InvalidMessage(InvalidContentType) => Some(
                "the server did not answer with TLS; check the address and the port, and only \
                 for a registered host that really does not use TLS run `vps edit NAME \
                 --no-tls`; do not retry unchanged",
            ),
            rustls::Error::InvalidCertificate(UnknownIssuer) => Some(
                "the CA that signed the server certificate is not trusted; for a registered \
                 host with a private CA, get the CA certificate from its owner, not from the \
                 server, and run `vps edit NAME --tls-ca PATH`; do not retry unchanged",
            ),
            _ => None,
        })
    }
    #[cfg(not(feature = "tls"))]
    {
        let _ = err;
        None
    }
}

impl SshCliError {
    /// TLS failure whose class follows from `cause`; `message` must already describe it.
    ///
    /// Only a refusal is attached. Any other cause is dropped on purpose: a broken pipe
    /// left in the chain would be read as our own stdout closing (exit 141).
    #[must_use]
    pub fn tls_failure(
        message: impl AsRef<str>,
        cause: impl Error + Send + Sync + 'static,
    ) -> Self {
        if is_tls_refusal(&cause) {
            Self::tls_src(message, cause)
        } else {
            Self::tls_msg(message)
        }
    }
}
