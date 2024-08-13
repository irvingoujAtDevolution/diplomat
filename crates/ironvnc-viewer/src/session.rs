use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use anyhow::{bail, Context as _};
use ironvnc::ard_impl::{ArdAutoPasteboardAction, ArdPreset, ArdSetDisplayAction, SetViewerInfoAction};
use ironvnc::connector::{AuthenticatedData, ClientConnector, GenericAuthIdentity};
use ironvnc::core::{cast_int, Encode, EncodingId, SecurityType, StaticName, WriteBuf};
use ironvnc::graphics::{Framebuffer, ImgRegion};
use ironvnc::realvnc_impl::Ra2Context;
use ironvnc::rfbext_impl::{CutTextActionExtended, RfbextPreset};
use ironvnc::rfc6143_impl::{
    rfc6143_preset, CutTextAction, KeyAction, MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction,
};
use ironvnc::rfc6143_pdu::client::FramebufferUpdateRequest;
use ironvnc::rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc::session::{
    ChatEvent, ContentType, DesktopSize, DriveType, FileTransferCtx, FileTransferEvent, FileTransferKind, MustPoll,
    ReadyToProcess, RemoteObjectType, ResolutionQuality, Session, SessionEvent, SetDesktopSizeAction,
};
use ironvnc::ultravnc_impl::{
    CreateRemoteDirectoryAction, DeleteRemoteFileAction, DirectoryDownloadAction, FileDownloadAction,
    FileTransferSendNextChunkAction, FileTransferSessionEndAction, FileTransferSessionOpenAction,
    FileTransferUploadAction, RenameRemoteItemAction, RequestDirectoryContentAction, RequestDrivesAction,
    UltraChatAction, UltraDisplayMode, UltraPreset,
};
use ironvnc_async::codec::Ra2Codec;
use ironvnc_async::connector::{ConnectionResult, ConnectionState};
use ironvnc_clipboard::ClientClipboardMessageSender;
use ironvnc_clipboard_types::Clipboard;
use ironvnc_iced::{ClientChatMessageSender, DisplaySelector, FileTransferUIMessageSender};
use ironvnc_softbuffer::{
    ChatUiEvent, FileTransferContent, FileTransferStatus, FileTransferUiEvent, FrontendHandle, InputEvent,
    RemoteDisplay, RemoteDrive, RemoteDriveType, UiEvent,
};
use ironvnc_tokio::{ErasedReadWrite, LocalTokioFramed, TokioRa2Stream};
use smallvec::SmallVec;
use time::OffsetDateTime;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_rustls::rustls::pki_types::ServerName;

use crate::file_transfer::{NativeFileSystemProvider, NativeZipArchiver};
use crate::security_selector::IronSecuritySelector;

// TODO: move VncUiEventHandler to a separate file.
#[derive(Clone)]
pub struct VncUiEventHandler {
    tx: mpsc::UnboundedSender<UiEvent>,
}

impl ironvnc_softbuffer::UiEventHandler for VncUiEventHandler {
    fn on_event(&mut self, event: UiEvent) {
        let _ = self.tx.send(event);
    }

    fn is_closed(&self) -> bool {
        self.tx.is_closed()
    }
}

impl ClientClipboardMessageSender for VncUiEventHandler {
    fn send_clipboard_message(&self, message: Clipboard) {
        match self.tx.send(UiEvent::Clipboard(message)) {
            Ok(()) => {}
            Err(error) => error!(error = %error, "Error while sending VNC clipboard message to the session"),
        }
    }
}

impl ClientChatMessageSender for VncUiEventHandler {
    fn send_client_message(&mut self, message: String) {
        let _ = self
            .tx
            .send(UiEvent::Chat(ChatUiEvent::Message(message)))
            .inspect_err(|error| error!(error = %error, "Error while sending chat message to the session"));
    }
}

impl DisplaySelector for VncUiEventHandler {
    fn select_display(&mut self, display_id: u32) {
        let _ = self
            .tx
            .send(UiEvent::SetDisplay(display_id))
            .inspect_err(|error| error!(error = %error, "Error while setting the display"));
    }
}

