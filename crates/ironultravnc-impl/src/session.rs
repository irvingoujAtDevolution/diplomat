use alloc::string::{String, ToString as _};

use anyhow::{Context as _, anyhow, bail};
use ironultravnc_pdu::file_transfer::{
    Abort, CommandRequest, CommandResponseStatus, CommandType, FileAcceptHeader, FileAcceptHeaderStatus, FileHeader,
    FilePacket, FileStatus, FileTransferRequest, SystemTime, UltraFileTransfer, UltraFileTransferHeaderResponse,
    UltraFileTransferVersion,
};
use ironvnc_core::{
    Decode as _, Encode as _, EncodingId, Error, FindLength as _, RectangleHeader, TypeTag as _, VncStr, WriteBuf,
    cast_int, cast_length,
};
use ironvnc_file_transfer::WinPath;
use ironvnc_file_transfer::action::{
    CreateRemoteDirectoryAction, DeleteRemoteFileAction, DirectoryDownloadAction, FileDownloadAction,
    FileTransferSendNextChunkAction, FileTransferSessionEndAction, FileTransferSessionOpenAction,
    FileTransferUploadAction, RenameRemoteItemAction,
};
use ironvnc_input::Keysym;
use ironvnc_rfbext_pdu::screen::ExtendedDesktopSize;
use ironvnc_rfc6143_impl::KeyAction;
use ironvnc_rfc6143_pdu::client::{FramebufferUpdateRequest, KeyEvent};
use ironvnc_rfc6143_pdu::server::FramebufferUpdate;
use ironvnc_session::{
    FileTransferCommand, FileTransferCommandStatus, FileTransferEvent, FileTransferKind, FramebufferUpdateHandler,
    MessageHandler, Session, SessionCtx, SessionEvent, SessionPreset, SessionResult, make_action_handler,
    make_rectangle_handler,
};
use tracing::{debug, info, trace, warn};

use crate::chat::{UltraChatMessageHandler, on_client_chat_action};
use crate::filesystem_traversing::{
    handle_directory_packet, on_request_directory_content_action, on_request_drives_action,
};
use crate::{FtDownloadContext, FtUploadContext, TransferStatus, UltraFileTransferCtx};

pub struct UltraPreset;

impl SessionPreset for UltraPreset {
    fn apply(&mut self, session: &mut Session) -> SessionResult<()> {
        session.register_request_update_handler(UltraFramebufferUpdate {
            incremental: false,
            initial_framebuffer: true,
            framebuffer_width: session.ctx().framebuffer.width(),
            framebuffer_height: session.ctx().framebuffer.height(),
        });

        session.register_action_handler(make_action_handler(on_key));

        session.register_message_handler(UltraFileTransferHandler);
        session.register_action_handler(make_action_handler(on_session_open));
        session.register_action_handler(make_action_handler(on_session_end));
        session.register_action_handler(make_action_handler(on_file_download));
        session.register_action_handler(make_action_handler(on_directory_download));
        session.register_action_handler(make_action_handler(on_file_transfer_upload));
        session.register_action_handler(make_action_handler(on_send_next_file_chunk));
        session.register_action_handler(make_action_handler(on_create_remote_directory_action));
        session.register_action_handler(make_action_handler(on_delete_remote_file_action));
        session.register_action_handler(make_action_handler(on_rename_remote_item_action));

        session.register_action_handler(make_action_handler(on_client_chat_action));
        session.register_message_handler(UltraChatMessageHandler);
        session.register_action_handler(make_action_handler(on_request_drives_action));
        session.register_action_handler(make_action_handler(on_request_directory_content_action));

        Ok(())
    }

    fn post_apply(&mut self, session: &mut Session) {
        // In case of UltraVNC, the server does indicate that it supports resizing
        // via ExtendedDesktopSize, but doesn't respond to SetDesktopSize messages.
        // Because of that, we need to override the handler with one that disables
        // FramebufferSetResizing session events.
        session.register_rectangle_handler(make_rectangle_handler(on_extended_desktop_size));
    }
}

