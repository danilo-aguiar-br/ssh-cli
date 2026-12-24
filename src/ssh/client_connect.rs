// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SSH-01/04/16: connect + auth chain (SRP extract from monolith client_real).
#![forbid(unsafe_code)]
//! Authenticated SSH dial: TCP/TLS → host-key TOFU → publickey/agent/password.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use russh::client::{AuthResult, Handle};
use secrecy::ExposeSecret;

use crate::errors::{SshCliError, SshCliResult};
use crate::ssh::client_handler::{
    new_host_key_outcome, take_host_key_error, ClientHandler, ForwardedSource, HostKeyOutcome,
    SessionEnd,
};
use crate::ssh::connection::ConnectionConfig;
use crate::ssh::remote_platform::ServerKind;
use crate::ssh::sftp_session::under_timeout;

/// Result of a successful connect+auth (session handle + config + host-key outcome slot).
pub(crate) struct AuthenticatedSession {
    pub session: russh::client::Handle<ClientHandler>,
    pub cfg: ConnectionConfig,
    /// Kept so Drop/debug paths can inspect (usually empty after success).
    // Read through `take_host_key_error` rather than directly; the field keeps the
    // shared handle alive for the lifetime of the session.
    #[allow(dead_code)]
    pub host_key_outcome: HostKeyOutcome,
    /// Inbound `forwarded-tcpip` channels for `tunnel --reverse` (G-TUN-R01).
    pub forwarded: ForwardedSource,
    /// Address of the reverse tunnel, to be filled before asking the server for one.
    pub reverse_bind: Arc<OnceLock<String>>,
    /// Server family announced during the handshake.
    pub server_kind: ServerKind,
}

/// Connect, verify host key, authenticate. Full flow honors `timeout_ms` and the stop
/// signal.
pub(crate) async fn connect_authenticated(
    cfg: ConnectionConfig,
) -> SshCliResult<AuthenticatedSession> {
    cfg.validate()?;

    let timeout = Duration::from_millis(cfg.timeout_ms.get());
    let host = cfg.host.clone();
    let port = cfg.port.get();
    let username = cfg.username.as_str().to_owned();
    let secure_password = cfg.password.clone();
    let key_path = cfg.key_path.clone();
    let key_passphrase = cfg.key_passphrase.clone();
    let use_agent = cfg.use_agent;
    let agent_socket = cfg.resolved_agent_socket();
    let host_key_outcome = new_host_key_outcome();
    // Bounded: the *server* decides how fast forwarded channels arrive, so an
    // unbounded queue would be remote-controlled memory growth. When it fills, the
    // handler rejects over the wire instead of buffering.
    let (forwarded_tx, forwarded_rx) =
        tokio::sync::mpsc::channel(crate::constants::REVERSE_FORWARD_QUEUE_DEPTH);
    let handler = ClientHandler::new(&cfg, Arc::clone(&host_key_outcome), forwarded_tx);
    let server_kind_slot = handler.server_kind_slot();
    let session_end = handler.session_end_slot();
    let reverse_bind = handler.reverse_bind_slot();
    let outcome_for_err = Arc::clone(&host_key_outcome);

    let client_config = crate::ssh::connect::build_ssh_client_config(timeout);

    tracing::info!(
        host = %host,
        port,
        username = %username,
        timeout_ms = cfg.timeout_ms.get(),
        has_key = key_path.is_some(),
        use_agent,
        "starting SSH connection"
    );

    let tls_opts = cfg.tls.clone();
    let session = under_timeout(cfg.timeout_ms.get(), async move {
        let mut session = if let Some(ref tls) = tls_opts {
            #[cfg(feature = "tls")]
            {
                let tls_stream = crate::tls::dial_tls(host.as_str(), port, tls).await?;
                // `dial_tls` sets TCP_NODELAY but not SO_KEEPALIVE: here only the SSH
                // keepalives of the client config find a dead peer.
                russh::client::connect_stream(client_config, tls_stream, handler)
                    .await
                    .map_err(|e| map_connect_err(e, &outcome_for_err, "SSH-over-TLS handshake failed"))?
            }
            #[cfg(not(feature = "tls"))]
            {
                let _ = tls;
                return Err(SshCliError::InvalidArgument(
                    "TLS requested but feature `tls` is disabled; rebuild with default features"
                        .into(),
                ));
            }
        } else {
            let socket = crate::ssh::connect::dial_ssh(host.as_str(), port).await?;
            russh::client::connect_stream(client_config, socket, handler)
                .await
                .map_err(|e| map_connect_err(e, &outcome_for_err, "TCP/handshake failed"))?
        };

        // Auth chain: file key → agent → password (G-SSH-04/16).
        let mut authenticated = false;
        let mut auth_method = "none";
        let mut agent_problem = None;

        if let Some(ref kp) = key_path {
            let key_path_owned = kp.as_path().to_path_buf();
            let mut pass = key_passphrase
                .as_ref()
                .map(|s| s.expose_secret().to_string());
            let pass_for_load = pass.take();
            let key_result = tokio::task::spawn_blocking(move || {
                use zeroize::Zeroize;
                let result =
                    crate::ssh::key_material::load_secret_key_checked(&key_path_owned, pass_for_load.as_deref());
                let mut pass_drop = pass_for_load;
                if let Some(ref mut p) = pass_drop {
                    p.zeroize();
                }
                result
            })
            .await
            .map_err(|e| {
                SshCliError::SshAuthentication(format!("key load task failed for {kp}: {e}"))
            })??;

            let hash = if key_result.algorithm().is_rsa() {
                rsa_hash(&mut session, &session_end).await?
            } else {
                None
            };
            let answer = session
                .authenticate_publickey(
                    username.clone(),
                    russh::keys::PrivateKeyWithHashAlg::new(Arc::new(key_result), hash),
                )
                .await;
            authenticated = accepted(&mut session, answer, &session_end).await?;
            if authenticated {
                auth_method = "publickey";
            } else {
                tracing::warn!(host = %host, "key auth rejected; trying agent/password if configured");
            }
            // G-SSH-18: PrivateKey Arc dropped with authenticate_publickey stack.
        }

        if !authenticated && use_agent {
            let socket = agent_socket.as_ref();
            match try_agent_auth(&mut session, &username, socket, &session_end).await? {
                AgentOutcome::Accepted => {
                    authenticated = true;
                    auth_method = "agent";
                }
                AgentOutcome::Refused => {
                    tracing::warn!(host = %host, "agent auth did not succeed");
                }
                AgentOutcome::Unusable(problem) => {
                    tracing::warn!(host = %host, %problem, "agent auth error; continuing fallback");
                    agent_problem = Some(problem);
                }
            }
        }

        let has_password = !secure_password.expose_secret().is_empty();
        if !authenticated && has_password {
            let answer = session
                .authenticate_password(username.clone(), secure_password.expose_secret())
                .await;
            authenticated = accepted(&mut session, answer, &session_end).await?;
            if authenticated {
                auth_method = "password";
            }
        }

        if !authenticated {
            tracing::warn!(host = %host, username = %username, "SSH authentication rejected");
            return Err(match agent_problem {
                None => SshCliError::AuthenticationFailed,
                Some(problem) if key_path.is_some() || has_password => {
                    SshCliError::SshAuthentication(format!(
                        "{problem}; the server refused the other credentials"
                    ))
                }
                Some(problem) => SshCliError::SshAuthentication(problem),
            });
        }

        tracing::info!(auth_method, "SSH authentication succeeded");
        Ok::<_, SshCliError>(session)
    })
    .await?;

    tracing::info!("SSH connection authenticated successfully");
    Ok(AuthenticatedSession {
        session,
        cfg,
        host_key_outcome,
        forwarded: forwarded_rx,
        reverse_bind,
        server_kind: server_kind_slot.get().copied().unwrap_or(ServerKind::Other),
    })
}

