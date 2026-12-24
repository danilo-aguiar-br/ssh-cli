// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SSH-01 / G-SSH-09 / G-SSH-14: pure module — no `unsafe`.
#![forbid(unsafe_code)]
//! russh [`client::Handler`] with TOFU `known_hosts` and typed host-key errors.
//!
//! The handler is moved into `connect_stream`; product errors that cannot be
//! expressed as `russh::Error` are stashed in [`HostKeyOutcome`] for the connect
//! caller to recover after a failed handshake (G-SSH-01).

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use crate::constants::AUTH_BANNER_MAX_CHARS;
use crate::errors::SshCliError;
use crate::net::is_loopback_name;
use crate::ssh::connection::ConnectionConfig;
use crate::ssh::remote_platform::{server_kind, ServerKind};

/// Shared slot for host-key / TOFU failures observed inside the russh handler.
///
/// After `connect_stream` returns `Err`, the connect path must `take()` this
/// value so agents receive typed [`SshCliError::HostKeyChanged`] (exit `EX_NOPERM`)
/// instead of a generic handshake failure.
pub type HostKeyOutcome = Arc<Mutex<Option<SshCliError>>>;

/// Create an empty shared outcome slot.
#[must_use]
pub fn new_host_key_outcome() -> HostKeyOutcome {
    Arc::new(Mutex::new(None))
}

/// Store a product error for the connect caller (best-effort if lock is poisoned).
pub fn stash_host_key_error(outcome: &HostKeyOutcome, err: SshCliError) {
    if let Ok(mut g) = outcome.lock() {
        *g = Some(err);
    }
}

/// Take a stashed host-key error if present.
#[must_use]
pub fn take_host_key_error(outcome: &HostKeyOutcome) -> Option<SshCliError> {
    outcome.lock().ok().and_then(|mut g| g.take())
}

/// Sink for channels the **server** opens against an active reverse forward.
///
/// G-TUN-R01: `forwarded-tcpip` channels are inbound — russh delivers them to the
/// handler, which lives inside the session task and cannot be reached from the
/// tunnel loop. This bounded queue is the bridge between the two.
pub type ForwardedSink = tokio::sync::mpsc::Sender<russh::Channel<russh::client::Msg>>;

/// Receiving half of [`ForwardedSink`], held by the client.
pub type ForwardedSource = tokio::sync::mpsc::Receiver<russh::Channel<russh::client::Msg>>;

/// Why the session ended, as far as the authentication code needs to know.
pub(crate) struct SessionEnd {
    /// Text of the server or of the transport error.
    pub detail: String,
    /// The server hung up because too many credentials were refused.
    pub too_many_attempts: bool,
    /// This side could not use its own key, which ends the session.
    pub own_key_failed: bool,
}

/// russh handler with TOFU `known_hosts` (or test-only always-trust when path is absent).
pub struct ClientHandler {
    host: String,
    port: u16,
    known_hosts_path: Option<PathBuf>,
    replace_host_key: bool,
    outcome: HostKeyOutcome,
    forwarded: ForwardedSink,
    /// Address that this client asked the server to listen on; empty without a reverse
    /// tunnel.
    reverse_bind: Arc<OnceLock<String>>,
    /// A refused reverse connection was already reported, so the next ones stay quiet.
    refusal_reported: bool,
    server_kind: Arc<OnceLock<ServerKind>>,
    session_end: Arc<OnceLock<SessionEnd>>,
}

impl ClientHandler {
    /// Build a handler from connection config, outcome slot and inbound-channel sink.
    #[must_use]
    pub fn new(cfg: &ConnectionConfig, outcome: HostKeyOutcome, forwarded: ForwardedSink) -> Self {
        Self {
            host: cfg.host.as_str().to_owned(),
            port: cfg.port.get(),
            known_hosts_path: cfg.known_hosts_path.clone(),
            replace_host_key: cfg.replace_host_key,
            outcome,
            forwarded,
            reverse_bind: Arc::new(OnceLock::new()),
            refusal_reported: false,
            server_kind: Arc::new(OnceLock::new()),
            session_end: Arc::new(OnceLock::new()),
        }
    }