pub fn on_extended_desktop_size(
    extended_desktop_size: ExtendedDesktopSize,
    ctx: &mut SessionCtx,
    header: RectangleHeader,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let result = ironvnc_rfbext_impl::on_extended_desktop_size(extended_desktop_size, ctx, header, out);

    ctx.event_queue.tamper().for_each(|event| {
        if let SessionEvent::FramebufferSetResizing { enabled } = event {
            *enabled = false;
        }
    });

    result
}

fn on_key(KeyAction { is_down, mut key }: KeyAction, out: &mut WriteBuf) -> SessionResult<()> {
    // UltraVNC doesn't handle the `Meta` key as the `Windows` key.
    // Therefore, we need to convert it to the `Super` key.
    if key == Keysym::Meta_L {
        key = Keysym::Super_L;
    }

    trace!(is_down, ?key, "Key event");

    KeyEvent {
        down_flag: is_down,
        key: key.raw(),
    }
    .encode_buf(out)?;

    Ok(())
}

struct UltraFileTransferHandler;
impl MessageHandler for UltraFileTransferHandler {
    fn interest(&self) -> u8 {
        UltraFileTransfer::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        UltraFileTransfer::find_frame_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()> {
        let message = UltraFileTransfer::decode(frame)?;

        match message {
            UltraFileTransfer::DirectoryPacket(packet) => handle_directory_packet(packet, ctx)?,
            UltraFileTransfer::CommandResponse(response) => {
                let command = match response.command_type() {
                    CommandType::CreateDirectory => FileTransferCommand::CreateDirectory,
                    CommandType::DeleteFile => FileTransferCommand::DeleteFile,
                    CommandType::Rename { new_path } => FileTransferCommand::RenameFile {
                        new_path: String::from_utf8_lossy(new_path.as_bytes()).to_string(),
                    },
                };

                let status = match response.status() {
                    CommandResponseStatus::Succeed => FileTransferCommandStatus::Succeed,
                    CommandResponseStatus::Failed => FileTransferCommandStatus::Failed,
                };

                let event = FileTransferEvent::CommandResponse {
                    command,
                    item: String::from_utf8_lossy(response.item().as_bytes()).to_string(),
                    status,
                };

                ctx.event_queue.enqueue(SessionEvent::FileTransfer(event));
            }
            UltraFileTransfer::FileHeader(FileHeader { status, path }) => {
                let path = String::from_utf8_lossy(path.as_bytes()).to_string();
                debug!(?path, ?status, "Server sent file header");

                let (size, timestamp) = match status {
                    FileStatus::Opened { size, timestamp } => (size, timestamp),
                    FileStatus::Failed => {
                        file_transfer_failed(ctx, anyhow!("server failed to open the `{path}`"))?;
                        return Ok(());
                    }
                };

                if let Err(err) = start_file_download(ctx, size, &path, timestamp, out) {
                    // Notify the server that file transfer failed to start.
                    UltraFileTransferHeaderResponse::reject().encode_buf(out)?;

                    file_transfer_failed(ctx, anyhow!("failed to start file transfer: {err}"))?;
                }
            }
            UltraFileTransfer::Eof => {
                let file_transfer_ctx = ctx
                    .extensions
                    .get_mut::<UltraFileTransferCtx>()
                    .context("FileTransferCtx must be present upon receiving EndOfFile message")?;

                let TransferStatus::DownloadPending(file_transfer) = &mut file_transfer_ctx.status else {
                    bail!("server sent EOF, but there isn't an ongoing download");
                };

                if !file_transfer.is_finished() {
                    file_transfer_failed(ctx, anyhow!("server sent EOF because an error happened"))?;
                } else {
                    match file_transfer.finish_file_reception(out) {
                        Ok(()) => {
                            file_transfer_finish(ctx)?;
                        }
                        Err(err) => file_transfer_failed(ctx, err)?,
                    }
                };
            }
            UltraFileTransfer::FilePacket(file_packet) => {
                let file_transfer_ctx = ctx
                    .extensions
                    .get_mut::<UltraFileTransferCtx>()
                    .context("FileTransferCtx must be present upon receiving FilePacket message")?;

                trace!(%file_packet, "Server sent a file chunk");

                let TransferStatus::DownloadPending(file_transfer) = &mut file_transfer_ctx.status else {
                    bail!("server sent FilePacket, but there isn't an ongoing download");
                };

                let delta_packet = matches!(file_packet, FilePacket::Delta(_));

                match file_transfer.write_file_chunk(file_packet) {
                    Ok(read) => {
                        let event = if delta_packet {
                            FileTransferEvent::DeltaTransfer { size: read }
                        } else {
                            FileTransferEvent::TransferredChunk { size: read }
                        };

                        ctx.event_queue.enqueue(SessionEvent::FileTransfer(event));
                    }
                    Err(err) => {
                        abort_file_transfer_session(ctx, out)?;
                        file_transfer_failed(ctx, err)?;
                    }
                }
            }
            UltraFileTransfer::Abort(Abort { permission, .. }) => {
                let file_transfer_ctx = ctx
                    .extensions
                    .get_mut::<UltraFileTransferCtx>()
                    .context("FileTransferCtx must be present upon receiving Abort message")?;

                if file_transfer_ctx.status.is_running() {
                    debug!("Received file transfer abort...Closing session");
                    file_transfer_ctx.file_transfer_finish();
                    file_transfer_failed(ctx, anyhow!("server requested an abort"))?;
                } else {
                    // If server sent Abort without an active transfer, we are dealing with FT protocol version 1
                    // In this case, the value represents file transfer permission:
                    // * u32::MAX - File transfer is not allowed.
                    // * Other - File transfer is available.
                    file_transfer_ctx.server_version = Some(UltraFileTransferVersion::OLD);

                    file_transfer_ctx.file_transfer_available = if permission == u32::MAX {
                        Some(false)
                    } else {
                        Some(true)
                    };

                    try_to_open_session(ctx, out)?;
                }
            }
            UltraFileTransfer::FileTransferAccess(file_transfer_access) => {
                let file_transfer_ctx = ctx
                    .extensions
                    .get_mut::<UltraFileTransferCtx>()
                    .context("FileTransferCtx must be present upon receiving FileTransferAccess message")?;

                info!(allowed = ?file_transfer_access.allowed, "Server responded if file transfer allowed");
                file_transfer_ctx.file_transfer_available = Some(file_transfer_access.allowed);

                // Using FileTransferAccess means that the server supports at least the new V2 FT protocol.
                file_transfer_ctx.server_version = Some(UltraFileTransferVersion::V2);

                try_to_open_session(ctx, out)?;
            }
            UltraFileTransfer::FileAcceptHeader(FileAcceptHeader { path, status }) => {
                let file_transfer_ctx = ctx
                    .extensions
                    .get_mut::<UltraFileTransferCtx>()
                    .context("FileTransferCtx must be present upon receiving FileAcceptHeader message")?;

                let TransferStatus::UploadPending(ft_upload_ctx) = &file_transfer_ctx.status else {
                    bail!("server sent FileAcceptHeader, but there isn't an ongoing upload");
                };

                let file_name = String::from_utf8_lossy(path.as_bytes());
                if status == FileAcceptHeaderStatus::Failed {
                    file_transfer_ctx.file_transfer_finish();
                    file_transfer_failed(ctx, anyhow!("server couldn't create the `{file_name}` for some reason"))?;
                } else {
                    info!(?file_name, "Server created the file");

                    let file_name = ft_upload_ctx.file_name().to_owned();
                    let size = ft_upload_ctx.remaining_bytes();
                    file_transfer_start(ctx, file_name, size, FileTransferKind::Upload);
                }
            }
            UltraFileTransfer::FileChecksums(checksums) => {
                let file_transfer_ctx = ctx
                    .extensions
                    .get_mut::<UltraFileTransferCtx>()
                    .context("FileTransferCtx must be present upon receiving FileChecksums message")?;

                if let TransferStatus::UploadPending(ft_upload_ctx) = &mut file_transfer_ctx.status {
                    debug!("Server sent file checksums");
                    ft_upload_ctx.set_checksums(checksums.0.to_vec());
                } else {
                    warn!("Server sent file checksums, but there isn't an ongoing upload");
                }
            }
            UltraFileTransfer::FileTransferOffer(_)
            | UltraFileTransfer::DirectoryContentRequest(_)
            | UltraFileTransfer::FileTransferRequest(_)
            | UltraFileTransfer::SessionStart
            | UltraFileTransfer::SessionEnd
            | UltraFileTransfer::CommandRequest(_) => {
                warn!(
                    ?message,
                    "Server sent message which is only expected to be sent by the client side"
                );
            }
        }

        Ok(())
    }
}

fn start_file_download(
    ctx: &mut SessionCtx,
    size: u64,
    path: &str,
    timestamp: Option<SystemTime>,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present upon file transfer start")?;

    let size: usize = cast_int!(size, "start file download", "size")?;

    let file_name = WinPath::new(path)
        .file_name()
        .with_context(|| anyhow!("`{path}` is not a valid path"))?;

    let size = cast_length!(size, "start file download", "size")?;

    file_transfer_ctx.status = TransferStatus::DownloadPending(FtDownloadContext::start(
        file_transfer_ctx.fs_provider.boxed_clone(),
        file_transfer_ctx.zip_archiver.boxed_clone(),
        size,
        file_name,
        timestamp,
        out,
    )?);

    file_transfer_start(ctx, file_name.to_owned(), size, FileTransferKind::Download);

    Ok(())
}

fn file_transfer_start(ctx: &mut SessionCtx, file_name: String, size: usize, kind: FileTransferKind) {
    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            file_name,
            size,
            kind,
        }));

    // We're not supposed to send FramebufferUpdateRequest's while there's an active file transfer.
    // Disable the requests explicitly.
    ctx.continuous_updates = true;
}

