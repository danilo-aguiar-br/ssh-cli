// SPDX-License-Identifier: MIT OR Apache-2.0
//! Channel that carries one remote `scp`: sending, listening and ending it.
//!
//! The protocol itself lives in [`super::scp_wire`].
#![forbid(unsafe_code)]

use super::scp_wire::{
    classify_scp_message, interpret_scp_status, not_scp, split_scp_line, SCP_OK,
};
use crate::constants::{REMOTE_ABORT_GRACE_MS, SCP_HEADER_MAX_BYTES};
use crate::errors::{SshCliError, SshCliResult};
use std::time::Duration;
use tokio::time::Instant;

/// Exit status a shell gives when it does not find the program.
const SHELL_COMMAND_NOT_FOUND: u32 = 127;

/// Exit statuses a shell gives when a signal killed the program: 128 plus signals 1 to 64.
/// Scripts exit with 255 on purpose, so that one is not a signal.
const SHELL_SIGNAL_STATUS: std::ops::RangeInclusive<u32> = 129..=192;

/// Wait for the channel to close once the remote `scp` ended, and for the server to free
/// the slot of a closed one.
pub(crate) const SCP_END_GRACE: Duration = Duration::from_millis(REMOTE_ABORT_GRACE_MS);

/// Channel of one remote `scp`, with what it said outside the protocol.
pub(crate) struct ScpChannel {
    pub(crate) writer: russh::ChannelWriteHalf<russh::client::Msg>,
    inbox: ScpInbox,
}

/// What the server says while a transfer runs.
struct ScpInbox {
    reader: russh::ChannelReadHalf,
    /// Output that came while the payload was still going out.
    early: Vec<u8>,
    /// Error text so far. A login script may print a harmless notice there, so it only
    /// counts once `scp` ends.
    stderr: Vec<u8>,
    exit_status: Option<u32>,
    /// A signal ended the remote `scp`.
    killed: bool,
    /// Set once `scp` ended: how long its last output may still take. A program that the
    /// login left running can hold the channel open for good, so the close may never come.
    last_words: Option<Instant>,
}

impl ScpChannel {
    pub(crate) fn new(channel: russh::Channel<russh::client::Msg>) -> Self {
        let (reader, writer) = channel.split();
        Self {
            writer,
            inbox: ScpInbox {
                reader,
                early: Vec::new(),
                stderr: Vec::new(),
                exit_status: None,
                killed: false,
                last_words: None,
            },
        }
    }

    /// Sends a block of the payload, as [`Self::send`] does.
    ///
    /// # Errors
    /// As in [`Self::send`].
    pub(crate) async fn send_payload(&mut self, block: &[u8]) -> SshCliResult<()> {
        // It came before the whole file, so it cannot confirm the file.
        if self.inbox.early.first() == Some(&SCP_OK) {
            self.inbox.early.clear();
        }
        self.send(block).await
    }

    /// Sends bytes, and stops as soon as the server ends the transfer.
    ///
    /// `russh` waits for the server to make room and is not woken by a lost connection, so
    /// the write alone would hang until the deadline.
    ///
    /// # Errors
    /// The failure of the write, or why the remote `scp` or the connection ended.
    pub(crate) async fn send(&mut self, block: &[u8]) -> SshCliResult<()> {
        let Self { writer, inbox } = self;
        let write = writer.data(block);
        tokio::pin!(write);
        loop {
            let heard = tokio::select! {
                biased;
                written = &mut write => {
                    return written.map_err(|e| {
                        SshCliError::channel_msg(format!("send SCP payload block: {e}"))
                    });
                }
                heard = inbox.receive() => heard,
            };
            match heard {
                Ok(data) => {
                    // The protocol has one short answer here, so a flood is not `scp`.
                    if inbox.early.len().saturating_add(data.len()) > SCP_HEADER_MAX_BYTES {
                        return Err(not_scp(format_args!("too much output in the upload")));
                    }
                    inbox.early.extend_from_slice(&data);
                }
                Err(ended) => {
                    // The reason that `scp` gave in its own protocol comes first.
                    if !inbox.early.is_empty() {
                        interpret_scp_status(&inbox.early)?;
                    }
                    return Err(ended);
                }
            }
        }
    }
}

impl ScpInbox {
    /// Next output of the remote `scp`. Dropping the future loses nothing.
    ///
    /// The exit status can arrive before the last output, so the verdict waits for the close.
    async fn receive(&mut self) -> SshCliResult<Vec<u8>> {
        use russh::ChannelMsg;
        loop {
            let message = match self.last_words {
                None => self.reader.wait().await,
                Some(until) => tokio::time::timeout_at(until, self.reader.wait())
                    .await
                    .unwrap_or(Some(ChannelMsg::Close)),
            };
            match message {
                Some(ChannelMsg::Data { data }) if !data.is_empty() => {
                    // Output still on its way is not cut. Text on the error stream does not
                    // count here, because a program left by the login can print it forever.
                    if let Some(until) = &mut self.last_words {
                        *until = Instant::now() + SCP_END_GRACE;
                    }
                    return Ok(data.to_vec());
                }
                Some(ChannelMsg::ExtendedData { data, .. }) => {
                    let mut dropped = false;
                    crate::ssh::client::append_capped(
                        &mut self.stderr,
                        &data,
                        SCP_HEADER_MAX_BYTES,
                        &mut dropped,
                    );
                }
                Some(ChannelMsg::ExitStatus { exit_status }) => {
                    self.exit_status = Some(exit_status);
                    self.killed |= SHELL_SIGNAL_STATUS.contains(&exit_status);
                    self.last_words = Some(Instant::now() + SCP_END_GRACE);
                }
                Some(ChannelMsg::ExitSignal { .. }) => {
                    self.killed = true;
                    self.last_words = Some(Instant::now() + SCP_END_GRACE);
                }
                // Answer to the exec request: the server will not run anything.
                Some(ChannelMsg::Failure) => {
                    return Err(SshCliError::RemoteRefused(
                        "the server refused to run scp".to_owned(),
                    ));
                }
                Some(ChannelMsg::Close) => return Err(self.end_reason()),
                None if self.last_words.is_some() => return Err(self.end_reason()),
                // No close came first, so the whole connection is gone.
                None => return Err(SshCliError::channel_msg("SCP channel closed prematurely")),
                _ => {}
            }
        }
    }