fn map_connect_err(e: russh::Error, outcome: &HostKeyOutcome, prefix: &str) -> SshCliError {
    // G-SSH-01: prefer typed host-key errors over generic handshake text.
    if let Some(product) = take_host_key_error(outcome) {
        return product;
    }
    match e {
        // With TLS 1.3 a server that rejects our certificate says so only after the
        // TLS handshake, when SSH already reads. russh hides the cause from `source`.
        russh::Error::IO(cause) if crate::errors::is_tls_refusal(&cause) => {
            SshCliError::tls_failure(format!("{prefix}: {cause}"), cause)
        }
        // Both lists are fixed, so the same attempt ends the same way.
        e @ russh::Error::NoCommonAlgo { .. } => {
            SshCliError::RemoteRefused(format!("{prefix}: {e}"))
        }
        e => SshCliError::ConnectionFailed(format!("{prefix}: {e}")),
    }
}

/// Whether the server took the credential.
///
/// # Errors
/// See [`auth_interrupted`], when the session ended instead of answering.
async fn accepted(
    session: &mut Handle<ClientHandler>,
    answer: Result<AuthResult, russh::Error>,
    end: &OnceLock<SessionEnd>,
) -> SshCliResult<bool> {
    match answer {
        Ok(AuthResult::Success) => Ok(true),
        // russh reports a lost session as a refusal that leaves no method to try.
        Ok(AuthResult::Failure {
            remaining_methods, ..
        }) if !session.is_closed() || !remaining_methods.is_empty() => Ok(false),
        _ => Err(auth_interrupted(session, end).await),
    }
}

