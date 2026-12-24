// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe` permitted.
#![forbid(unsafe_code)]
//! Classes of `std::io::Error`: worth repeating, network failure or closed pipe.

use std::error::Error;
use std::io;
use std::path::Path;

use super::SshCliError;

/// Walks an error and everything it wraps, outermost first.
///
/// [`io::Error`] needs its own step: its `source` skips the error it wraps and
/// answers with the source of that one.
pub(super) fn causes<'a>(
    err: &'a (dyn Error + 'static),
) -> impl Iterator<Item = &'a (dyn Error + 'static)> {
    std::iter::successors(Some(err), |&current| {
        if let Some(io_err) = current.downcast_ref::<io::Error>() {
            let wrapped = io_err.get_ref()?;
            return Some(wrapped as &(dyn Error + 'static));
        }
        current.source()
    })
}

/// Returns true when `err` is a broken-pipe condition (EPIPE / SIGPIPE path).
///
/// # Examples
///
/// ```
/// use ssh_cli::errors::is_broken_pipe;
/// use std::io::{Error, ErrorKind};
///
/// assert!(is_broken_pipe(&Error::new(ErrorKind::BrokenPipe, "pipe")));
/// assert!(!is_broken_pipe(&Error::new(ErrorKind::Other, "x")));
/// ```
#[must_use]
pub fn is_broken_pipe(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::BrokenPipe
}

/// Walks `anyhow` / nested sources looking for a broken-pipe I/O error.
#[must_use]
pub fn anyhow_is_broken_pipe(err: &anyhow::Error) -> bool {
    if let Some(ioe) = err.downcast_ref::<io::Error>() {
        if is_broken_pipe(ioe) {
            return true;
        }
    }
    if let Some(SshCliError::Io(ioe)) = err.downcast_ref::<SshCliError>() {
        return is_broken_pipe(ioe);
    }
    // Nested chain (e.g. anyhow context wrappers).
    for cause in err.chain() {
        if let Some(ioe) = cause.downcast_ref::<io::Error>() {
            if is_broken_pipe(ioe) {
                return true;
            }
        }
        if let Some(SshCliError::Io(ioe)) = cause.downcast_ref::<SshCliError>() {
            if is_broken_pipe(ioe) {
                return true;
            }
        }
    }
    false
}

/// Whether the same operation may succeed later without anyone fixing anything.
///
/// Network failures, a busy port or file, too many open files and exhausted memory
/// pass on their own. A full disk, a denied permission or a name that is too long do not.
/// The whole chain counts, because a wrapper often keeps the cause only inside it.
///
/// # Examples
///
/// ```
/// use ssh_cli::errors::io_error_is_retryable;
/// use std::io::{Error, ErrorKind};
///
/// assert!(io_error_is_retryable(&Error::from(ErrorKind::AddrInUse)));
/// assert!(!io_error_is_retryable(&Error::from(ErrorKind::StorageFull)));
/// ```
#[must_use]
pub fn io_error_is_retryable(err: &io::Error) -> bool {
    causes(err)
        .filter_map(|cause| cause.downcast_ref::<io::Error>())
        .any(passes_on_its_own)
}

fn passes_on_its_own(err: &io::Error) -> bool {
    use io::ErrorKind;
    io_error_is_transient_network(err)
        || matches!(
            err.kind(),
            ErrorKind::AddrInUse
                | ErrorKind::ResourceBusy
                | ErrorKind::ExecutableFileBusy
                | ErrorKind::OutOfMemory
                | ErrorKind::StaleNetworkFileHandle
        )
        || is_passing_system_code(err)
}

/// Exhausted descriptors and buffers, which have no stable `ErrorKind`.
#[cfg(unix)]
fn is_passing_system_code(err: &io::Error) -> bool {
    use rustix::io::Errno;
    matches!(
        Errno::from_io_error(err),
        Some(Errno::MFILE | Errno::NFILE | Errno::NOBUFS)
    )
}

/// Exhausted handles and buffers, and files held by another process: no stable `ErrorKind`.
#[cfg(windows)]
fn is_passing_system_code(err: &io::Error) -> bool {
    use windows_sys::Win32::Foundation::{
        ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION, ERROR_TOO_MANY_OPEN_FILES,
    };
    use windows_sys::Win32::Networking::WinSock::{WSAEMFILE, WSAENOBUFS};
    let Some(code) = err.raw_os_error() else {
        return false;
    };
    matches!(code, WSAEMFILE | WSAENOBUFS)
        || matches!(
            u32::try_from(code),
            Ok(ERROR_TOO_MANY_OPEN_FILES | ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION)
        )
}

#[cfg(not(any(unix, windows)))]
fn is_passing_system_code(_err: &io::Error) -> bool {
    false
}

/// Classifies `std::io::Error` kinds that are typically transient on the network path.
#[must_use]
pub fn io_error_is_transient_network(err: &io::Error) -> bool {
    use io::ErrorKind;
    matches!(
        err.kind(),
        ErrorKind::ConnectionRefused
            | ErrorKind::ConnectionReset
            | ErrorKind::ConnectionAborted
            | ErrorKind::NotConnected
            | ErrorKind::AddrNotAvailable
            | ErrorKind::TimedOut
            | ErrorKind::Interrupted
            | ErrorKind::WouldBlock
            | ErrorKind::UnexpectedEof
            | ErrorKind::NetworkDown
            | ErrorKind::NetworkUnreachable
            | ErrorKind::HostUnreachable
    )
}

/// What was being done, and to which file, when an I/O error happened.
#[derive(Debug, thiserror::Error)]
#[error("{context}: {source}")]
struct IoContext {
    context: String,
    source: io::Error,
}

impl SshCliError {
    /// Adds the action and the path to an I/O error; any other error is returned as it is.
    ///
    /// The kind and the original error stay inside, so the failure keeps its class.
    #[must_use]
    pub fn at_path(self, action: &str, path: &Path) -> Self {
        match self {
            Self::Io(source) => Self::Io(io::Error::new(
                source.kind(),
                IoContext {
                    context: format!("{action} {}", path.display()),
                    source,
                },
            )),
            other => other,
        }
    }
}