impl FileTransferUIMessageSender for VncUiEventHandler {
    fn open_drive(&self, drive: char) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUI(FileTransferUiEvent::OpenDrive(drive)))
            .inspect_err(|error| error!(error = %error, "Error while sending open drive message to the session"));
    }

    fn change_directory(&self, parent: String, directory_name: String) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUI(FileTransferUiEvent::ChangeDirectory {
                parent,
                directory_name,
            }))
            .inspect_err(|error| error!(error = %error, "Error while sending change directory message to the session"));
    }

    fn reload_current_directory(&self, directory_path: String) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUI(FileTransferUiEvent::ReloadCurrentDirectory(
                directory_path,
            )))
            .inspect_err(
                |error| error!(error = %error, "Error while sending reload current directory message to the session"),
            );
    }

    fn upload_item(&self, file_path: String, dst_path: String, compression: bool) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUI(FileTransferUiEvent::UploadItem {
                file_path,
                dst_path,
                compression,
            }))
            .inspect_err(|error| error!(error = %error, "Error while sending file send message to the session"));
    }

    fn download_file(&self, file_path: String, compression: bool) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUI(FileTransferUiEvent::DownloadFile {
                file_path,
                compression,
            }))
            .inspect_err(|error| error!(error = %error, "Error while sending file download message to the session"));
    }

    fn download_directory(&self, file_path: String, compression: bool) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUI(FileTransferUiEvent::DownloadDirectory {
                file_path,
                compression,
            }))
            .inspect_err(
                |error| error!(error = %error, "Error while sending directory download message to the session"),
            );
    }

    fn delete_item(&self, path: String) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUI(FileTransferUiEvent::DeleteItem { path }))
            .inspect_err(|error| error!(error = %error, "Error while sending delete message to the session"));
    }

    fn create_directory(&self, path: String) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUI(FileTransferUiEvent::CreateDirectory { path }))
            .inspect_err(|error| error!(error = %error, "Error while sending directory create message to the session"));
    }

    fn rename_item(&self, path: String, new_path: String) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUI(FileTransferUiEvent::RenameItem {
                path,
                new_path,
            }))
            .inspect_err(|error| error!(error = %error, "Error while sending rename message to the session"));
    }
}

impl From<VncUiEventHandler> for ironvnc_softbuffer::UiEventCallback {
    fn from(value: VncUiEventHandler) -> Self {
        Self::new(value)
    }
}

pub struct SessionOptions {
    pub disable_cursor: bool,
    pub enabled_encodings: HashSet<EncodingId>,
    pub disable_clipboard: bool,
    pub requested_desktop_size: Option<DesktopSize>,
    pub ultra_virtual_display: bool,
    pub resolution_quality: ResolutionQuality,
}

pub struct VncSession {
    input_event_tx: mpsc::UnboundedSender<UiEvent>,
    input_event_rx: mpsc::UnboundedReceiver<UiEvent>,
    host: String,
    port: u16,
    auth_identity: GenericAuthIdentity,
    options: SessionOptions,
    wheel_speed_factor: f32,
}

impl VncSession {
    pub fn init(
        host: String,
        port: u16,
        auth_identity: GenericAuthIdentity,
        options: SessionOptions,
        wheel_speed_factor: f32,
    ) -> Self {
        let (input_event_tx, input_event_rx) = mpsc::unbounded_channel();

        Self {
            input_event_tx,
            input_event_rx,
            host,
            port,
            auth_identity,
            options,
            wheel_speed_factor,
        }
    }

    pub fn ui_event_handler(&self) -> VncUiEventHandler {
        VncUiEventHandler {
            tx: self.input_event_tx.clone(),
        }
    }

    pub async fn start(self, frontend_handle: FrontendHandle) {
        let Self {
            input_event_tx: _,
            input_event_rx,
            host,
            port,
            auth_identity,
            options,
            wheel_speed_factor,
        } = self;

        info!(%host, %port, "Connecting to server...");

        let connect_result = connect(host, port, auth_identity).await.context("connect");

        let (connection_result, mut framed) = match connect_result {
            Ok(value) => value,
            Err(error) => {
                frontend_handle.emit_connection_failure(error);
                return;
            }
        };

        info!(
            server_name = %String::from_utf8_lossy(connection_result.server_init.name.as_bytes()),
            security_type = %connection_result.security,
            version = %connection_result.version,
            "Connected"
        );

        frontend_handle.emit_connected(
            connection_result.server_init.framebuffer_width,
            connection_result.server_init.framebuffer_height,
        );

        info!("Start active session");

        let run_session = || async {
            let (session, ready_to_process) = ignite_session(&mut framed, &frontend_handle, connection_result, options)
                .await
                .context("ignite session")?;

            active_session(
                framed,
                &frontend_handle,
                input_event_rx,
                session,
                ready_to_process,
                wheel_speed_factor,
            )
            .await
            .context("active session")?;

            Ok(())
        };

        let session_result = run_session().await;

        frontend_handle.emit_terminated(session_result);
    }
}

