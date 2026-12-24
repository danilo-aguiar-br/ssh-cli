// SPDX-License-Identifier: MIT OR Apache-2.0
// No `unsafe` in this module.
#![forbid(unsafe_code)]
//! Ends a remote command that outlived its deadline or was cancelled.
//!
//! Every server gets the channel signal: TERM, then KILL. That is not enough: the login
//! user cannot signal what `sudo` or `su` started, some versions refuse the signal, and
//! a closed channel does not prove that every process ended. On OpenSSH other channels
//! of the same connection list the processes of the command, signal them by number and
//! check that none is left. Only that confirms the end; everywhere else it stays open.
//! The sibling module `remote_processes` decides which processes those are.

use std::future::Future;
use std::time::{Duration, Instant};

use russh::client::{Handle, Msg};
use russh::{ChannelMsg, Sig};

use crate::constants::{FAN_OUT_SIGNAL_POLL_INTERVAL_MS, REMOTE_ABORT_GRACE_MS};
use crate::ssh::client::{append_capped, EXEC_CAPTURE_HARD_MAX_BYTES};
use crate::ssh::client_handler::ClientHandler;
use crate::ssh::packing::{Elevation, PackedCommand};
use crate::ssh::password_gate::PasswordGate;
use crate::ssh::remote_platform::ServerKind;
use crate::ssh::remote_processes::{listing_command, once_per_process, Family, Process, Snapshot};

/// Channel that carries one remote command.
pub(crate) type ExecChannel = russh::Channel<Msg>;

/// How the abort of a remote command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AbortOutcome {
    /// No process of the command is left, or it finished before any signal went out.
    Ended,
    /// Something of the command may still be running.
    Unconfirmed,
}

/// First pause between two questions to the server, and how often the abort checks
/// whether to give up.
const POLL_INTERVAL: Duration = Duration::from_millis(FAN_OUT_SIGNAL_POLL_INTERVAL_MS);

/// Printed after the signals were sent. Its absence means that `sudo` or `su` did
/// not run the script; the status of `kill` cannot tell, because it also fails when
/// a process ended in the meantime.
const SIGNALLED_MARK: &str = "ssh-cli-signalled";

/// Ends the remote command behind `channel` and tells what is known about its end.
///
/// Takes at most three [`REMOTE_ABORT_GRACE_MS`] waits, and about one
/// [`FAN_OUT_SIGNAL_POLL_INTERVAL_MS`] after a second stop signal. The output that
/// still arrives is discarded, and so is an exit status: Windows servers report 0 for
/// a command they were told to end.
///
/// `opened` is `false` while nothing shows that the command started. The password stays
/// here then, until a listing shows the command running.
pub(crate) async fn abort_command(
    session: &Handle<ClientHandler>,
    channel: &mut ExecChannel,
    server: ServerKind,
    elevation: &Elevation,
    opened: bool,
) -> AbortOutcome {
    let mut abort = Abort {
        session,
        elevation,
        command: CommandChannel {
            channel,
            closed: false,
            lost: false,
        },
        known: Vec::new(),
        alive: Vec::new(),
        detached: Vec::new(),
        killed: Vec::new(),
        opened,
        may_elevate: opened && !matches!(elevation, Elevation::None),
        kill_sent: false,
        lists_by_number: true,
    };
    let grace = Duration::from_millis(REMOTE_ABORT_GRACE_MS);
    tokio::select! {
        biased;
        outcome = abort.run(server, grace) => outcome,
        () = time_to_give_up(session) => {
            abort.command.signal_without_waiting(Sig::KILL).await;
            AbortOutcome::Unconfirmed
        }
    }
}