/// Error for a session that ended during authentication: the credentials are only to
/// blame when the server hung up because of them, or when our key could not sign.
async fn auth_interrupted(
    session: &mut Handle<ClientHandler>,
    end: &OnceLock<SessionEnd>,
) -> SshCliError {
    // The slot is filled before the session task finishes, and that is imminent here.
    let _ = session.await;
    match end.get() {
        Some(end) if end.too_many_attempts => SshCliError::AuthenticationFailed,
        // The same key fails again, so this must not look like a connection to retry.
        Some(end) if end.own_key_failed => {
            SshCliError::SshAuthentication(format!("could not sign with the key: {}", end.detail))
        }
        Some(end) => SshCliError::ConnectionFailed(format!(
            "connection lost during authentication: {}",
            end.detail
        )),
        None => SshCliError::ConnectionFailed("connection lost during authentication".into()),
    }
}

/// Best signature hash that the server takes for RSA keys, never SHA-1.
///
/// A server that does not say what it takes, or names only SHA-1, is offered SHA-512.
/// Call it only for an RSA key: a server that says nothing makes `russh` wait 1 second.
async fn rsa_hash(
    session: &mut Handle<ClientHandler>,
    end: &OnceLock<SessionEnd>,
) -> SshCliResult<Option<russh::keys::HashAlg>> {
    match session.best_supported_rsa_hash().await {
        Ok(hash) => Ok(hash.flatten().or(Some(russh::keys::HashAlg::Sha512))),
        Err(_) => Err(auth_interrupted(session, end).await),
    }
}

/// How far the authentication through the ssh-agent got.
enum AgentOutcome {
    Accepted,
    /// The server refused every key of the agent.
    Refused,
    /// The agent could not offer its keys; the text says why.
    Unusable(String),
}

async fn try_agent_auth(
    session: &mut Handle<ClientHandler>,
    username: &str,
    socket: Option<&PathBuf>,
    end: &OnceLock<SessionEnd>,
) -> SshCliResult<AgentOutcome> {
    let Some(path) = socket else {
        return Ok(AgentOutcome::Unusable(
            "no ssh-agent socket is configured".into(),
        ));
    };

    #[cfg(any(unix, windows))]
    {
        use russh::keys::agent::client::AgentClient;

        #[cfg(unix)]
        let connected = AgentClient::connect_uds(path).await;
        #[cfg(windows)]
        let connected = AgentClient::connect_named_pipe(path.as_os_str()).await;

        let place = path.display();
        match connected {
            Ok(agent) => offer_agent_keys(session, username, agent, end).await,
            Err(russh::keys::Error::IO(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                Ok(AgentOutcome::Unusable(format!(
                    "no ssh-agent at {place}: the socket does not exist"
                )))
            }
            Err(e) => Ok(AgentOutcome::Unusable(format!(
                "cannot reach the ssh-agent at {place}: {e}"
            ))),
        }
    }

    #[cfg(not(any(unix, windows)))]
    {
        let _ = (session, username, path, end);
        Ok(AgentOutcome::Unusable(
            "ssh-agent is not supported on this platform".into(),
        ))
    }
}

/// Offers the plain keys of the agent one by one.
#[cfg(any(unix, windows))]
async fn offer_agent_keys<S>(
    session: &mut Handle<ClientHandler>,
    username: &str,
    mut agent: russh::keys::agent::client::AgentClient<S>,
    end: &OnceLock<SessionEnd>,
) -> SshCliResult<AgentOutcome>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send,
{
    use russh::keys::agent::AgentIdentity;

    let identities = match agent.request_identities().await {
        Ok(identities) => identities,
        Err(e) => {
            return Ok(AgentOutcome::Unusable(format!(
                "the ssh-agent did not list its keys: {e}"
            )))
        }
    };
    if identities.is_empty() {
        return Ok(AgentOutcome::Unusable(
            "the ssh-agent holds no keys; add one with ssh-add".into(),
        ));
    }
    let keys: Vec<russh::keys::PublicKey> = identities
        .into_iter()
        .filter_map(|identity| match identity {
            AgentIdentity::PublicKey { key, .. } => Some(key),
            AgentIdentity::Certificate { .. } => None,
        })
        .collect();
    if keys.is_empty() {
        return Ok(AgentOutcome::Unusable(
            "the ssh-agent holds only certificates, which are not supported; \
             add the plain key with ssh-add"
                .into(),
        ));
    }

    let mut hash = None;
    let mut outcome = AgentOutcome::Refused;
    for key in keys {
        // Asked once and only when an RSA key has its turn, because it may wait 1 second.
        if hash.is_none() && key.algorithm().is_rsa() {
            hash = rsa_hash(session, end).await?;
        }
        let answer = session
            .authenticate_publickey_with(username.to_owned(), key, hash, &mut agent)
            .await;
        let answer = match answer {
            Ok(answer) => Ok(answer),
            Err(russh::AgentAuthError::Send(_)) => Err(russh::Error::SendError),
            // The session stays usable, so the other keys still have their turn.
            Err(russh::AgentAuthError::Key(e)) => {
                outcome = AgentOutcome::Unusable(format!("the ssh-agent did not sign: {e}"));
                continue;
            }
        };
        if accepted(session, answer, end).await? {
            return Ok(AgentOutcome::Accepted);
        }
    }
    Ok(outcome)
}
