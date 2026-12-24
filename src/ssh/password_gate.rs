// SPDX-License-Identifier: MIT OR Apache-2.0
// No `unsafe` in this module.
#![forbid(unsafe_code)]
//! Holds the password of `sudo` or `su` until the server runs our command line.

use russh::ChannelMsg;
use zeroize::Zeroizing;

use crate::ssh::remote_abort::ExecChannel;

/// The input of one remote command, and the line that must arrive before it is sent.
pub(crate) struct PasswordGate {
    /// `None` once it arrived, or when there is nothing to wait for.
    mark: Option<String>,
    /// Zeroized on drop, even if the deadline cancels the call that sends it.
    input: Option<Zeroizing<Vec<u8>>>,
    /// End of the output so far, when it may be the start of the mark. Always shorter
    /// than the mark.
    held: Vec<u8>,
}

impl PasswordGate {
    pub(crate) fn new(input: Option<Vec<u8>>, mark: Option<String>) -> Self {
        Self {
            mark,
            input: input.map(Zeroizing::new),
            held: Vec::new(),
        }
    }

    /// Whether there is an input that was not sent yet.
    pub(crate) fn has_input(&self) -> bool {
        self.input.is_some()
    }

    /// Whether the mark did not arrive, so nothing shows that `sudo` or `su` started.
    pub(crate) fn is_shut(&self) -> bool {
        self.mark.is_some()
    }

    /// Sends the input and its end, once, unless the mark is still missing.
    pub(crate) async fn send_when_open(
        &mut self,
        channel: &ExecChannel,
    ) -> Result<(), russh::Error> {
        if self.is_shut() {
            // The queue of a russh channel never makes its reader pause, so a flood of
            // output would hide the deadline and the stop signal.
            tokio::task::yield_now().await;
            return Ok(());
        }
        let Some(input) = self.input.take() else {
            return Ok(());
        };
        channel.data(input.as_slice()).await?;
        channel.eof().await
    }

    /// Takes the mark out of a channel message.
    pub(crate) fn clean(&mut self, msg: ChannelMsg) -> ChannelMsg {
        match msg {
            ChannelMsg::Data { data } if self.is_shut() => ChannelMsg::Data {
                data: self.without_mark(&data).into(),
            },
            other => other,
        }
    }

    /// What was held back and turned out not to be the mark.
    pub(crate) fn rest(&mut self) -> ChannelMsg {
        ChannelMsg::Data {
            data: std::mem::take(&mut self.held).into(),
        }
    }

    fn without_mark(&mut self, data: &[u8]) -> Vec<u8> {
        self.held.extend_from_slice(data);
        let Some(mark) = self.mark.as_deref().map(str::as_bytes) else {
            return std::mem::take(&mut self.held);
        };
        if let Some(at) = find_mark(&self.held, mark) {
            let mut output = std::mem::take(&mut self.held);
            output.drain(at..at + mark.len());
            self.mark = None;
            return output;
        }
        // The mark may be split between two packets.
        let keep = (1..mark.len())
            .rev()
            .find(|&n| self.held.ends_with(&mark[..n]))
            .unwrap_or(0);
        let free = self.held.len() - keep;
        let kept = self.held.split_off(free);
        std::mem::replace(&mut self.held, kept)
    }
}

/// Where `mark`, a word and its line end, starts in `output`.
///
/// russh joins the output that waits into one message, as large as the receive window. A
/// full compare at every byte falls behind a server that floods it, which hides the
/// deadline, so the last two bytes are looked at first.
fn find_mark(output: &[u8], mark: &[u8]) -> Option<usize> {
    let &[.., before, last] = mark else {
        return None;
    };
    let mut previous = 0;
    output.iter().enumerate().find_map(|(at, &byte)| {
        let found = byte == last && previous == before && output[..=at].ends_with(mark);
        previous = byte;
        found.then(|| at + 1 - mark.len())
    })
}