/// Returns after a second stop signal, or once the connection is gone and no answer
/// can arrive.
async fn time_to_give_up(session: &Handle<ClientHandler>) {
    while !crate::signals::is_force_exit() && !session.is_closed() {
        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

/// The channel of the command being ended.
struct CommandChannel<'a> {
    channel: &'a mut ExecChannel,
    /// The server closed the channel.
    closed: bool,
    /// The connection went away without that close.
    lost: bool,
}

impl CommandChannel<'_> {
    fn note(&mut self, msg: Option<&ChannelMsg>) {
        match msg {
            Some(ChannelMsg::Close) => self.closed = true,
            Some(_) => {}
            None => self.lost = true,
        }
    }

    /// Waits for the server to close the channel; `false` when the connection is lost.
    async fn wait_closed(&mut self) -> bool {
        while !self.closed && !self.lost {
            let msg = self.channel.wait().await;
            self.note(msg.as_ref());
        }
        self.closed
    }

    /// Runs `side` while still reading this channel.
    ///
    /// A command that floods its output would otherwise fill the queue of this
    /// channel and stall the whole connection, `side` included.
    async fn alongside<F: Future>(&mut self, side: F) -> F::Output {
        tokio::pin!(side);
        loop {
            tokio::select! {
                output = &mut side => return output,
                msg = self.channel.wait(), if !self.closed && !self.lost => {
                    self.note(msg.as_ref());
                }
            }
        }
    }

    /// Pauses for `time`, or only until the server closes the channel.
    async fn pause(&mut self, time: Duration) {
        if self.closed || self.lost {
            tokio::time::sleep(time).await;
        } else if tokio::time::timeout(time, self.wait_closed()).await.is_ok() {
            tracing::debug!("remote command channel closed");
        }
    }

    /// `true` when the signal was handed to the session.
    async fn signal(&mut self, signal: Sig) -> bool {
        if self.closed || self.lost {
            return false;
        }
        if let Err(e) = self.channel.signal(signal).await {
            tracing::debug!(err = %e, "could not signal the remote command");
            self.lost = true;
        }
        !self.lost
    }

    /// Sends TERM and waits up to `patience` for the server to close the channel.
    async fn terminate(&mut self, patience: Duration) {
        let closed = async {
            self.signal(Sig::TERM).await;
            self.wait_closed().await
        };
        if tokio::time::timeout(patience, closed).await.is_err() {
            tracing::debug!("remote command did not end in time after TERM");
        }
    }

    /// Like [`Self::signal`], for when a stuck session must not hold the caller.
    async fn signal_without_waiting(&mut self, signal: Sig) -> bool {
        tokio::time::timeout(POLL_INTERVAL, self.signal(signal))
            .await
            .unwrap_or(false)
    }
}

/// One abort.
struct Abort<'a> {
    session: &'a Handle<ClientHandler>,
    elevation: &'a Elevation,
    command: CommandChannel<'a>,
    /// Every process of the command seen so far, dead or alive.
    known: Vec<Process>,
    /// Those that the last answer of the server showed alive.
    alive: Vec<Process>,
    /// Every detached process seen so far. Remembered, because once its parent is gone
    /// nothing ties it to the command any more.
    detached: Vec<Process>,
    /// Those that already got KILL.
    killed: Vec<Process>,
    /// The mark of the command arrived, if it had one. So this server runs what it is
    /// asked to, and has no terminal that would repeat the password.
    opened: bool,
    /// Signals go through `sudo` or `su`. Not while those still check the password of
    /// the command: sending it once more would count towards locking the account.
    may_elevate: bool,
    /// Some form of KILL went out.
    kill_sent: bool,
    /// `ps` accepts a list of numbers; the one of `BusyBox` does not.
    lists_by_number: bool,
}

