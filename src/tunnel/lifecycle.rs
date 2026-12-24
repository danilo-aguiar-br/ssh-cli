// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe`.
#![forbid(unsafe_code)]
//! How a tunnel stops: what ends the accept loops, how they wind down and what the
//! process reports.

use super::TunnelStats;
use crate::constants::{FAN_OUT_SIGNAL_POLL_INTERVAL_MS, TUNNEL_FORWARD_DRAIN_TIMEOUT_SECS};
use crate::errors::{SshCliError, SshCliResult};
use crate::json_wire::TunnelCloseReason;
use crate::ssh::client::SshClientTrait;
use std::future::Future;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::task::JoinSet;

/// Timer that wakes an accept loop to look at [`must_stop`].
///
/// Create it outside the loop: a timer born on every pass never fires under steady
/// traffic.
pub(super) fn wake_timer() -> tokio::time::Interval {
    tokio::time::interval(Duration::from_millis(FAN_OUT_SIGNAL_POLL_INTERVAL_MS))
}

/// Whether the accept loop has to end; records why in `stats`.
pub(super) fn must_stop(client: &dyn SshClientTrait, stats: &TunnelStats) -> bool {
    if crate::signals::should_stop() {
        tracing::info!(
            force = crate::signals::is_force_exit(),
            "tunnel cancelled by signal"
        );
        stats.stopped_by_signal.store(true, Ordering::Release);
        return true;
    }
    if client.is_closed() {
        tracing::warn!("SSH session closed; the tunnel cannot go on");
        stats
            .stopped_by_session_closed
            .store(true, Ordering::Release);
        return true;
    }
    false
}

/// Counts a connection that has to wait for a permit, and announces the first one.
///
/// G-TUN-R12: a silent wait shows only as rising latency, and the operator cannot know
/// that the bottleneck is their own `--max-concurrency`.
pub(super) fn note_capacity_wait(stats: &TunnelStats, limit: usize) {
    if stats.capacity_waits.fetch_add(1, Ordering::Relaxed) == 0 {
        tracing::warn!(
            max_concurrency = limit,
            "tunnel forward concurrency saturated; new connections are queuing"
        );
    }
}

/// Runs one step of the shutdown; `None` when a second stop signal cut it short.
pub(super) async fn unless_forced<F: Future>(step: F) -> Option<F::Output> {
    tokio::pin!(step);
    let mut poll = wake_timer();
    loop {
        tokio::select! {
            output = &mut step => return Some(output),
            _ = poll.tick() => {
                if crate::signals::is_force_exit() {
                    return None;
                }
            }
        }
    }
}

/// Lets the active forwards finish for a moment, aborts the rest and says goodbye.
pub(super) async fn wind_down(client: &dyn SshClientTrait, forwards: &mut JoinSet<()>) {
    let drain = tokio::time::timeout(
        Duration::from_secs(TUNNEL_FORWARD_DRAIN_TIMEOUT_SECS),
        async { while forwards.join_next().await.is_some() {} },
    );
    if !matches!(unless_forced(drain).await, Some(Ok(()))) {
        tracing::warn!("tunnel forwards still active; aborting them");
        forwards.abort_all();
        while forwards.join_next().await.is_some() {}
    }
    let _ = unless_forced(client.disconnect()).await;
}

/// What the process reports for a tunnel that was up and ended for `reason`.
///
/// # Errors
/// [`SshCliError::SshConnection`] for a lost connection, and the original I/O error for
/// a listener that failed.
pub(super) fn outcome(stats: &TunnelStats, reason: TunnelCloseReason) -> SshCliResult<()> {
    match reason {
        TunnelCloseReason::Deadline | TunnelCloseReason::Signal => Ok(()),
        // No cause attached: a broken pipe in it would read as our own closed stdout.
        TunnelCloseReason::SessionClosed => Err(SshCliError::SshConnection(
            "the connection to the server was lost while the tunnel was open".into(),
        )),
        TunnelCloseReason::AcceptError => Err(match stats.take_accept_failure() {
            Some(e) => SshCliError::Io(e),
            None => SshCliError::SshConnection(
                "the server stopped delivering forwarded connections".into(),
            ),
        }),
    }
}