fn file_transfer_finish(ctx: &mut SessionCtx) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present before a file transfer finish")?;

    file_transfer_ctx.file_transfer_finish();

    // Since the file transfer is finished, enable FramebufferUpdateRequest's.
    ctx.continuous_updates = false;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished {}));

    Ok(())
}

fn abort_file_transfer_session(ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    ctx.extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present upon to abort a file transfer session")?
        .session_abort(out)?;

    Ok(())
}

fn file_transfer_failed(ctx: &mut SessionCtx, error: anyhow::Error) -> SessionResult<()> {
    // Since the file transfer is finished, enable FramebufferUpdateRequest's.
    ctx.continuous_updates = false;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed {
            error,
        }));

    Ok(())
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct UltraFramebufferUpdate {
    incremental: bool,
    initial_framebuffer: bool,
    framebuffer_width: usize,
    framebuffer_height: usize,
}

impl FramebufferUpdateHandler for UltraFramebufferUpdate {
    fn request_update(&self, session: &Session, out: &mut WriteBuf) -> Result<usize, Error> {
        FramebufferUpdateRequest {
            incremental: self.incremental,
            x_position: 0,
            y_position: 0,
            width: cast_int!(session.ctx().framebuffer.width(), "FramebufferUpdateRequest", "width")?,
            height: cast_int!(session.ctx().framebuffer.height(), "FramebufferUpdateRequest", "height")?,
        }
        .encode_buf(out)
    }