impl Abort<'_> {
    /// Runs the abort: twice `grace` to end the command, and once more for a last KILL.
    async fn run(&mut self, server: ServerKind, grace: Duration) -> AbortOutcome {
        let end = async {
            if server == ServerKind::OpenSsh {
                self.end_by_number(grace).await
            } else {
                self.end_by_channel(grace).await
            }
        };
        let settled = tokio::time::timeout(2 * grace, end).await;
        if let Ok(Some(outcome)) = settled {
            return outcome;
        }
        if tokio::time::timeout(grace, self.kill_the_rest())
            .await
            .is_err()
        {
            tracing::debug!("the server did not answer the last KILL in time");
        }
        AbortOutcome::Unconfirmed
    }

    /// Asks the command to end where only its channel can be signalled.
    ///
    /// A channel that closes after the signal proves nothing: it says that the main
    /// process is gone, not what it left behind.
    async fn end_by_channel(&mut self, grace: Duration) -> Option<AbortOutcome> {
        let arrived = tokio::time::timeout(Duration::ZERO, self.command.wait_closed()).await;
        if matches!(arrived, Ok(true)) {
            return Some(AbortOutcome::Ended);
        }
        self.command.terminate(grace).await;
        None
    }

    /// Last attempt, for a command whose end could not be shown.
    ///
    /// The ping only makes sure that the requests left before the connection closes. It
    /// is no proof of anything, and it succeeds on a dead session too.
    async fn kill_the_rest(&mut self) {
        let through_channel =
            !self.kill_sent && self.command.signal_without_waiting(Sig::KILL).await;
        let left: Vec<Process> = self
            .alive
            .iter()
            .filter(|p| !self.killed.contains(p))
            .cloned()
            .collect();
        if !left.is_empty() && !self.kill("KILL", &left).await {
            tracing::debug!("the last KILL was refused");
        }
        if !through_channel && left.is_empty() {
            return;
        }
        let ping = self.command.alongside(self.session.send_ping()).await;
        if ping.is_err() || self.session.is_closed() {
            tracing::debug!("connection lost before the last KILL was delivered");
        }
    }

    /// Finds the processes, asks them to end, and forces what is left after `grace`.
    ///
    /// `None` when the end could not be shown and KILL is still worth sending. The
    /// caller limits the total to twice `grace`.
    async fn end_by_number(&mut self, grace: Duration) -> Option<AbortOutcome> {
        let started = Instant::now();
        let deadline = started + 2 * grace;
        let listing = side_exec(self.session, listing_command("-A"));
        tokio::pin!(listing);
        let answer = tokio::time::timeout(grace, self.command.alongside(listing.as_mut())).await;
        // Finding every process again takes about as long as this did, and the command
        // keeps that time too. Together they give it the whole `grace`.
        let patience = grace.saturating_sub(started.elapsed());
        if self.command.closed {
            // Like a command that finishes in time, what it left in the background is
            // not ours.
            return Some(AbortOutcome::Ended);
        }
        let Ok(text) = answer else {
            return self.end_late(listing, deadline).await;
        };
        let snapshot = text.as_deref().and_then(Snapshot::parse);
        let family = snapshot.and_then(|s| self.adopt(&s));
        // The channel is still open, so a listing without anybody hides the command.
        let in_sight = |f: &Family| !f.processes.is_empty() || !f.detached.is_empty();
        let Some(family) = family.filter(in_sight) else {
            // The server is not asked again: that would only delay the signals, and run
            // a forced command once more.
            self.command.terminate(grace).await;
            return None;
        };

        // One TERM per process and never through both ways: several programs take
        // the second one as an order to quit without cleaning up.
        if family.processes.is_empty() {
            self.command.signal(Sig::TERM).await;
        } else if !self.kill("TERM", &family.processes).await {
            return None;
        }
        self.wait_for_known(patience).await;
        self.finish().await
    }

    /// Continues [`Self::end_by_number`] when the first listing takes longer than
    /// `grace`.
    ///
    /// The channel carries the first TERM. The listing was asked for before it, so it
    /// may still show how the processes relate. If it never arrives, the caller runs
    /// out of time.
    async fn end_late(
        &mut self,
        listing: impl Future<Output = Option<String>>,
        deadline: Instant,
    ) -> Option<AbortOutcome> {
        self.command.signal(Sig::TERM).await;
        let text = self.command.alongside(listing).await;
        let snapshot = text.as_deref().and_then(Snapshot::parse);
        let Some(family) = snapshot.and_then(|s| self.adopt(&s)) else {
            self.command.wait_closed().await;
            return None;
        };
        if family.processes.is_empty() {
            // The server looked only after TERM, when the leader was gone already.
            // Whoever it left behind can no longer be told apart.
            return None;
        }
        self.look_again().await?;
        // The login user cannot signal what `sudo` or `su` started, so there nobody
        // counts as reached.
        let unreached: Vec<Process> = self
            .alive
            .iter()
            .filter(|p| self.may_elevate || !family.signalled_groups.contains(&p.group))
            .cloned()
            .collect();
        if !unreached.is_empty() && !self.kill("TERM", &unreached).await {
            return None;
        }
        let patience = deadline.saturating_duration_since(Instant::now()) / 2;
        self.wait_for_known(patience).await;

        // There may be no time for another whole listing, so KILL does not wait for it.
        self.look_again().await?;
        let left = self.alive.clone();
        if !left.is_empty() && !self.kill("KILL", &left).await {
            return None;
        }
        self.finish().await
    }

    /// Forces what is left until a listing of the whole server shows nobody.
    ///
    /// Only that proves the end: a process may start another right before it dies.
    /// Each process gets one KILL, because with `sudo` or `su` every further one is
    /// another login on the server. After that only time helps.
    ///
    /// An empty listing is checked against the known numbers and groups, without the
    /// names. A process that changed its program after losing its parent looks like a
    /// stranger to the listing, which must not kill it but must not call it gone either.
    async fn finish(&mut self) -> Option<AbortOutcome> {
        let mut pause = POLL_INTERVAL;
        loop {
            let snapshot = self.list("-A").await?;
            let family = self.adopt(&snapshot)?;
            if family.processes.is_empty() {
                if snapshot.has_group_of(&self.detached) {
                    return Some(AbortOutcome::Unconfirmed);
                }
                if self.command.closed {
                    let gone = !family.partial && snapshot.alive(&self.known).is_empty();
                    return Some(if gone {
                        AbortOutcome::Ended
                    } else {
                        AbortOutcome::Unconfirmed
                    });
                }
            }
            let fresh: Vec<Process> = family
                .processes
                .into_iter()
                .filter(|p| !self.killed.contains(p))
                .collect();
            if !fresh.is_empty() && !self.kill("KILL", &fresh).await {
                return None;
            }
            self.command.pause(pause).await;
            pause *= 2;
        }
    }

    /// Waits until the channel is closed and every known process is gone, for at most
    /// `patience`.
    ///
    /// The channel may close while a process with redirected output is still saving
    /// its work, so the close alone is not the end. A detached process may also hold
    /// the channel open for as long as it lives, and is not waited for.
    async fn wait_for_known(&mut self, patience: Duration) {
        let gone = async {
            if self.detached.is_empty() {
                self.command.wait_closed().await;
            }
            let mut pause = POLL_INTERVAL;
            while !self.command.lost {
                if let Some(snapshot) = self.look_again().await {
                    let nobody_else = self.command.closed || snapshot.has_group_of(&self.detached);
                    if self.alive.is_empty() && nobody_else {
                        return;
                    }
                }
                self.command.pause(pause).await;
                // Each question runs a command on the server, so they get rarer.
                pause *= 2;
            }
        };
        if tokio::time::timeout(patience, gone).await.is_err() {
            tracing::debug!("remote command did not end in time after TERM");
        }
    }

    /// Picks the processes of the command out of a listing of the whole server and
    /// remembers them. `None` when the listing proves nothing.
    fn adopt(&mut self, snapshot: &Snapshot) -> Option<Family> {
        let elevated = !matches!(self.elevation, Elevation::None);
        let family = snapshot.family(&self.known, elevated)?;
        remember(&mut self.known, &family.processes);
        remember(&mut self.detached, &family.detached);
        self.alive.clone_from(&family.processes);
        match family.elevation_passed {
            Some(passed) => self.may_elevate = elevated && passed,
            // `sudo` may be there, hidden, and still checking the password.
            None if family.partial => self.may_elevate = false,
            None => {}
        }
        Some(family)
    }

    /// Updates which known processes are alive; `None` when the server did not answer.
    /// Asks only about them where it can, which is quick on any server.
    async fn look_again(&mut self) -> Option<Snapshot> {
        let mut answer = None;
        if self.lists_by_number {
            // The shell asks about itself too: `ps` fails when it finds nobody, and
            // that must not look like an answer that never came.
            let mut selection = String::from("-p $$");
            for process in self.known.iter().chain(&self.detached) {
                selection.push(',');
                selection.push_str(&process.pid.to_string());
            }
            answer = self.list(&selection).await;
        }
        if answer.is_none() {
            answer = self.list("-A").await;
            self.lists_by_number &= answer.is_none();
        }
        let snapshot = answer?;
        self.alive = snapshot.alive(&self.known);
        Some(snapshot)
    }

    /// Lists the processes in `selection`; `None` without a whole answer.
    async fn list(&mut self, selection: &str) -> Option<Snapshot> {
        let text = self
            .command
            .alongside(side_exec(self.session, listing_command(selection)))
            .await?;
        Snapshot::parse(&text)
    }

    /// Signals `targets` by number, with the privileges that the command has by now.
    ///
    /// `false` only when `sudo` or `su` did not confirm that it ran the script. The
    /// caller must give up then: each wrong password counts towards locking the
    /// account. A process that could not be signalled shows up in the next listing.
    async fn kill(&mut self, signal: &str, targets: &[Process]) -> bool {
        // Without elevation every process is a target: a `sudo` in the command itself
        // is all the login user can signal, and it passes TERM on to what it runs.
        let targets = if signal == "TERM" && self.may_elevate {
            once_per_process(targets)
        } else {
            targets.to_vec()
        };
        // It may run as root, so nothing but numbers goes into it.
        let mut script = format!("kill -{signal}");
        for process in &targets {
            script.push(' ');
            script.push_str(&process.pid.to_string());
        }
        script.push_str("; echo ");
        script.push_str(SIGNALLED_MARK);
        let mut packed = if self.may_elevate {
            self.elevation.pack(&script)
        } else {
            Elevation::None.pack(&script)
        };
        if self.opened {
            // One more round trip could make the last KILL miss its deadline.
            packed.mark = None;
        }
        let output = self
            .command
            .alongside(side_exec(self.session, packed))
            .await;
        let delivered = output.is_some_and(|text| text.contains(SIGNALLED_MARK));
        if delivered && signal == "KILL" {
            self.kill_sent = true;
            remember(&mut self.killed, &targets);
        }
        if self.may_elevate && !delivered {
            // Whatever comes later goes without the password.
            self.may_elevate = false;
            return false;
        }
        true
    }
}

