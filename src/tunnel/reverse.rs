// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe`.
#![forbid(unsafe_code)]
//! Remote-to-local forwarding for `tunnel --reverse` (G-TUN-R01).
//!
//! The direction is inverted relative to every other mode: the **server** listens
//! and this process dials. There is no local `TcpListener` here, so the "bound"
//! milestone that the deadline wrapper waits on is the server's acceptance of
//! `tcpip-forward`, not a local bind.
//!
//! # Why the allocated port must be read back
//!
//! Asking for port `0` lets the server choose, and it answers with the port it
//! actually bound. Echoing the requested `0` into the event would leave an agent
//! with nothing to connect to, which is the same class of bug `GAP-SSH-TUN-003`
//! fixed for the local ephemeral bind.

use super::{lifecycle, TunnelStats};
use crate::errors::SshCliError;
use crate::output;
use crate::ssh::client::{SshClientTrait, TunnelChannel};
use anyhow::Result;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::OwnedSemaphorePermit;
use tokio::task::JoinSet;

/// Parameters for one reverse forward.
pub struct ReverseServe {
    /// Registry name of the host, echoed into events.
    pub vps_name: String,
    /// Address the **server** is asked to bind.
    pub remote_bind: String,
    /// Port the server is asked to bind (`0` = let the server allocate).
    pub remote_port: u16,
    /// Local host that forwarded connections are delivered to.
    pub local_host: String,
    /// Local port that forwarded connections are delivered to.
    pub local_port: u16,
    /// Deadline echoed into the listening event.
    pub timeout_ms: u64,
    /// Agent-first JSON output.
    pub json: bool,
}

/// Requests a remote listener and pumps every forwarded channel to the local target.
///
/// Whatever ended the loop after that is told through `stats`, not as an error.
///
/// # Errors
/// [`SshCliError::RemoteRefused`] when the server refuses `tcpip-forward` — most
/// often `AllowTcpForwarding no`, which is a server policy this CLI cannot work
/// around and must therefore report rather than retry.
pub async fn serve(
    params: ReverseServe,
    client: Box<dyn SshClientTrait>,
    bound_flag: Option<Arc<AtomicBool>>,
    stats: Option<Arc<TunnelStats>>,
) -> Result<()> {
    let stats = stats.unwrap_or_default();
    let client: Arc<dyn SshClientTrait> = Arc::from(client);
    let ReverseServe {
        vps_name,
        remote_bind,
        remote_port,
        local_host,
        local_port,
        timeout_ms,
        json,
    } = params;

    let allocated = client
        .request_remote_forward(&remote_bind, remote_port)
        .await?;

    stats
        .effective_port
        .store(u32::from(allocated), Ordering::Release);
    if let Some(flag) = bound_flag.as_ref() {
        // The remote listener is the milestone here; publishing it is what makes
        // the deadline a *success* ending rather than a connect timeout.
        flag.store(true, Ordering::Release);
    }

    tracing::info!(
        vps = %vps_name,
        remote_bind = %remote_bind,
        allocated,
        requested = remote_port,
        local_host = %local_host,
        local_port,
        "remote listener established"
    );

    if json {
        output::print_tunnel_listening_json(
            &vps_name,
            allocated,
            &local_host,
            local_port,
            timeout_ms,
            &remote_bind,
            "reverse",
        )?;
    } else {
        let banner = crate::i18n::t(crate::i18n::Message::TunnelReverseListening {
            remote_bind: remote_bind.clone(),
            remote_port: allocated,
            local_host: local_host.clone(),
            local_port,
            vps: vps_name.clone(),
            timeout_ms,
        });
        tracing::info!("{banner}");
        output::print_human_banner(&banner);
    }

    let mut forwards = JoinSet::new();
    let forward_limit = crate::concurrency::effective_limit();
    let forward_sem = crate::concurrency::semaphore(forward_limit);

    let spawn_forward = |forwards: &mut JoinSet<()>,
                         channel: Box<dyn TunnelChannel>,
                         permit: OwnedSemaphorePermit| {
        let host = local_host.clone();
        let stats = Arc::clone(&stats);
        forwards.spawn(async move {
            let _permit = permit;
            stats.forwards_served.fetch_add(1, Ordering::Relaxed);
            if let Err(e) = deliver(channel, &host, local_port, &stats).await {
                tracing::warn!(err = %e, "reverse forward failed");
            }
        });
    };

    let mut wake = lifecycle::wake_timer();
    // Accepted, but without a permit yet; see the local loop.
    let mut waiting: Option<Box<dyn TunnelChannel>> = None;
    while !lifecycle::must_stop(client.as_ref(), &stats) {
        tokio::select! {
            incoming = client.accept_forwarded_channel(), if waiting.is_none() => {
                let Some(channel) = incoming else {
                    // No further channels can arrive. A lost session is the usual cause;
                    // anything else must not pass for a clean end either.
                    if !lifecycle::must_stop(client.as_ref(), &stats) {
                        tracing::warn!("no further forwarded channels");
                        stats.stopped_by_accept_error.store(true, Ordering::Release);
                    }
                    break;
                };
                match Arc::clone(&forward_sem).try_acquire_owned() {
                    Ok(permit) => spawn_forward(&mut forwards, channel, permit),
                    Err(_) => {
                        lifecycle::note_capacity_wait(&stats, forward_limit);
                        waiting = Some(channel);
                    }
                }
            }
            permit = crate::concurrency::acquire_owned(&forward_sem), if waiting.is_some() => {
                if let Some(channel) = waiting.take() {
                    spawn_forward(&mut forwards, channel, permit);
                }
            }
            Some(joined) = forwards.join_next() => {
                if let Err(e) = joined {
                    tracing::debug!(err = %e, "reverse forward task ended with join error");
                }
            }
            _ = wake.tick() => {}
        }
    }
    drop(waiting);

    // Best-effort teardown: a server that already dropped the session cannot
    // answer, and failing the whole run over an unacknowledged cancel would turn a
    // successful tunnel into an error at the last instant.
    if !client.is_closed() {
        let cancel = tokio::time::timeout(
            Duration::from_millis(crate::constants::REMOTE_ABORT_GRACE_MS),
            client.cancel_remote_forward(&remote_bind, allocated),
        );
        if !matches!(lifecycle::unless_forced(cancel).await, Some(Ok(Ok(())))) {
            tracing::debug!("cancel-tcpip-forward not confirmed during teardown");
        }
    }
    lifecycle::wind_down(client.as_ref(), &mut forwards).await;
    Ok(())
}

/// Dials the local target and pumps one forwarded channel into it.
async fn deliver(
    channel: Box<dyn TunnelChannel>,
    local_host: &str,
    local_port: u16,
    stats: &TunnelStats,
) -> Result<()> {
    let target = format!("{local_host}:{local_port}");
    let socket = tokio::net::TcpStream::connect(&target)
        .await
        .map_err(SshCliError::Io)?;
    stats.note_connected();
    if let Err(e) = socket.set_nodelay(true) {
        tracing::debug!(err = %e, "reverse forward set_nodelay failed");
    }
    super::pump(socket, channel, local_host, local_port).await
}