async fn connect(
    host: String,
    port: u16,
    auth_identity: GenericAuthIdentity,
) -> anyhow::Result<(ConnectionResult, LocalTokioFramed<ErasedReadWrite>)> {
    let stream = TcpStream::connect((host.clone(), port))
        .await
        .context("couldn't connect to host using TCP")?;
    let mut framed = LocalTokioFramed::new(stream);

    trace!("TCP connection established");

    let mut connector = ClientConnector::new(auth_identity, Box::new(IronSecuritySelector));

    let connection_state = ironvnc_async::connector::connect(&mut framed, &mut connector)
        .await
        .context("VNC connection sequence failed")?;

    let mut upgraded = match connection_state {
        ConnectionState::Connected(result) => {
            // No security upgrade required at the stream level, early exit.

            let stream = framed.into_inner_no_leftover();
            let erased = LocalTokioFramed::new(Box::new(stream) as ErasedReadWrite);
            return Ok((result, erased));
        }
        ConnectionState::TransportUpgrade(upgrade_type) => {
            let stream = framed.into_inner_no_leftover();

            let upgraded = match upgrade_type.security_type() {
                SecurityType::VENCRYPT => {
                    let mut config = tokio_rustls::rustls::client::ClientConfig::builder()
                        .dangerous()
                        .with_custom_certificate_verifier(Arc::new(danger::NoCertificateVerification))
                        .with_no_client_auth();

                    // https://wiki.wireshark.org/TLS#using-the-pre-master-secret
                    // This adds support for the SSLKEYLOGFILE env variable.
                    config.key_log = Arc::new(tokio_rustls::rustls::KeyLogFile::new());

                    let server_name = ServerName::try_from(host.clone()).context("invalid subject name")?;

                    let tls_stream = tokio_rustls::TlsConnector::from(Arc::new(config))
                        .connect(server_name, stream)
                        .await
                        .context("TLS handshake failed")?;

                    LocalTokioFramed::new(Box::new(tls_stream) as ErasedReadWrite)
                }
                SecurityType::RSA_AES => {
                    let context = upgrade_type
                        .context()
                        .take()
                        .context("RA2 context is missed. Can't do transport upgrade")?;

                    let Ok(context) = context.into_any().downcast::<Ra2Context>() else {
                        bail!("Ra2Context downcast failed");
                    };

                    let ra2_stream = TokioRa2Stream::new(stream, Ra2Codec::new(context));

                    LocalTokioFramed::new(Box::new(ra2_stream) as ErasedReadWrite)
                }
                other => bail!("transport upgrade is not implemented for {other} security type"),
            };

            debug!(?upgrade_type, "Upgraded transport");
            connector.mark_transport_as_upgraded();

            upgraded
        }
    };

    let connection_state = ironvnc_async::connector::connect(&mut upgraded, &mut connector)
        .await
        .context("VNC connection sequence failed")?;

    match connection_state {
        ConnectionState::Connected(result) => Ok((result, upgraded)),
        ConnectionState::TransportUpgrade(_) => {
            bail!("double security upgrade attempted (this is a bug?)")
        }
    }
}

async fn ignite_session(
    framed: &mut LocalTokioFramed<ErasedReadWrite>,
    frontend_handle: &FrontendHandle,
    connection_result: ConnectionResult,
    options: SessionOptions,
) -> anyhow::Result<(Session, ReadyToProcess)> {
    let ConnectionResult {
        version,
        server_init,
        authenticated_data,
        security,
        ..
    } = connection_result;

    let mut builder = Session::builder(server_init)
        .with_encoding_set(crate::encodings::IronEncodingSet)
        .with_preset(rfc6143_preset)
        .with_preset(RfbextPreset)
        .with_encoding_filter(move |id| {
            let enabled = &options.enabled_encodings;

            match id {
                // Genuine encodings
                EncodingId::ARD_MVS => version == ProtocolVersion::V_ARD && enabled.contains(&id),

                // Pseudo-encodings
                EncodingId::CURSOR => !options.disable_cursor,
                EncodingId::EXTENDED_CLIPBOARD => !options.disable_clipboard,
                EncodingId::EXTENDED_DESKTOP_SIZE => true,
                EncodingId::DESKTOP_SIZE => true,
                EncodingId::CONTINUOUS_UPDATES => true,
                EncodingId::FENCE => true,
                EncodingId::COPY_RECT => true,
                EncodingId::DESKTOP_NAME => true,
                EncodingId::LAST_RECT => true,
                EncodingId::ARD_CURSOR_POSITION
                | EncodingId::ARD_DISPLAY_INFO
                | EncodingId::ARD_CURSOR_IMAGE_ALPHA
                | EncodingId::ARD_DISPLAY_INFO_2 => version == ProtocolVersion::V_ARD,

                // Fallback by checking the set of explicitly enabled genuine encodings.
                _ => enabled.contains(&id),
            }
        });

    if version == ProtocolVersion::V_ARD {
        let session_key = if let Some(AuthenticatedData::ArdSessionKey(session_key)) = authenticated_data {
            session_key
        } else {
            bail!("authenticated to ARD server, but session key is not set");
        };

        builder.add_preset(ArdPreset { session_key });

        builder.add_setup_action(SetViewerInfoAction);
        builder.add_setup_action(ArdAutoPasteboardAction::sync());
    }

    if security == SecurityType::ULTRA {
        builder.add_preset(UltraPreset);
    }

    if let Some(desktop_size) = options.requested_desktop_size {
        let flags = if options.ultra_virtual_display {
            UltraDisplayMode::Virtual.as_u32()
        } else {
            0
        };

        builder.set_desktop_size(desktop_size, flags);
    }

    let (mut session, must_poll) = builder.build();
    session.ctx.resolution_quality = options.resolution_quality;

    let mut out = WriteBuf::new();

    // Initial handling of any session event which may be enqueued during session initialization.
    let flow = poll_session_events(&mut session, frontend_handle, &[], &mut out, must_poll)
        .context("handle initial session events")?;

    // Send all the payload produced by events.
    framed.write_all(out.filled()).await?;

    let SessionFlow::Continue(ready_to_process) = flow else {
        bail!("session terminated right away");
    };

    Ok((session, ready_to_process))
}