    fn on_framebuffer_update(&mut self, _: &[u8], update: &FramebufferUpdate<'_>) {
        // The UltraVNC server has an issue when sometimes it does not send a full initial framebuffer
        // update resulting in visual artifacts.
        // If the initial framebuffer is not full, we request a full framebuffer update again
        // with the incremental value set to 0, to prevent artifacts.

        struct Region {
            left: u16,
            top: u16,
            right: u16,
            bottom: u16,
        }

        if self.initial_framebuffer {
            self.incremental = false;

            let mut updated_region = Region {
                left: u16::MAX,
                top: u16::MAX,
                right: 0,
                bottom: 0,
            };

            if update.rectangles.is_empty() {
                return;
            }

            for rectangle in &update.rectangles {
                let header = rectangle.header;

                // https://github.com/rfbproto/rfbproto/blob/d1d7091e46fbacf9a72f69a1cb06bf06b9589493/rfbproto.rst#extendeddesktopsize-pseudo-encoding
                // A consequence of this is that a client must not respond to an ExtendedDesktopSize
                // rectangle by sending a FramebufferUpdateRequest with incremental set to zero.
                // Doing so would make the system go into an infinite loop.
                if header.encoding_type == EncodingId::EXTENDED_DESKTOP_SIZE {
                    self.incremental = true;
                    return;
                }

                updated_region.left = updated_region.left.min(header.x_position);
                updated_region.top = updated_region.top.min(header.y_position);
                updated_region.right = updated_region.right.max(header.x_position.saturating_add(header.width));
                updated_region.bottom = updated_region
                    .bottom
                    .max(header.y_position.saturating_add(header.height));
            }

            #[expect(
                clippy::arithmetic_side_effects,
                reason = "`updated_region.right` >= `updated_region.left`, so it can't underflow"
            )]
            let updated_region_width = usize::from(updated_region.right - updated_region.left);
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "`updated_region.bottom` >= `updated_region.top`, so it can't underflow"
            )]
            let updated_region_height = usize::from(updated_region.bottom - updated_region.top);

            // If we received a full framebuffer update, we can set incremental to true.
            if updated_region_width == self.framebuffer_width && updated_region_height == self.framebuffer_height {
                self.initial_framebuffer = false;
                self.incremental = true;
            }
        }
    }
}

