    impl SshClient {
        /// Cleanly closes the SSH session.
        ///
        /// # Errors
        /// Propagates transport errors returned by `disconnect`.
        pub async fn disconnect(&self) -> SshCliResult<()> {
            let goodbye =
                self.session
                    .disconnect(russh::Disconnect::ByApplication, "closing", "en-US");
            // The message waits for room in the queue of the session. Leaving does not
            // depend on it, so a stuck session must not hold the process.
            let grace = Duration::from_millis(crate::constants::REMOTE_ABORT_GRACE_MS);
            let result = tokio::time::timeout(grace, goodbye)
                .await
                .unwrap_or(Err(russh::Error::ConnectionTimeout));
            match result {
                Ok(()) => {
                    tracing::info!("SSH session closed");
                    Ok(())
                }
                Err(e) => {
                    tracing::warn!(err = %e, "failed to close SSH session");
                    Err(SshCliError::ConnectionFailed(format!(
                        "failed to disconnect: {e}"
                    )))
                }
            }
        }

        /// Opens a direct-tcpip channel for SSH forwarding.
        ///
        /// # Errors
        /// Returns an error when the server refuses the direct-tcpip channel.
        pub async fn open_tunnel_channel(
            &self,
            remote_host: &str,
            remote_port: u16,
            origin_addr: &str,
            origin_port: u16,
        ) -> SshCliResult<Box<dyn TunnelChannel>> {
            let channel = self
                .session
                .channel_open_direct_tcpip(
                    remote_host.to_string(),
                    u32::from(remote_port),
                    origin_addr.to_string(),
                    u32::from(origin_port),
                )
                .await
                // E7: `channel_msg` with the error interpolated into the string flattens
                // the cause into text and drops the `source` chain, so the underlying
                // russh error is unavailable to anything downcasting or walking sources.
                // `channel_src` is the crate's existing helper for exactly this (G-ERR-05).
                .map_err(|e| {
                    SshCliError::channel_src(
                        format!("failed to open direct-tcpip channel to {remote_host}:{remote_port}"),
                        e,
                    )
                })?;

            Ok(Box::new(channel.into_stream()))
        }

        /// Opens a `direct-streamlocal@openssh.com` channel to a remote Unix socket.
        ///
        /// G-TUN-R03. The OpenSSH extension carries no origin fields, so unlike
        /// `direct-tcpip` there is nothing to advertise about the local side.
        ///
        /// # Errors
        /// [`SshCliError::ChannelFailed`] when the server refuses the extension or
        /// the socket path — servers without it reply with a plain open failure, so
        /// "not supported" and "no such socket" are indistinguishable on the wire.
        pub async fn open_streamlocal_channel(
            &self,
            socket_path: &str,
        ) -> SshCliResult<Box<dyn TunnelChannel>> {
            let channel = self
                .session
                .channel_open_direct_streamlocal(socket_path.to_string())
                .await
                .map_err(|e| {
                    SshCliError::channel_src(
                        format!(
                            "failed to open direct-streamlocal channel to {socket_path}; \
                             the server may not support the OpenSSH extension"
                        ),
                        e,
                    )
                })?;
            Ok(Box::new(channel.into_stream()))
        }

        /// Asks the server to listen on `address:port` and returns the bound port.
        ///
        /// G-TUN-R01. Passing `0` lets the server allocate, and the reply carries
        /// the real port — which is why the return value must be surfaced rather
        /// than echoing the request back to the caller.
        ///
        /// # Errors
        /// [`SshCliError::RemoteRefused`] when the server denies `tcpip-forward`
        /// (commonly `AllowTcpForwarding no` in `sshd_config`), and
        /// [`SshCliError::ChannelFailed`] when the request gets no answer.
        pub async fn request_remote_forward(
            &self,
            address: &str,
            port: u16,
        ) -> SshCliResult<u16> {
            // Before the request, because the first connection may arrive with its answer.
            // One reverse tunnel per connection: a second address never loosens the first.
            self.reverse_bind.get_or_init(|| address.to_owned());
            let allocated = self
                .session
                .tcpip_forward(address.to_string(), u32::from(port))
                .await
                .map_err(|e| match e {
                    russh::Error::RequestDenied => SshCliError::RemoteRefused(format!(
                        "tcpip-forward for {address}:{port}; \
                         check AllowTcpForwarding / GatewayPorts on the remote sshd"
                    )),
                    e => SshCliError::channel_src(
                        format!("tcpip-forward request for {address}:{port} failed"),
                        e,
                    ),
                })?;
            // The server echoes 0 when it had nothing to allocate (a fixed port
            // request); reporting 0 to an agent would be unusable, so keep the
            // requested port in that case.
            let effective = u16::try_from(allocated).unwrap_or(port);
            Ok(if effective == 0 { port } else { effective })
        }

        /// Cancels a remote forward previously granted by the server.
        ///
        /// # Errors
        /// [`SshCliError::ChannelFailed`] when the cancel request is refused.
        pub async fn cancel_remote_forward(&self, address: &str, port: u16) -> SshCliResult<()> {
            self.session
                .cancel_tcpip_forward(address.to_string(), u32::from(port))
                .await
                .map_err(|e| {
                    SshCliError::channel_src(
                        format!("failed to cancel tcpip-forward for {address}:{port}"),
                        e,
                    )
                })
        }

        /// Waits for the next channel the server opens on an active reverse forward.
        ///
        /// Returns `None` once the session ends and no further channels can arrive,
        /// which is what lets the reverse accept loop terminate instead of hanging.
        pub async fn accept_forwarded_channel(&self) -> Option<Box<dyn TunnelChannel>> {
            let mut rx = self.forwarded.lock().await;
            let channel = rx.recv().await?;
            Some(Box::new(channel.into_stream()))
        }

        // ── SFTP (G-SFTP) — wire lives in `sftp_session` (SRP; do not inline) ──

        /// Opens one SFTP subsystem session (reuse for multi-file / multi-op).
        ///
        /// # Errors
        /// Returns an error when the SFTP subsystem cannot be opened within the configured timeout.
        pub async fn open_sftp(&self) -> SshCliResult<crate::ssh::sftp_session::Sftp<'_>> {
            crate::ssh::sftp_session::open_sftp_session(
                &self.session,
                self.open_session().await?,
                self.cfg.timeout_ms.get(),
                self.is_windows_server(),
            )
            .await
        }

        /// One-shot SFTP upload of a regular file (opens+closes subsystem).
        ///
        /// # Errors
        /// Returns an error when the SFTP subsystem cannot be opened, the transfer fails, or the
        /// configured timeout elapses.
        pub async fn sftp_upload(
            &self,
            local: &std::path::Path,
            remote: &str,
        ) -> SshCliResult<TransferResult> {
            // Lives outside the deadline, so that an upload cut short can still remove its
            // temporary file.
            let mut opened = None;
            let result = crate::ssh::sftp_session::under_timeout(self.cfg.timeout_ms.get(), async {
                let uploads = opened.insert(crate::ssh::sftp_upload::Uploads::new(
                    self.open_sftp().await?,
                ));
                uploads.upload_file(local, remote, false).await
            })
            .await;
            match opened {
                Some(uploads) => uploads.finish(result).await,
                None => result,
            }
        }

        /// One-shot SFTP download of a regular file.
        ///
        /// # Errors
        /// Returns an error when the SFTP subsystem cannot be opened, the transfer fails, or the
        /// configured timeout elapses.
        pub async fn sftp_download(
            &self,
            remote: &str,
            local: &std::path::Path,
        ) -> SshCliResult<TransferResult> {
            crate::fs_perm::refuse_special_destination(local)?;
            crate::ssh::sftp_session::under_timeout(self.cfg.timeout_ms.get(), async {
                let sftp = self.open_sftp().await?;
                let result =
                    crate::ssh::sftp_session::download_file(&sftp, remote, local, false).await;
                crate::ssh::sftp_session::close_sftp(&sftp).await;
                result
            })
            .await
        }

        /// One-shot recursive SFTP upload tree.
        ///
        /// # Errors
        /// Returns an error when the SFTP subsystem cannot be opened, a transfer fails, or the
        /// configured timeout elapses.
        pub async fn sftp_upload_tree(
            &self,
            local_dir: &std::path::Path,
            remote_dir: &str,
        ) -> SshCliResult<TransferResult> {
            // Outside the deadline, as in `sftp_upload`.
            let mut opened = None;
            let result = crate::ssh::sftp_session::under_timeout(self.cfg.timeout_ms.get(), async {
                let uploads = opened.insert(crate::ssh::sftp_upload::Uploads::new(
                    self.open_sftp().await?,
                ));
                crate::ssh::sftp_tree::upload_tree(uploads, local_dir, remote_dir).await
            })
            .await;
            match opened {
                Some(uploads) => uploads.finish(result).await,
                None => result,
            }
        }

        /// One-shot recursive SFTP download tree.
        ///
        /// # Errors
        /// Returns an error when the SFTP subsystem cannot be opened, a transfer fails, or the
        /// configured timeout elapses.
        pub async fn sftp_download_tree(
            &self,
            remote_dir: &str,
            local_dir: &std::path::Path,
        ) -> SshCliResult<TransferResult> {
            crate::ssh::sftp_session::under_timeout(self.cfg.timeout_ms.get(), async {
                let sftp = self.open_sftp().await?;
                let result =
                    crate::ssh::sftp_tree::download_tree(&sftp, remote_dir, local_dir).await;
                crate::ssh::sftp_session::close_sftp(&sftp).await;
                result
            })
            .await
        }
    }

    #[async_trait]
    impl SshClientTrait for SshClient {
        async fn connect(cfg: ConnectionConfig) -> Result<Box<Self>, SshCliError> {
            Self::connect(cfg).await.map(Box::new)
        }

        async fn run_command(
            &mut self,
            cmd: &str,
            max_chars: usize,
            stdin_data: Option<Vec<u8>>,
        ) -> Result<ExecutionOutput, SshCliError> {
            Self::run_command(self, cmd, max_chars, stdin_data).await
        }

        async fn run_packed(
            &mut self,
            packed: PackedCommand,
            max_chars: usize,
        ) -> Result<ExecutionOutput, SshCliError> {
            Self::run_packed(self, packed, max_chars).await
        }

        async fn upload(
            &self,
            local: &Path,
            remote: &Path,
        ) -> Result<TransferResult, SshCliError> {
            Self::upload(self, local, remote).await
        }

        async fn upload_into(
            &self,
            local: &Path,
            remote_dir: &Path,
        ) -> Result<TransferResult, SshCliError> {
            Self::upload_into(self, local, remote_dir).await
        }

        async fn download(
            &self,
            remote: &Path,
            local: &Path,
        ) -> Result<TransferResult, SshCliError> {
            Self::download(self, remote, local).await
        }

        async fn open_tunnel_channel(
            &self,
            remote_host: &str,
            remote_port: u16,
            origin_addr: &str,
            origin_port: u16,
        ) -> Result<Box<dyn TunnelChannel>, SshCliError> {
            Self::open_tunnel_channel(
                self,
                remote_host,
                remote_port,
                origin_addr,
                origin_port,
            )
            .await
        }

        async fn open_streamlocal_channel(
            &self,
            socket_path: &str,
        ) -> Result<Box<dyn TunnelChannel>, SshCliError> {
            Self::open_streamlocal_channel(self, socket_path).await
        }

        async fn request_remote_forward(
            &self,
            address: &str,
            port: u16,
        ) -> Result<u16, SshCliError> {
            Self::request_remote_forward(self, address, port).await
        }

        async fn cancel_remote_forward(&self, address: &str, port: u16) -> Result<(), SshCliError> {
            Self::cancel_remote_forward(self, address, port).await
        }

        async fn accept_forwarded_channel(&self) -> Option<Box<dyn TunnelChannel>> {
            Self::accept_forwarded_channel(self).await
        }

        async fn disconnect(&self) -> Result<(), SshCliError> {
            Self::disconnect(self).await
        }

        fn is_windows_server(&self) -> bool {
            Self::is_windows_server(self)
        }

        fn remote_may_still_run(&self) -> bool {
            Self::remote_may_still_run(self)
        }

        fn command_started(&self) -> bool {
            Self::command_started(self)
        }

        fn is_closed(&self) -> bool {
            self.session.is_closed()
        }

        fn set_abort_elevation(&mut self, elevation: crate::ssh::packing::Elevation) {
            Self::set_abort_elevation(self, elevation);
        }

        fn take_partial_output(&mut self) -> Option<ExecutionOutput> {
            Self::take_partial_output(self)
        }
    }