#[instrument("session", skip_all)]
async fn active_session(
    mut framed: LocalTokioFramed<ErasedReadWrite>,
    frontend_handle: &FrontendHandle,
    mut input_event_rx: mpsc::UnboundedReceiver<UiEvent>,
    mut session: Session,
    mut ready_to_process: ReadyToProcess,
    wheel_speed_factor: f32,
) -> anyhow::Result<()> {
    let mut out = WriteBuf::new();

    'main_loop: loop {
        // Reset "filled" cursor prior to re-using the buffer.
        out.clear();
        let (frame, must_poll) = 'io_loop: loop {
            tokio::select! {
                result = framed.read_frame(|src| session.find_frame_length(src, &ready_to_process))=> {
                    if let Some(frame) = result.context("read frame")? {
                        trace!(length = frame.len(), "Frame received");

                        let must_poll = session.process_frame(&frame, &mut out, ready_to_process).context("process frame")?;

                        break 'io_loop (frame, must_poll);
                    }
                }
                input_event = input_event_rx.recv() => {
                    let input_event = input_event.context("GUI is stopped")?;

                    let must_poll = match input_event {
                        UiEvent::WindowResize { width, height } => {
                            session
                                .process_action(SetDesktopSizeAction { width, height, flags: 0 }, &mut out, ready_to_process)
                                .context("process set desktop size action")?
                        }
                        UiEvent::WindowClosed => {
                            break 'main_loop;
                        }
                        UiEvent::RedrawRequested => {
                            emit_whole_image_region(&session.ctx.framebuffer, frontend_handle);
                            continue 'io_loop;
                        }
                        UiEvent::Input(InputEvent::Key { is_down, key }) => {
                            session
                                .process_action(KeyAction { is_down, key }, &mut out, ready_to_process)
                                .context("process key action")?
                        }
                        UiEvent::Input(InputEvent::PointerMoved { x, y }) => {
                            session
                                .process_action(MovePointerAction { x, y }, &mut out, ready_to_process)
                                .context("process pointer move action")?
                        }
                        UiEvent::Input(InputEvent::MouseButton { is_down, button }) => {
                            session
                                .process_action(MouseButtonAction { is_down, button }, &mut out, ready_to_process)
                                .context("process mouse button action")?
                        }
                        UiEvent::Input(InputEvent::MouseWheelLine { delta_line_x, delta_line_y}) => {
                            session
                                .process_action(MouseWheelAction { delta_line_x: delta_line_x * wheel_speed_factor, delta_line_y: delta_line_y * wheel_speed_factor}, &mut out, ready_to_process)
                                .context("process mouse wheel action")?
                        }
                        UiEvent::Input(InputEvent::MouseWheelPixel { delta_pixel_x, delta_pixel_y, state}) => {
                            session
                                .process_action(TouchWheelAction { delta_pixel_x: delta_pixel_x * wheel_speed_factor, delta_pixel_y: delta_pixel_y * wheel_speed_factor, state }, &mut out, ready_to_process)
                                .context("process touch wheel action")?
                        }
                        UiEvent::Clipboard(clipboard) => {
                            match clipboard {
                                Clipboard::Text(text) => {
                                      session
                                        .process_action(CutTextAction { text }, &mut out, ready_to_process)
                                        .context("process clipboard pdu")?
                                }
                                Clipboard::Extended(_) => {
                                     session
                                        .process_action(CutTextActionExtended { clipboard }, &mut out, ready_to_process)
                                        .context("process clipboard pdu")?
                                }
                            }
                        }
                        UiEvent::FileDropped(path) => {
                            frontend_handle.emit_file_transfer_upload_file(path);
                            continue;
                        }
                        UiEvent::Chat(chat_event) => {
                            let action = match chat_event {
                                ChatUiEvent::Open => {
                                    UltraChatAction::Open
                                }
                                ChatUiEvent::Close => {
                                    UltraChatAction::Close
                                }
                                ChatUiEvent::Message(message) => {
                                    UltraChatAction::Message(message)
                                }
                            };

                            session
                                .process_action(action, &mut out, ready_to_process)
                                .context("process chat action")?
                        }
                        UiEvent::SetDisplay(display_id) => {
                            frontend_handle.emit_display_select_finish();
                            if session.ctx.current_display_id != display_id {
                                session
                                .process_action(ArdSetDisplayAction{ display_id }, &mut out, ready_to_process).context("process display setting action")?
                            } else {
                                continue;
                            }
                        }
                        UiEvent::SelectDisplaysRequested => {
                            let mut available_displays = session
                            .ctx
                            .displays
                            .iter()
                            .map(|(k, v)| {
                                (
                                    *k,
                                    RemoteDisplay {
                                        width: v.width,
                                        height: v.height,
                                        scale_factor: v.scale_factor,
                                    },
                                )
                            })
                            .collect::<Vec<(u32, RemoteDisplay)>>();

                            available_displays.sort_by(|first, second| first.0.cmp(&second.0));

                            frontend_handle.emit_select_display(available_displays);
                            continue;
                        }
                        UiEvent::FileTransferUI(event) => {
                            match event {
                                FileTransferUiEvent::Open => {
                                    session
                                        .process_action(
                                            FileTransferSessionOpenAction {
                                                fs_provider: Box::new(NativeFileSystemProvider),
                                                zip_archiver: Box::new(NativeZipArchiver {}),
                                            },
                                            &mut out,
                                            ready_to_process,
                                        )
                                        .context("process a file transfer session open action")?
                                },
                                FileTransferUiEvent::Close => {
                                    session
                                        .process_action(FileTransferSessionEndAction, &mut out, ready_to_process)
                                        .context("process a file transfer session close action")?
                                },
                                FileTransferUiEvent::ListDrives => {
                                    session
                                        .process_action(
                                            RequestDrivesAction,
                                            &mut out,
                                            ready_to_process,
                                        )
                                        .context("process request drives action")?
                                },
                                FileTransferUiEvent::OpenDrive(drive) => {
                                    session
                                        .process_action(RequestDirectoryContentAction{ path: format!("{drive}:\\") }, &mut out, ready_to_process)
                                        .context("process request directory content action")?
                                }
                                FileTransferUiEvent::ChangeDirectory{parent, directory_name} => {
                                    let path = if directory_name == ".." {
                                        // parent - is a path to a folder in which UI is now.
                                        // UI has current folder with the `\\` at the end.
                                        // `rsplitn` would count this as an occurrence of `\\`
                                        // and give us an empty string in the first iterator.
                                        //
                                        // For example: "C:\\Users\\Public\\"
                                        let mut path_parts = parent.rsplitn(3, '\\');
                                        // ""
                                        let _ = path_parts.next();
                                        // "Public"
                                        let _ = path_parts.next();
                                        // "C:\\Users"
                                        let base = path_parts.next();
                                        if base.is_none() || base.is_some_and(|parent| parent.is_empty()) {
                                            error!("Can't extract base path from {parent}");
                                            continue;
                                        }
                                        format!("{}\\", base.expect("checked before"))
                                    } else {
                                        format!("{parent}{directory_name}\\")
                                    };

                                    session
                                        .process_action(RequestDirectoryContentAction{ path }, &mut out, ready_to_process)
                                        .context("process request directory content action")?
                                }
                                FileTransferUiEvent::ReloadCurrentDirectory(path) => {
                                    session
                                        .process_action(RequestDirectoryContentAction{ path }, &mut out, ready_to_process)
                                        .context("process request directory content action")?
                                }
                                FileTransferUiEvent::UploadItem{file_path, dst_path, compression} => {
                                    session
                                        .process_action(FileTransferUploadAction {
                                            path: file_path,
                                            dst_path,
                                            compression,
                                            zip_archiver: Box::new(NativeZipArchiver {}),
                                        }, &mut out, ready_to_process)
                                    .context("process file transfer upload file action")?
                                }
                                FileTransferUiEvent::DownloadFile{ file_path, compression } => {
                                    session
                                        .process_action(FileDownloadAction {
                                            path: file_path,
                                            compression,
                                        }, &mut out, ready_to_process)
                                    .context("process file transfer upload file action")?
                                }
                                FileTransferUiEvent::DownloadDirectory{ file_path, compression } => {
                                     session
                                        .process_action(DirectoryDownloadAction {
                                            path: file_path,
                                            compression,
                                        }, &mut out, ready_to_process)
                                    .context("process file transfer upload file action")?
                                }
                                FileTransferUiEvent::RenameItem{ path, new_path } => {
                                    session
                                        .process_action(RenameRemoteItemAction { path, new_path, },
                                        &mut out, ready_to_process)
                                    .context("process item rename action")?
                                }
                                FileTransferUiEvent::DeleteItem{ path } => {
                                    session
                                        .process_action(DeleteRemoteFileAction { path },
                                        &mut out, ready_to_process)
                                    .context("process file delete action")?
                                }
                                FileTransferUiEvent::CreateDirectory{ path } => {
                                   session
                                        .process_action(CreateRemoteDirectoryAction { path },
                                        &mut out, ready_to_process)
                                    .context("process directory create action")?
                                }
                            }
                        }
                    };

                    break 'io_loop (bytes::Bytes::new(), must_poll);
                }
                true = ft_need_to_send_file_chunk(&session) => {
                    let must_poll = session
                        .process_action(FileTransferSendNextChunkAction, &mut out, ready_to_process)
                        .context("process send next file chunk action")?;

                    break 'io_loop (bytes::Bytes::new(), must_poll);
                }
            }
        };

        // Initial handling of any session event part enqueued during initialization.
        let flow = poll_session_events(&mut session, frontend_handle, &frame, &mut out, must_poll)
            .context("handle session events")?;

        // Send all the payload produced by the session handlers.
        framed.write_all(out.filled()).await?;

        match flow {
            SessionFlow::Continue(token) => ready_to_process = token,
            SessionFlow::Terminate => break 'main_loop,
        }

        if frontend_handle.is_closed() {
            debug!("The frontend is closed, stopping VNC session immediately...");
            break 'main_loop;
        }
    }

    // Flush any leftover output bytes.
    framed.write_all(out.filled()).await?;

    Ok(())
}