pub fn on_file_download(
    FileDownloadAction { path, compression, .. }: FileDownloadAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present before a file download")?;

    if !file_transfer_ctx.is_session_open() {
        bail!("can't download a file since session is not opened");
    }

    UltraFileTransfer::FileTransferRequest(FileTransferRequest {
        compression,
        path: VncStr::from_slice(path.as_str().as_bytes()),
    })
    .encode_buf(out)?;

    Ok(())
}

pub fn on_directory_download(
    DirectoryDownloadAction { path, compression }: DirectoryDownloadAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    // If request a download of a folder, we can't just ask the server to download a folder under the folder path,
    // like "C:\Users\quest\test_folder". We need to send a special path if we want to download a folder, like this
    // "C:\Users\quest\[ test_folder ]".
    let Some(folder_name) = path.file_name() else {
        bail!("invalid folder name");
    };
    if folder_name.is_empty() {
        bail!("folder name is empty");
    }

    let Some(base) = path.parent().map(WinPath::as_str) else {
        bail!("can't extract base path from {path}");
    };
    if base.is_empty() {
        bail!("base path of {path} is empty");
    }

    let path = format!("{base}\\[ {folder_name} ]");

    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present before a file download")?;

    if !file_transfer_ctx.is_session_open() {
        bail!("can't download a file since session is not opened");
    }

    UltraFileTransfer::FileTransferRequest(FileTransferRequest {
        compression,
        path: VncStr::from_slice(path.as_bytes()),
    })
    .encode_buf(out)?;

    Ok(())
}

fn on_file_transfer_upload(
    FileTransferUploadAction {
        path,
        dst_path,
        compression,
        zip_archiver,
    }: FileTransferUploadAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present before a file upload action")?;

    if !file_transfer_ctx.is_session_open() {
        bail!("can't upload `{path}` since session is not opened");
    }

    match FtUploadContext::start(
        file_transfer_ctx.fs_provider.as_ref(),
        zip_archiver,
        path.as_str(),
        dst_path.as_str(),
        compression,
        out,
    ) {
        Ok(upload) => {
            file_transfer_ctx.status = TransferStatus::UploadPending(upload);
        }
        Err(err) => {
            abort_file_transfer_session(ctx, out)?;
            file_transfer_failed(ctx, anyhow!("failed to handle `{path}` file upload: {err}"))?;
        }
    }

    Ok(())
}

