    /// How far an upload got, which tells what a failure may have done on the server.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum UploadStage {
        /// The server does not know the file yet.
        Preparing,
        /// The server got the header, and creates or opens its file before it answers.
        Opening,
        /// The server has its file open.
        Writing,
    }

    impl SshClient {
        /// What remains of the deadline of an operation that began at `start`.
        fn time_left_ms(&self, start: Instant) -> u64 {
            self.timeout_ms().saturating_sub(elapsed_ms(start))
        }
        /// Uploads a local file to the remote host via SCP (OpenSSH sink protocol).
        ///
        /// When `remote` is a folder, the file goes into it under its own name.
        ///
        /// # Errors
        /// As in [`Self::upload_into`].
        pub async fn upload(
            &self,
            local: &std::path::Path,
            remote: &std::path::Path,
        ) -> SshCliResult<TransferResult> {
            self.send_file("-t", local, remote).await
        }

        /// Uploads a local file into a remote folder, under its own name.
        ///
        /// The server gets the folder, never the joined path: when that path is a folder
        /// too, `scp` would write one level below it and report success.
        ///
        /// One-shot: stream in chunks (without loading the whole file into RAM).
        ///
        /// The protocol writes straight to the final remote name. An upload that stops
        /// midway leaves a new file short, and an existing file with its beginning
        /// replaced and its old end and size kept. Repeating the upload repairs both.
        ///
        /// # Errors
        /// - [`SshCliError::FileNotFound`] if the local file does not exist.
        /// - [`SshCliError::InvalidArgument`] if the local path is not a regular file, or if
        ///   the protocol cannot carry its name or the remote path.
        /// - [`SshCliError::RemoteRefused`] if the server or its `scp` refuses the transfer.
        /// - [`SshCliError::ChannelFailed`] if the SCP channel fails.
        /// - [`SshCliError::SshTimeout`] if the deadline expires.
        /// - [`SshCliError::Cancelled`] on SIGINT or SIGTERM.
        /// - [`SshCliError::UploadUnfinished`] around any of them, once the server may have
        ///   touched its file.
        pub async fn upload_into(
            &self,
            local: &std::path::Path,
            remote_dir: &std::path::Path,
        ) -> SshCliResult<TransferResult> {
            let remote_dir = if remote_dir.as_os_str().is_empty() {
                std::path::Path::new(".")
            } else {
                remote_dir
            };
            self.send_file("-td", local, remote_dir).await
        }

        /// Sends one file to a remote `scp` started with the `sink` flags.
        async fn send_file(
            &self,
            sink: &str,
            local: &std::path::Path,
            remote: &std::path::Path,
        ) -> SshCliResult<TransferResult> {
            use tokio::io::AsyncReadExt;

            // Streaming window for the SCP payload (never load the whole file).
            use crate::constants::SCP_IO_CHUNK;

            let local_str = local.display().to_string();

            // G-PAR-41: async metadata so multi-host SCP does not block Tokio workers.
            let metadata = tokio::fs::metadata(local).await.map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    SshCliError::FileNotFound(local_str.clone())
                } else {
                    SshCliError::Io(e)
                }
            })?;

            if metadata.is_dir() {
                return Err(SshCliError::InvalidArgument(crate::constants::SCP_UPLOAD_FILE_ONLY_MSG.to_string()));
            }

            if !metadata.is_file() {
                return Err(SshCliError::InvalidArgument(crate::constants::SCP_UPLOAD_FILE_ONLY_MSG.to_string()));
            }

            // Both are built before any channel exists, so a refused path sends nothing.
            let file_name = scp_file_name(local, self.is_windows_server())?;
            let command = remote_scp_command(sink, remote, self.is_windows_server())?;
            // The server creates its file as soon as it gets the header, so one that cannot
            // be read here must fail before that.
            let (mut file, metadata) = crate::ssh::local_read::open_regular(local).await?;
            let size = metadata.len();
            let mode = scp_mode_from_metadata(&metadata);
            let mtime = metadata.modified().ok().map(system_time_secs).unwrap_or(0);
            let atime = metadata
                .accessed()
                .ok()
                .map(system_time_secs)
                .unwrap_or(mtime);

            let start = Instant::now();
            // Both live outside the deadline, so that a transfer cut short can still end the
            // remote `scp` and say what it left behind.
            let mut opened = None;
            let mut stage = UploadStage::Preparing;

            let result =
                crate::ssh::sftp_session::under_timeout(self.cfg.timeout_ms.get(), async {
                    // A file under `/proc` announces nothing and has content. The server
                    // would empty its own file and report success. The byte read here is
                    // never sent, because the payload below has `size` bytes.
                    if size == 0
                        && file.read(&mut [0_u8; 1]).await.map_err(SshCliError::Io)? > 0
                        && !crate::ssh::local_read::has_size(&file).await?
                    {
                        return Err(SshCliError::InvalidArgument(format!(
                            "{local_str} announces 0 bytes but has content, which scp cannot \
                             carry; use sftp upload, or copy it and send the copy"
                        )));
                    }

                    let scp = opened.insert(ScpChannel::new(self.open_session().await?));

                    scp.writer
                        .exec(true, command.as_str())
                        .await
                        .map_err(|e| SshCliError::channel_msg(format!("exec SCP: {e}")))?;

                    // Remote sink sends ACK (0x00) before accepting the header.
                    scp_wait_status(scp).await?;

                    // Preserve times (T line) before the C header.
                    let t_line = format_scp_t_line(mtime, atime);
                    scp.writer
                        .data(t_line.as_bytes())
                        .await
                        .map_err(|e| SshCliError::channel_msg(format!("send SCP T line: {e}")))?;
                    scp_wait_status(scp).await?;

                    let header = format_scp_upload_header_with_mode(mode, size, file_name);
                    stage = UploadStage::Opening;
                    scp.writer
                        .data(header.as_bytes())
                        .await
                        .map_err(|e| SshCliError::channel_msg(format!("send SCP header: {e}")))?;
                    scp_wait_status(scp).await?;
                    stage = UploadStage::Writing;

                    // SCP-018 + latency: async disk read so the runtime worker is not
                    // blocked on synchronous `read(2)` mid-transfer.
                    let mut buf = vec![0u8; SCP_IO_CHUNK];
                    // B3 (TOCTOU): `size` was read right after the open. A concurrent
                    // writer can grow or shrink the file since then, and the
                    // header already promised `size` bytes. Clamp every read to the
                    // announced remainder so a grown file cannot spill extra bytes into
                    // the next protocol frame, and refuse to finish short.
                    let mut sent: u64 = 0;
                    while sent < size {
                        let remaining =
                            usize::try_from(size.saturating_sub(sent)).unwrap_or(usize::MAX);
                        let window = remaining.min(buf.len());
                        let n = file
                            .read(&mut buf[..window])
                            .await
                            .map_err(SshCliError::Io)?;
                        if n == 0 {
                            break;
                        }
                        scp.send_payload(&buf[..n]).await?;
                        sent = sent.saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
                    }
                    // After a short read the sink still waits for the rest, so the
                    // terminator would land inside the payload.
                    crate::ssh::local_read::check_local_read(&file, local, &metadata, sent).await?;

                    // File terminator = byte 0x00 (not empty data).
                    scp.send(&[SCP_OK]).await?;
                    scp_wait_status(scp).await?;

                    Ok::<_, SshCliError>(sent)
                })
                .await;

            match result {
                // B2: report what actually crossed the wire, not what `metadata` promised.
                Ok(sent) => {
                    let duration_ms = elapsed_ms(start);
                    if let Some(scp) = opened {
                        scp_end_finished(scp, &[], self.time_left_ms(start)).await;
                    }
                    Ok(TransferResult {
                        bytes_transferred: sent,
                        duration_ms,
                        ..Default::default()
                    })
                }
                Err(e) => {
                    if let Some(scp) = opened {
                        let unanswered =
                            matches!(e, SshCliError::SshTimeout(_) | SshCliError::Cancelled);
                        let stuck = unanswered && stage == UploadStage::Opening;
                        scp_end_unfinished(scp, stuck).await;
                    }
                    let untouched = match stage {
                        UploadStage::Preparing => true,
                        // An answer instead of the confirmation: the file was not opened.
                        UploadStage::Opening => matches!(
                            e,
                            SshCliError::RemoteRefused(_) | SshCliError::FileNotFound(_)
                        ),
                        UploadStage::Writing => false,
                    };
                    Err(if untouched {
                        e
                    } else {
                        SshCliError::UploadUnfinished(Box::new(e))
                    })
                }
            }
        }

        /// Downloads a remote file to the local path via SCP (OpenSSH source protocol).
        ///
        /// Writes to a partial of its own, a random name ending in `.ssh-cli.partial` in the
        /// folder of `local`, and renames atomically (SCP-022). A download that stops midway
        /// removes the partial and leaves `local` as it was.
        ///
        /// # Errors
        /// - [`SshCliError::Io`] if the local file cannot be written.
        /// - [`SshCliError::InvalidArgument`] if `local` exists and is not a regular file.
        /// - [`SshCliError::RemoteRefused`] if the server or its `scp` refuses the transfer.
        /// - [`SshCliError::ChannelFailed`] if the SCP channel fails.
        /// - [`SshCliError::SshTimeout`] if the deadline expires.
        /// - [`SshCliError::Cancelled`] on SIGINT or SIGTERM.
        pub async fn download(
            &self,
            remote: &std::path::Path,
            local: &std::path::Path,
        ) -> SshCliResult<TransferResult> {
            use crate::ssh::partial_file::PartialGuard;
            use tokio::io::AsyncWriteExt;

            // Streaming window for the SCP payload (never load the whole file).
            use crate::constants::SCP_IO_CHUNK;

            crate::fs_perm::refuse_special_destination(local)?;

            let start = Instant::now();
            // Built before any channel exists, so a refused path sends nothing.
            let command = remote_scp_command("-f", remote, self.is_windows_server())?;

            // Lives outside the deadline, as in `upload`.
            let mut opened = None;

            let result = crate::ssh::sftp_session::under_timeout(self.cfg.timeout_ms.get(), async {
                let scp = opened.insert(ScpChannel::new(self.open_session().await?));

                scp.writer
                    .exec(true, command.as_str())
                    .await
                    .map_err(|e| SshCliError::channel_msg(format!("exec SCP: {e}")))?;

                // Remote source only sends the header after the local sink's initial ACK.
                scp.writer
                    .data([SCP_OK].as_slice())
                    .await
                    .map_err(|e| SshCliError::channel_msg(format!("send initial SCP ack: {e}")))?;

                // B2: bytes the source coalesced after a header line. Reused as the
                // payload window below so nothing read here is ever discarded.
                let mut pending: Vec<u8> = Vec::with_capacity(SCP_IO_CHUNK);

                let mut times: Option<(u64, u64)> = None;
                let mut header_bytes = scp_read_until_newline(scp, &mut pending).await?;
                // Remote error: status 1/2 in the first byte.
                if !header_bytes.is_empty() && matches!(header_bytes[0], 1 | 2) {
                    interpret_scp_status(&header_bytes)?;
                }
                let mut header = String::from_utf8_lossy(&header_bytes).into_owned();
                // Optional `T` line with the dates of the file.
                if header.trim_start().starts_with('T') {
                    times = Some(parse_scp_t_line(&header)?);
                    scp.writer
                        .data([SCP_OK].as_slice())
                        .await
                        .map_err(|e| SshCliError::channel_msg(format!("send T-line ack: {e}")))?;
                    header_bytes = scp_read_until_newline(scp, &mut pending).await?;
                    if !header_bytes.is_empty() && matches!(header_bytes[0], 1 | 2) {
                        interpret_scp_status(&header_bytes)?;
                    }
                    header = String::from_utf8_lossy(&header_bytes).into_owned();
                }
                let (remote_mode, size) = parse_scp_header(&header)?;

                scp.writer
                    .data([SCP_OK].as_slice())
                    .await
                    .map_err(|e| SshCliError::channel_msg(format!("send header ack: {e}")))?;

                if let Some(parent_dir) = local.parent() {
                    if !parent_dir.as_os_str().is_empty() {
                        tokio::fs::create_dir_all(parent_dir)
                            .await
                            .map_err(SshCliError::Io)?;
                    }
                }

                // SCP-022 + latency: async create/write so workers are not blocked.
                let permissions =
                    local_permissions(local, Some(remote_mode), self.is_windows_server()).await?;
                let (partial, mut partial_file) =
                    PartialGuard::create(local, permissions.is_some()).await?;
                let mut received: u64 = 0;

                while received < size {
                    if pending.is_empty() {
                        let chunk = scp_read_data(scp).await?;
                        pending.extend_from_slice(&chunk);
                    }
                    // G-CLOSE-03: TryFrom for remaining bytes (no silent truncate on huge sizes).
                    let need = usize::try_from(size.saturating_sub(received)).unwrap_or(usize::MAX);
                    let use_n = need.min(pending.len());
                    partial_file
                        .write_all(&pending[..use_n])
                        .await
                        .map_err(SshCliError::Io)?;
                    received = received.saturating_add(u64::try_from(use_n).unwrap_or(u64::MAX));
                    pending.drain(..use_n);
                }

                // B2: the payload loop only exits when `received == size`, so the old
                // `Err(_) if received == size` arm swallowed *every* terminator error —
                // including the channel dying mid-file. The terminator is mandatory in
                // the SCP source protocol, so a failure here means the transfer is not
                // provably complete and must surface.
                if pending.is_empty() {
                    let trail = scp_read_data(scp).await?;
                    pending.extend_from_slice(&trail);
                }
                if received != size {
                    return Err(SshCliError::channel_msg(format!(
                        "truncated SCP download: announced {size} bytes, received {received}"
                    )));
                }
                if pending.first() == Some(&SCP_OK) {
                    pending.remove(0);
                } else if matches!(pending.first(), Some(1 | 2)) {
                    // The source could not read the file to its end and says why.
                    interpret_scp_status(&pending)?;
                } else if !pending.is_empty() {
                    return Err(SshCliError::channel_msg(format!(
                        "unexpected SCP terminator after payload (0x{:02x})",
                        pending[0]
                    )));
                }

                partial_file.flush().await.map_err(SshCliError::Io)?;
                // SCP-022b: times and mode land on the partial BEFORE the atomic rename, so
                // a failure there does not leave `local` with partial success content.
                let mtime_preserved = match times {
                    Some((mtime, atime)) => apply_local_times(&partial_file, mtime, atime).await,
                    None => true,
                };
                apply_local_mode(&partial_file, permissions).await?;
                // G9: durability barrier — do not report success if fsync fails.
                partial_file.sync_all().await.map_err(SshCliError::Io)?;
                drop(partial_file);

                Ok::<_, SshCliError>((received, mtime_preserved, partial))
            })
            .await;

            // Outside the deadline: the content is whole and on disk, so nothing that the
            // server does from here on may cost the file its name.
            let named = match result {
                Ok((received, mtime_preserved, partial)) => partial
                    .rename_to(local, false)
                    .await
                    .map(|()| (received, mtime_preserved)),
                Err(e) => Err(e),
            };
            let (received, mtime_preserved) = match named {
                Ok(done) => done,
                Err(e) => {
                    if let Some(scp) = opened {
                        scp_end_unfinished(scp, false).await;
                    }
                    return Err(e);
                }
            };
            // G-SCP-R02: the rename is atomic, but the directory entry is not on stable
            // storage until the parent is flushed. Many filesystems refuse that, so it is
            // reported instead of failing the download.
            let parent_dir = local.parent().map(Path::to_path_buf).unwrap_or_default();
            let durable = tokio::task::spawn_blocking(move || {
                crate::fs_perm::sync_parent_dir(&parent_dir)
            })
            .await
            .unwrap_or(false);
            let duration_ms = elapsed_ms(start);
            if let Some(scp) = opened {
                scp_end_finished(scp, &[SCP_OK], self.time_left_ms(start)).await;
            }
            Ok(TransferResult {
                bytes_transferred: received,
                duration_ms,
                mtime_preserved,
                durable,
                ..Default::default()
            })
        }
    }