    /// Why the remote `scp` ended before the transfer did.
    fn end_reason(&self) -> SshCliError {
        let text = String::from_utf8_lossy(&self.stderr);
        let text = text.trim();
        // It had no time to explain itself, so any text came from the login.
        if self.killed {
            return SshCliError::channel_msg("the scp program on the server was killed");
        }
        match self.exit_status {
            // The text says "not found" about the program, never about the file.
            Some(SHELL_COMMAND_NOT_FOUND) => SshCliError::RemoteRefused(format!(
                "the scp program is not available on the server: {text}"
            )),
            // GAP-SSH-IO-010: OpenSSH stderr "No such file" → 66, not 74.
            _ if !text.is_empty() => classify_scp_message(text),
            Some(status) if status != 0 => {
                SshCliError::RemoteRefused(format!("scp exited with status {status}"))
            }
            _ => SshCliError::channel_msg("SCP channel closed prematurely"),
        }
    }
}

/// Reads the next output of the remote `scp`, starting with what came during the payload.
pub(crate) async fn scp_read_data(scp: &mut ScpChannel) -> SshCliResult<Vec<u8>> {
    if scp.inbox.early.is_empty() {
        scp.inbox.receive().await
    } else {
        Ok(std::mem::take(&mut scp.inbox.early))
    }
}

/// Waits for the SCP status ACK (`0x00`) or propagates error status `1` / `2`.
pub(crate) async fn scp_wait_status(scp: &mut ScpChannel) -> SshCliResult<()> {
    let data = scp_read_data(scp).await?;
    interpret_scp_status(&data)
}

/// Reads bytes until a newline (header `C`/`T`) or error status `1`/`2`.
///
/// `carry` is both input and output: it is drained first (bytes a previous read
/// left over) and refilled with whatever followed the newline in this read.
pub(crate) async fn scp_read_until_newline(
    scp: &mut ScpChannel,
    carry: &mut Vec<u8>,
) -> SshCliResult<Vec<u8>> {
    let mut buf = std::mem::take(carry);
    loop {
        if buf.is_empty() {
            let chunk = scp_read_data(scp).await?;
            // A status frame replaces the header outright and carries no newline.
            if matches!(chunk.first().copied(), Some(1 | 2)) {
                return Ok(chunk);
            }
            buf = chunk;
        }
        if buf.contains(&b'\n') {
            let (line, rest) = split_scp_line(buf);
            *carry = rest;
            return Ok(line);
        }
        if buf.len() > SCP_HEADER_MAX_BYTES {
            return Err(SshCliError::channel_msg("SCP header excessively long"));
        }
        let chunk = scp_read_data(scp).await?;
        buf.extend_from_slice(&chunk);
    }
}

/// Ends the channel of a transfer that is already complete, so nothing here can fail it.
///
/// `last_answer` is what the remote `scp` still waits for, if anything. The wait for its
/// exit lasts up to `time_left_ms`, because a script around it may have work to finish. The
/// close comes right after the exit: it frees the session slot for the next file, and a
/// program that the login left running can hold the channel open for good.
pub(crate) async fn scp_end_finished(mut scp: ScpChannel, last_answer: &[u8], time_left_ms: u64) {
    use russh::ChannelMsg;
    let exited = crate::net::under_timeout(time_left_ms, async {
        // A write that fails means a lost connection, which also ends the messages below.
        if !last_answer.is_empty() {
            let _ = scp.writer.data(last_answer).await;
        }
        let _ = scp.writer.eof().await;
        // The exit may have come ahead of the last output, and then no other one follows.
        while scp.inbox.last_words.is_none() {
            match scp.inbox.reader.wait().await {
                Some(
                    ChannelMsg::ExitStatus { .. }
                    | ChannelMsg::ExitSignal { .. }
                    | ChannelMsg::Close,
                )
                | None => break,
                Some(_) => {}
            }
        }
        Ok(())
    })
    .await;
    let closed = tokio::time::timeout(SCP_END_GRACE, scp.writer.close()).await;
    tracing::debug!(?exited, ?closed, "finished scp channel closed");
}

/// Ends the remote `scp` of a transfer that stopped midway.
///
/// Dropping a [`russh::Channel`] tells the server nothing, so its `scp` would wait until
/// the whole connection ends. End of file ends a receiving `scp -t`, and close breaks the
/// pipe that a sending `scp -f` writes to. Neither reaches one that is `stuck` opening its
/// file, as on a FIFO that nobody reads, so that one is asked to terminate. There is no
/// answer to wait for: `russh` forgets the channel as soon as it sends the close.
pub(crate) async fn scp_end_unfinished(scp: ScpChannel, stuck: bool) {
    let ended = tokio::time::timeout(SCP_END_GRACE, async {
        if stuck {
            scp.writer.signal(russh::Sig::TERM).await?;
        }
        scp.writer.eof().await?;
        scp.writer.close().await
    })
    .await;
    tracing::debug!(result = ?ended, stuck, "unfinished scp channel closed");
}
