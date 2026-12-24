// SPDX-License-Identifier: MIT OR Apache-2.0
// G-SECDEV-05: pure module — no `unsafe` permitted.
#![forbid(unsafe_code)]
//! Stack layer reported for each error (diagnostic only).

use super::{
    io_error_is_transient_network, is_broken_pipe, ErrorLayer, SshCliError, UnavailableService,
};

impl SshCliError {
    /// Stack layer for diagnostics.
    #[must_use]
    pub fn layer(&self) -> ErrorLayer {
        match self {
            Self::Io(e) if is_broken_pipe(e) => ErrorLayer::Io,
            Self::Io(e) if io_error_is_transient_network(e) => ErrorLayer::Network,
            Self::Io(_) => ErrorLayer::Io,
            Self::ConnectionFailed(_) | Self::Timeout(_) | Self::Tls { .. } => ErrorLayer::Network,
            Self::SshConnection(_)
            | Self::ChannelFailed { .. }
            | Self::SshTimeout(_)
            | Self::RemoteRefused(_)
            | Self::ExitStatusMissing => ErrorLayer::Ssh,
            Self::UploadUnfinished(cause) => cause.layer(),
            Self::SshAuthentication(_)
            | Self::AuthenticationFailed
            | Self::HostKeyChanged { .. }
            | Self::SudoDisabled
            | Self::Crypto { .. }
            // Keyring failures are credential-material failures, not application ones.
            | Self::Unavailable {
                service: UnavailableService::Keyring,
            } => ErrorLayer::Auth,
            // The registry lock is a local file, so contention is an I/O condition.
            Self::Unavailable {
                service: UnavailableService::ConfigLock,
            } => ErrorLayer::Io,
            Self::Json(_)
            | Self::TomlDe(_)
            | Self::TomlSer(_)
            | Self::Domain(_)
            | Self::CommandTooLong { .. }
            | Self::SuPasswordMissing
            | Self::CommandFailed { .. }
            | Self::VpsNotFound(_)
            | Self::NoActiveVps
            | Self::VpsDuplicate(_)
            | Self::FileNotFound(_)
            | Self::InvalidArgument(_)
            | Self::Config(_)
            | Self::Software { .. }
            | Self::Cancelled
            | Self::XdgDirectory
            | Self::SchemaIncompatible { .. }
            | Self::PartialFailure { .. }
            | Self::Generic(_) => ErrorLayer::Application,
        }
    }
}