    /// Shared slot filled with the server family once the key exchange ends.
    ///
    /// Taken before the handler moves into the session task, which owns it from
    /// then on.
    pub(crate) fn server_kind_slot(&self) -> Arc<OnceLock<ServerKind>> {
        Arc::clone(&self.server_kind)
    }

    /// Shared slot for the address of a reverse tunnel, taken like
    /// [`Self::server_kind_slot`]. The client fills it before it asks the server to listen.
    pub(crate) fn reverse_bind_slot(&self) -> Arc<OnceLock<String>> {
        Arc::clone(&self.reverse_bind)
    }

    /// Shared slot filled when the session ends, taken like [`Self::server_kind_slot`].
    pub(crate) fn session_end_slot(&self) -> Arc<OnceLock<SessionEnd>> {
        Arc::clone(&self.session_end)
    }
}

impl russh::client::Handler for ClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        // russh hands the client either a plain host key or an OpenSSH host
        // certificate. The certificate arm is unreachable today: `Preferred::DEFAULT`
        // offers no `host_key_certificates`, so the server never presents one. It is
        // still matched exhaustively, by borrow and without a clone, and its embedded
        // key goes through the same TOFU check as a plain key. No CA is trusted here,
        // so a certificate earns exactly the trust its key would earn on its own.
        let key = match server_key {
            russh::keys::PublicKeyOrCertificate::PublicKey { key, .. } => key.key_data(),
            russh::keys::PublicKeyOrCertificate::Certificate(cert) => cert.public_key(),
        };
        let fingerprint = format!("{}", key.fingerprint(russh::keys::HashAlg::Sha256));

        // `take`: host-key check runs once per connection; move path, no clone.
        let Some(path) = self.known_hosts_path.take() else {
            // G-SSH-09: always-trust only in unit tests — product builds reject.
            #[cfg(test)]
            {
                tracing::warn!("known_hosts missing: accepting host key (test mode)");
                return Ok(true);
            }
            #[cfg(not(test))]
            {
                stash_host_key_error(
                    &self.outcome,
                    SshCliError::InvalidArgument(
                        "known_hosts_path is required for host-key verification".into(),
                    ),
                );
                tracing::error!("known_hosts path missing; rejecting host key (fail-closed)");
                return Ok(false);
            }
        };

        // G-NET: known_hosts load/save is sync FS + flock — keep it off the
        // async worker so multi-host fan-out does not stall Tokio threads.
        let host = self.host.clone();
        let port = self.port;
        let replace = self.replace_host_key;
        let outcome = tokio::task::spawn_blocking(move || {
            let mut kh = crate::ssh::known_hosts::KnownHosts::load(path)?;
            crate::ssh::known_hosts::verify_tofu(&mut kh, &host, port, &fingerprint, replace)
        })
        .await;

        match outcome {
            Ok(Ok(true)) => Ok(true),
            Ok(Ok(false)) => Ok(false),
            Ok(Err(e)) => {
                // G-SSH-01: preserve typed HostKeyChanged for the connect caller.
                stash_host_key_error(&self.outcome, e);
                tracing::error!("host key rejected");
                Ok(false)
            }
            Err(e) => {
                stash_host_key_error(
                    &self.outcome,
                    SshCliError::ConnectionFailed(format!("known_hosts task failed: {e}")),
                );
                tracing::error!(err = %e, "known_hosts task failed");
                Ok(false)
            }
        }
    }

    /// Records the server family from its identification line.
    async fn kex_done(
        &mut self,
        _shared_secret: Option<&[u8]>,
        _names: &russh::Names,
        session: &mut russh::client::Session,
    ) -> Result<(), Self::Error> {
        // Runs again on every rekey; the first value stands.
        self.server_kind
            .get_or_init(|| server_kind(session.remote_sshid()));
        Ok(())
    }

    /// Records why the session ended, which russh does not tell to a pending
    /// authentication.
    async fn disconnected(
        &mut self,
        reason: russh::client::DisconnectReason<Self::Error>,
    ) -> Result<(), Self::Error> {
        use russh::client::DisconnectReason;

        let (end, result) = match reason {
            DisconnectReason::ReceivedDisconnect(info) => {
                // OpenSSH reports this case as a plain protocol error, so only its
                // text tells.
                let too_many_attempts = matches!(
                    info.reason_code,
                    russh::Disconnect::NoMoreAuthMethodsAvailable
                ) || info
                    .message
                    .to_ascii_lowercase()
                    .contains("too many authentication failures");
                let (detail, _) =
                    crate::ssh::session_io::truncate_utf8(&info.message, AUTH_BANNER_MAX_CHARS);
                let end = SessionEnd {
                    detail: format!("the server said: {detail}"),
                    too_many_attempts,
                    own_key_failed: false,
                };
                (end, Ok(()))
            }
            DisconnectReason::Error(e) => {
                let end = SessionEnd {
                    detail: e.to_string(),
                    too_many_attempts: false,
                    // The key of the server was read before the authentication began, so
                    // only a signature of ours can fail like this during it.
                    own_key_failed: matches!(e, russh::Error::SshKey(_)),
                };
                (end, Err(e))
            }
        };
        self.session_end.get_or_init(|| end);
        result
    }

    async fn auth_banner(
        &mut self,
        banner: &str,
        _session: &mut russh::client::Session,
    ) -> Result<(), Self::Error> {
        // G-SSH-14: surface pre-auth banners for diagnostics (truncate; no secrets expected).
        //
        // A1 (remote pre-auth DoS): `banner` is server-controlled and arrives *before*
        // authentication, so it is hostile input by definition. Slicing it by byte index
        // panics whenever the cut lands inside a multi-byte character, and the release
        // profile sets `panic = "abort"` — no unwind, the whole process dies, taking a
        // multi-host fan-out down with it. Truncate on character boundaries instead.
        let (truncated, was_truncated) =
            crate::ssh::session_io::truncate_utf8(banner, AUTH_BANNER_MAX_CHARS);
        if was_truncated {
            tracing::info!(banner = %truncated, truncated = true, "SSH auth banner");
        } else {
            tracing::info!(banner = %truncated, "SSH auth banner");
        }
        Ok(())
    }

    /// Accepts a `forwarded-tcpip` channel of the reverse tunnel that this client asked for
    /// (G-TUN-R01). `russh` refuses every other kind of inbound channel by itself.
    ///
    /// A tunnel asked for on loopback serves only that machine, even when the server
    /// listens on more interfaces, as `GatewayPorts yes` makes it do. The comparison uses
    /// the address that was asked for, because the one in this message is up to the server.
    ///
    /// A full queue means nobody is draining the reverse forward, so accepting would buffer
    /// indefinitely on the peer's schedule; rejecting applies backpressure over the wire
    /// instead.
    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: russh::Channel<russh::client::Msg>,
        connected_address: &str,
        connected_port: u32,
        originator_address: &str,
        originator_port: u32,
        reply: russh::client::ChannelOpenHandle,
        _session: &mut russh::client::Session,
    ) -> Result<(), Self::Error> {
        tracing::debug!(
            connected_address,
            connected_port,
            originator_address,
            originator_port,
            "server opened forwarded-tcpip channel"
        );
        let refusal = match self.reverse_bind.get() {
            None => "no reverse tunnel was asked for",
            Some(bind) if is_loopback_name(bind) && !is_loopback_name(originator_address) => {
                "the tunnel was asked for on loopback and this connection came from outside"
            }
            Some(_) => match self.forwarded.try_reserve() {
                Ok(permit) => {
                    reply.accept().await;
                    permit.send(channel);
                    return Ok(());
                }
                Err(_) => "too many connections are waiting for the tunnel",
            },
        };
        if !std::mem::replace(&mut self.refusal_reported, true) {
            tracing::warn!(
                originator_address,
                originator_port,
                "refused a reverse tunnel connection: {refusal}"
            );
        }
        reply
            .reject(russh::ChannelOpenFailure::AdministrativelyProhibited)
            .await;
        Ok(())
    }
}