fn on_send_next_file_chunk(
    _: FileTransferSendNextChunkAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    if let Err(err) = on_send_next_file_chunk_impl(ctx, out) {
        abort_file_transfer_session(ctx, out)?;
        file_transfer_failed(ctx, anyhow!("failed to send next file chunk to the server: {err}"))?;
        return Ok(());
    }

    Ok(())
}

fn on_send_next_file_chunk_impl(ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present upon sending the next file chunk")?;

    let TransferStatus::UploadPending(file_transfer) = &mut file_transfer_ctx.status else {
        bail!("sending next file chunk, but there isn't a ongoing file transfer");
    };

    if file_transfer.is_finished() {
        UltraFileTransfer::Eof.encode_buf(out)?;

        file_transfer.finish_file_reception()?;

        file_transfer_finish(ctx)?;
    } else {
        let file_packet = file_transfer.read_file_chunk()?;

        let size = file_packet.size()?;

        let event = if let FilePacket::Delta(_) = file_packet {
            FileTransferEvent::DeltaTransfer { size }
        } else {
            FileTransferEvent::TransferredChunk { size }
        };

        UltraFileTransfer::FilePacket(file_packet).encode_buf(out)?;

        ctx.event_queue.enqueue(SessionEvent::FileTransfer(event));
    }

    Ok(())
}

fn try_to_open_session(ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present before a file transfer session open action")?;

    if file_transfer_ctx
        .file_transfer_available
        .is_some_and(|available| available)
    {
        file_transfer_ctx.session_open(out)?;

        ctx.event_queue
            .enqueue(SessionEvent::FileTransfer(FileTransferEvent::SessionOpened))
    } else {
        ctx.event_queue
            .enqueue(SessionEvent::FileTransfer(FileTransferEvent::NotAvailable))
    }

    Ok(())
}

fn on_session_open(
    FileTransferSessionOpenAction {
        fs_provider,
        zip_archiver,
    }: FileTransferSessionOpenAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    // UltraVNC uses Abort message to request file transfer permission.
    UltraFileTransfer::Abort(Abort {
        permission: 0,
        version: UltraFileTransferVersion::V3,
    })
    .encode_buf(out)
    .context("failed to send a file transfer permission request to the server")?;

    ctx.extensions.insert(UltraFileTransferCtx {
        status: TransferStatus::SessionIdle,
        fs_provider,
        zip_archiver,
        file_transfer_available: None,
        server_version: None,
    });

    Ok(())
}

fn on_session_end(_: FileTransferSessionEndAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present before the session end action")?;

    if file_transfer_ctx.is_session_running() {
        file_transfer_finish(ctx)?;
    }

    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present before the session end action")?;

    file_transfer_ctx.session_end(out)?;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::SessionEnded));

    Ok(())
}

fn on_create_remote_directory_action(
    CreateRemoteDirectoryAction { path }: CreateRemoteDirectoryAction,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    UltraFileTransfer::CommandRequest(CommandRequest::new(
        CommandType::CreateDirectory,
        VncStr::from_slice(path.as_str().as_bytes()),
    )?)
    .encode_buf(out)?;

    debug!(?path, "Requested to create a directory");

    Ok(())
}

fn on_delete_remote_file_action(
    DeleteRemoteFileAction { path }: DeleteRemoteFileAction,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    UltraFileTransfer::CommandRequest(CommandRequest::new(
        CommandType::DeleteFile,
        VncStr::from_slice(path.as_str().as_bytes()),
    )?)
    .encode_buf(out)?;

    info!(?path, "Requested to delete a file");

    Ok(())
}

fn on_rename_remote_item_action(
    RenameRemoteItemAction { path, new_path }: RenameRemoteItemAction,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    UltraFileTransfer::CommandRequest(CommandRequest::new(
        CommandType::Rename {
            new_path: new_path.as_str().into(),
        },
        VncStr::from_slice(path.as_str().as_bytes()),
    )?)
    .encode_buf(out)?;

    debug!(?path, "Requested to delete a file");

    Ok(())
}