/// Adds to `seen` the processes that it does not have yet.
fn remember(seen: &mut Vec<Process>, processes: &[Process]) {
    for process in processes {
        if !seen.contains(process) {
            seen.push(process.clone());
        }
    }
}

/// Runs a short command on another channel and returns its stdout.
///
/// `None` unless the server closed the channel after an exit status of zero, so a
/// listing cut short never passes as a whole one.
async fn side_exec(session: &Handle<ClientHandler>, packed: PackedCommand) -> Option<String> {
    match side_exec_output(session, packed).await {
        Ok(output) => output,
        Err(e) => {
            tracing::debug!(err = %e, "abort helper channel failed");
            None
        }
    }
}

async fn side_exec_output(
    session: &Handle<ClientHandler>,
    mut packed: PackedCommand,
) -> Result<Option<String>, russh::Error> {
    let mut gate = PasswordGate::new(packed.take_stdin(), packed.take_mark());
    let mut channel = session.channel_open_session().await?;
    channel.exec(true, packed.command.as_str()).await?;
    if !gate.has_input() {
        channel.eof().await?;
    }

    let mut stdout = Vec::new();
    let mut truncated = false;
    let mut succeeded = false;
    loop {
        gate.send_when_open(&channel).await?;
        let Some(msg) = channel.wait().await else {
            return Ok(None);
        };
        match gate.clean(msg) {
            ChannelMsg::Data { data } => append_capped(
                &mut stdout,
                data.as_ref(),
                EXEC_CAPTURE_HARD_MAX_BYTES,
                &mut truncated,
            ),
            ChannelMsg::ExitStatus { exit_status } => succeeded = exit_status == 0,
            ChannelMsg::Close => {
                let whole = succeeded && !truncated;
                return Ok(whole.then(|| String::from_utf8_lossy(&stdout).into_owned()));
            }
            _ => {}
        }
    }
}