#[must_use]
enum SessionFlow {
    Continue(ReadyToProcess),
    Terminate,
}

fn poll_session_events(
    session: &mut Session,
    frontend_handle: &FrontendHandle,
    _frame: &[u8],
    out: &mut WriteBuf,
    must_poll: MustPoll,
) -> anyhow::Result<SessionFlow> {
    let mut terminate = false;
    let mut image_regions = None;

    while let Some(event) = session.pop_event(&must_poll) {
        match event {
            SessionEvent::FramebufferSetResizing { enabled } => {
                frontend_handle.emit_window_resizable(enabled);
            }
            SessionEvent::FramebufferResized { width, height } => {
                frontend_handle.emit_resolution_change(width, height);
            }
            SessionEvent::FramebufferUpdated {
                top,
                left,
                width,
                height,
            } => {
                // Zero-width updates are explicitly ignored, because it implies a null stride
                // which `imgref` will reject by panicking.
                if width == 0 {
                    continue;
                }

                let img = session.ctx.framebuffer.to_owned_sub_image(
                    usize::from(left),
                    usize::from(top),
                    usize::from(width),
                    usize::from(height),
                );

                image_regions.get_or_insert(SmallVec::new()).push(ImgRegion::new(
                    usize::from(left),
                    usize::from(top),
                    img,
                ));
            }
            SessionEvent::PointerIconRestored => {
                frontend_handle.emit_pointer_default();
            }
            SessionEvent::PointerHidden => {
                frontend_handle.emit_pointer_hidden();
            }
            SessionEvent::PointerIconChanged => {
                // TODO(#348): Implement software cursor rendering
            }
            SessionEvent::PointerMoved { x, y } => {
                frontend_handle.emit_pointer_position(x as f64, y as f64);
            }
            SessionEvent::Clipboard(clipboard) => {
                frontend_handle.emit_clipboard_update(clipboard);
            }
            SessionEvent::NewDisplaysAvailable => {
                let available_displays = session
                    .ctx
                    .displays
                    .iter()
                    .map(|(k, v)| {
                        (
                            *k,
                            RemoteDisplay {
                                width: v.width,
                                height: v.height,
                                scale_factor: v.scale_factor,
                            },
                        )
                    })
                    .collect::<Vec<(u32, RemoteDisplay)>>();
                frontend_handle.emit_select_display(available_displays);
            }
            SessionEvent::Callback(callback) => {
                callback.call(session, out).context("callback failure")?;
            }
            SessionEvent::Custom(_) => {}
            SessionEvent::Terminate => terminate = true,
            SessionEvent::FileTransfer(file_transfer_event) => match file_transfer_event {
                FileTransferEvent::SessionOpened => {
                    debug!("Opened file transfer session");
                    session.ctx.file_transfer_available = true;
                }
                FileTransferEvent::NotAvailable => {
                    warn!("File transfer is not available");
                    session.ctx.file_transfer_available = false;
                }
                FileTransferEvent::SessionEnded => {
                    debug!("Ended file transfer session");
                }
                FileTransferEvent::FileTransferStarted {
                    file_name: filename,
                    size,
                    kind,
                } => {
                    info!(filename=?filename, size = bytes_pretty_format(size), "Started file transfer");
                    session.ctx.file_transfer_ctx = Some(FileTransferCtx {
                        filename,
                        size,
                        transferred_bytes: 0,
                        kind,
                    });
                    frontend_handle.emit_file_transfer_status(FileTransferStatus::Started);
                }
                FileTransferEvent::TransferredChunk { size } => {
                    if let Some(file_transfer_ctx) = &mut session.ctx.file_transfer_ctx {
                        file_transfer_ctx.transferred_bytes += size;

                        let filename = file_transfer_ctx.filename.as_str();
                        let completeness =
                            (file_transfer_ctx.transferred_bytes as f32 / file_transfer_ctx.size as f32) * 100.0;

                        debug!("`{filename}` transfer progress: {completeness:.02}%",);
                        frontend_handle.emit_file_transfer_status(FileTransferStatus::InProgress(completeness));
                    }
                }
                FileTransferEvent::FileTransferFinished {} => {
                    let file_transfer_ctx = session
                        .ctx
                        .file_transfer_ctx
                        .as_ref()
                        .context("FileTransferCtx should be present before FileTransferFinished event")?;

                    let filename = file_transfer_ctx.filename.as_str();
                    info!(?filename, "File transfer finished");

                    session.ctx.file_transfer_ctx = None;

                    frontend_handle.emit_file_transfer_status(FileTransferStatus::Finished);

                    // After the file transfer ends, we need to send FramebufferUpdateRequest to the server,
                    // so it continues to send graphical updates.
                    request_framebuffer_full_update(session, out)?;
                }
                FileTransferEvent::FileTransferFailed { error } => {
                    error!(?error, "File transfer finished with an error");

                    frontend_handle.emit_file_transfer_status(FileTransferStatus::Finished);

                    session.ctx.file_transfer_ctx = None;

                    request_framebuffer_full_update(session, out)?;
                }
                FileTransferEvent::ReceivedContent(content) => match content {
                    ContentType::DirectoryContent { path, entries } => {
                        let offset_date_time_to_system_time = |time: OffsetDateTime| -> SystemTime {
                            SystemTime::UNIX_EPOCH + Duration::from_secs(time.unix_timestamp() as u64)
                        };

                        let entries = entries
                            .iter()
                            .map(|entry| ironvnc_softbuffer::RemoteItem {
                                ty: match entry.ty {
                                    RemoteObjectType::Directory => ironvnc_softbuffer::RemoteItemType::Directory,
                                    RemoteObjectType::File => ironvnc_softbuffer::RemoteItemType::File,
                                },
                                creation_time: offset_date_time_to_system_time(entry.creation_time),
                                access_time: offset_date_time_to_system_time(entry.access_time),
                                write_time: offset_date_time_to_system_time(entry.write_time),
                                size: entry.size,
                                name: entry.name.to_string(),
                            })
                            .collect();

                        frontend_handle.emit_file_transfer_ui_content_update(FileTransferContent::CurrentDirectory {
                            directory_path: path,
                            entries,
                        });
                    }
                    ContentType::DrivesContent(entries) => {
                        let entries = entries
                            .iter()
                            .map(|drive| RemoteDrive {
                                letter: drive.letter,
                                drive_type: match drive.drive_type {
                                    DriveType::Fixed => RemoteDriveType::Fixed,
                                    DriveType::Removable => RemoteDriveType::Removable,
                                    DriveType::CdRom => RemoteDriveType::CdRom,
                                    DriveType::Remote => RemoteDriveType::Remote,
                                },
                            })
                            .collect();

                        frontend_handle.emit_file_transfer_ui_content_update(FileTransferContent::Drives { entries });
                    }
                    ContentType::ContentRequestError { error } => {
                        error!(?error, "Error happened during a content request");
                    }
                },
                FileTransferEvent::CommandResponse { command, item, status } => {
                    info!(?status, path=?item, ?command, "Server sent command response");
                }
            },
            SessionEvent::Chat(chat_event) => match chat_event {
                ChatEvent::Open => {
                    frontend_handle.emit_chat_open();
                }
                ChatEvent::Message(message) => {
                    frontend_handle.emit_chat_message(message);
                }
                ChatEvent::Finish => {
                    frontend_handle.emit_chat_finish();
                }
            },
        }
    }

    // Send the accumulated updates.
    if let Some(image_regions) = image_regions {
        frontend_handle.emit_framebuffer_update(image_regions);
    }

    if terminate {
        Ok(SessionFlow::Terminate)
    } else {
        Ok(SessionFlow::Continue(session.poll_end(must_poll)))
    }
}

