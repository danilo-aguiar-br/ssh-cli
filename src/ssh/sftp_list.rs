// SPDX-License-Identifier: MIT OR Apache-2.0
// The server picks how many names it sends, so they are counted while they arrive.
#![forbid(unsafe_code)]
//! Listing of remote folders with a limit that holds while the names arrive.
//!
//! The SFTP crate hands a folder over only when it is complete, so a listing without end
//! would fill the memory first. [`EntryCounter`] watches the packets below the crate.

use super::sftp_session::Sftp;
use crate::constants::SFTP_LIST_MAX_ENTRIES;
use crate::errors::{SshCliError, SshCliResult};
use russh_sftp::client::fs::ReadDir;
use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::Poll;

/// Type of the packet that carries folder entries (SFTP version 3, `SSH_FXP_NAME`).
const SSH_FXP_NAME: u8 = 104;

/// Bytes before the first entry of that packet: length 4, type 1, request 4, count 4.
const HEAD_LEN: usize = 13;

/// Largest size of an ordinary entry, rounded up to a power of two: a name of 255 bytes, the
/// `ls -l` line that repeats it after some 100 bytes, and some 40 bytes of attributes.
const ENTRY_WIRE_BYTES: usize = 1024;

/// Counts the folder entries in a stream of SFTP packets.
pub(super) struct EntryCounter {
    head: Vec<u8>,
    /// Bytes of the current packet that are still to come and do not matter.
    skip: usize,
    entries: Arc<AtomicUsize>,
}

impl EntryCounter {
    pub(super) fn new(entries: Arc<AtomicUsize>) -> Self {
        Self {
            head: Vec::with_capacity(HEAD_LEN),
            skip: 0,
            entries,
        }
    }

    /// Takes the next bytes of the stream, cut at any point.
    pub(super) fn feed(&mut self, mut chunk: &[u8]) {
        loop {
            let passed = self.skip.min(chunk.len());
            self.skip -= passed;
            let [byte, rest @ ..] = &chunk[passed..] else {
                return;
            };
            self.head.push(*byte);
            chunk = rest;
            let Some(len) = be_u32(&self.head, 0) else {
                continue;
            };
            // The length does not count its own four bytes.
            let total = len.saturating_add(4);
            if self.head.len() < total.min(HEAD_LEN) {
                continue;
            }
            if self.head.get(4) == Some(&SSH_FXP_NAME) {
                // Giant names weigh their size, or a few of them would fill the memory.
                let count = be_u32(&self.head, 9).unwrap_or(0);
                self.entries
                    .fetch_add(count.max(len / ENTRY_WIRE_BYTES), Ordering::Relaxed);
            }
            self.skip = total - self.head.len();
            self.head.clear();
        }
    }
}

fn be_u32(head: &[u8], at: usize) -> Option<usize> {
    let bytes = head.get(at..at + 4)?.try_into().ok()?;
    usize::try_from(u32::from_be_bytes(bytes)).ok()
}

/// Rejects a directory listing that grew past [`SFTP_LIST_MAX_ENTRIES`].
///
/// `seen` is the number of entries received **so far**. A hostile server picks the entry
/// count, so this is the only bound between it and our heap.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] once `seen` exceeds the cap.
fn check_list_cap(seen: usize, op: &str) -> SshCliResult<()> {
    if seen > SFTP_LIST_MAX_ENTRIES {
        return Err(SshCliError::InvalidArgument(format!(
            "sftp {op} exceeds max entries ({SFTP_LIST_MAX_ENTRIES})"
        )));
    }
    Ok(())
}

/// Lists a remote folder and gives up as soon as the server sends more than the limit.
///
/// # Errors
/// [`SshCliError::InvalidArgument`] past the limit, and the failures of the listing.
pub(super) async fn read_dir(sftp: &Sftp<'_>, remote: &str, op: &str) -> SshCliResult<ReadDir> {
    sftp.listed.store(0, Ordering::Relaxed);
    let mut listing = std::pin::pin!(sftp.session.read_dir(remote.to_owned()));
    // Every answer of the server wakes the listing, so the count is looked at in time.
    std::future::poll_fn(|cx| {
        let polled = listing.as_mut().poll(cx);
        // `.` and `..` come in the answer and are not entries of the folder.
        let seen = sftp.listed.load(Ordering::Relaxed).saturating_sub(2);
        match check_list_cap(seen, op) {
            Ok(()) => polled.map(|done| done.map_err(|e| sftp.error(remote, e))),
            Err(e) => Poll::Ready(Err(e)),
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B9: the cap must trip on the entry that crosses it.
    #[test]
    fn list_cap_trips_on_first_entry_past_limit() {
        assert!(check_list_cap(0, "ls").is_ok());
        assert!(check_list_cap(1, "ls").is_ok());
        assert!(check_list_cap(SFTP_LIST_MAX_ENTRIES, "ls").is_ok());
        let err = check_list_cap(SFTP_LIST_MAX_ENTRIES + 1, "ls").unwrap_err();
        assert!(matches!(err, SshCliError::InvalidArgument(_)));
        assert!(err.to_string().contains(&SFTP_LIST_MAX_ENTRIES.to_string()));
    }

    /// The op label reaches the message so `ls` and tree walks are distinguishable.
    #[test]
    fn list_cap_message_carries_op() {
        let err = check_list_cap(SFTP_LIST_MAX_ENTRIES + 1, "directory listing").unwrap_err();
        assert!(err.to_string().contains("directory listing"));
    }
}