fn emit_whole_image_region(framebuffer: &Framebuffer, frontend_handle: &FrontendHandle) {
    let left = 0;
    let top = 0;

    let img = framebuffer.to_owned_sub_image(left, top, framebuffer.width(), framebuffer.height());
    let image_region = ImgRegion::new(left, top, img);

    frontend_handle.emit_single_image_region_update(image_region);
}

// It's async only to be used inside the `select!` statement.
async fn ft_need_to_send_file_chunk(session: &Session) -> bool {
    session
        .ctx
        .file_transfer_ctx
        .as_ref()
        .is_some_and(|file_transfer_ctx| file_transfer_ctx.kind == FileTransferKind::Upload)
}

fn request_framebuffer_full_update(session: &mut Session, out: &mut WriteBuf) -> anyhow::Result<()> {
    FramebufferUpdateRequest {
        incremental: false,
        x_position: 0,
        y_position: 0,
        width: cast_int!(session.ctx.framebuffer.width(), FramebufferUpdateRequest::NAME, "width")?,
        height: cast_int!(
            session.ctx.framebuffer.height(),
            FramebufferUpdateRequest::NAME,
            "height"
        )?,
    }
    .encode_buf(out)
    .context("framebuffer update request")?;

    Ok(())
}

mod danger {
    use tokio_rustls::rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
    use tokio_rustls::rustls::{pki_types, DigitallySignedStruct, Error, SignatureScheme};

    #[derive(Debug)]
    pub(super) struct NoCertificateVerification;

    impl ServerCertVerifier for NoCertificateVerification {
        fn verify_server_cert(
            &self,
            _: &pki_types::CertificateDer<'_>,
            _: &[pki_types::CertificateDer<'_>],
            _: &pki_types::ServerName<'_>,
            _: &[u8],
            _: pki_types::UnixTime,
        ) -> Result<ServerCertVerified, Error> {
            Ok(ServerCertVerified::assertion())
        }

        fn verify_tls12_signature(
            &self,
            _: &[u8],
            _: &pki_types::CertificateDer<'_>,
            _: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, Error> {
            Ok(HandshakeSignatureValid::assertion())
        }

        fn verify_tls13_signature(
            &self,
            _: &[u8],
            _: &pki_types::CertificateDer<'_>,
            _: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, Error> {
            Ok(HandshakeSignatureValid::assertion())
        }

        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            vec![
                SignatureScheme::RSA_PKCS1_SHA1,
                SignatureScheme::ECDSA_SHA1_Legacy,
                SignatureScheme::RSA_PKCS1_SHA256,
                SignatureScheme::ECDSA_NISTP256_SHA256,
                SignatureScheme::RSA_PKCS1_SHA384,
                SignatureScheme::ECDSA_NISTP384_SHA384,
                SignatureScheme::RSA_PKCS1_SHA512,
                SignatureScheme::ECDSA_NISTP521_SHA512,
                SignatureScheme::RSA_PSS_SHA256,
                SignatureScheme::RSA_PSS_SHA384,
                SignatureScheme::RSA_PSS_SHA512,
                SignatureScheme::ED25519,
                SignatureScheme::ED448,
            ]
        }
    }
}

fn bytes_pretty_format(bytes: usize) -> String {
    let mut bytes = bytes as f64;

    let mut out = String::new();
    for unit in ["B", "kiB", "MiB", "GiB"] {
        if bytes < 1024.0 {
            out = format!("{bytes:.1} {unit}");
            break;
        }

        bytes /= 1024.0;
    }

    out
}
