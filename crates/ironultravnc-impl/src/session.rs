use alloc::boxed::Box;
use alloc::string::{String, ToString};

use anyhow::{anyhow, bail, Context};
use ironultravnc_pdu::file_transfer::{
    Abort, CommandRequest, CommandResponseStatus, CommandType, FileAcceptHeader, FileAcceptHeaderStatus, FileHeader,
    FileStatus, FileTransferRequest, SystemTime, UltraFileTransfer, UltraFileTransferHeaderResponse,
    UltraFileTransferVersion,
};
use ironvnc_core::{cast_int, cast_length, Decode, Encode, EncodingId, Error, FindLength, TypeTag, VncStr, WriteBuf};
use ironvnc_file_transfer::{FileSystemProvider, WinPath, WinPathBuf, ZipArchiver};
use ironvnc_rfc6143_pdu::client::FramebufferUpdateRequest;
use ironvnc_rfc6143_pdu::server::FramebufferUpdate;
use ironvnc_session::{
    make_action_handler, FileTransferCommand, FileTransferCommandStatus, FileTransferEvent, FileTransferKind,
    FramebufferUpdateHandler, MessageHandler, Session, SessionAction, SessionCtx, SessionEvent, SessionPreset,
    SessionResult,
};

use crate::chat::{on_client_chat_action, UltraChatMessageHandler};
use crate::filesystem_traversing::{
    handle_directory_packet, on_request_directory_content_action, on_request_drives_action,
};
use crate::{FtDownloadContext, FtUploadContext, TransferStatus, UltraFileTransferCtx};

pub struct UltraPreset;

impl SessionPreset for UltraPreset {
    fn apply(&mut self, session: &mut Session) {
        // The UltraVNC server has an issue when sometimes it does not send a full initial framebuffer
        // update resulting in visual artifacts.
        // If the initial framebuffer is not full, we request a full framebuffer update again
        // with the incremental value set to 0, to prevent artifacts.
        session.register_request_update_handler(UltraFramebufferUpdate {
            incremental: false,
            initial_framebuffer: true,
            framebuffer_width: session.ctx.framebuffer.width(),
            framebuffer_height: session.ctx.framebuffer.height(),
        });

        session.register_message_handler(UltraFileTransferHandler);
        session.register_action_handler(make_action_handler(on_session_open));
        session.register_action_handler(make_action_handler(on_session_end));
        session.register_action_handler(make_action_handler(on_file_download));
        session.register_action_handler(make_action_handler(on_directory_download));
        session.register_action_handler(make_action_handler(on_file_transfer_upload));
        session.register_action_handler(make_action_handler(on_file_transfer_abort_action));
        session.register_action_handler(make_action_handler(on_send_next_file_chunk));
        session.register_action_handler(make_action_handler(on_create_remote_directory_action));
        session.register_action_handler(make_action_handler(on_delete_remote_file_action));
        session.register_action_handler(make_action_handler(on_rename_remote_item_action));

        session.register_action_handler(make_action_handler(on_client_chat_action));
        session.register_message_handler(UltraChatMessageHandler);
        session.register_action_handler(make_action_handler(on_request_drives_action));
        session.register_action_handler(make_action_handler(on_request_directory_content_action));
    }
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

                match file_transfer.write_file_chunk(file_packet) {
                    Ok(read) => {
                        ctx.event_queue
                            .enqueue(SessionEvent::FileTransfer(FileTransferEvent::TransferredChunk {
                                size: read,
                            }))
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

                    let file_name = ft_upload_ctx.file_name().to_string();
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

    file_transfer_start(ctx, file_name.to_string(), size, FileTransferKind::Download);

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

fn file_transfer_finished(ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    abort_file_transfer_session(ctx, out)?;

    // Since the file transfer is finished, enable FramebufferUpdateRequest's.
    ctx.continuous_updates = false;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished {}));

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
            width: cast_int!(session.ctx.framebuffer.width(), "FramebufferUpdateRequest", "width")?,
            height: cast_int!(session.ctx.framebuffer.height(), "FramebufferUpdateRequest", "height")?,
        }
        .encode_buf(out)
    }

    fn on_framebuffer_update(&mut self, _: &[u8], update: &FramebufferUpdate<'_>) {
        if self.initial_framebuffer {
            self.incremental = false;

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

                // If we received a full framebuffer update, we can set incremental to true.
                if usize::from(header.width) == self.framebuffer_width
                    && usize::from(header.height) == self.framebuffer_height
                {
                    self.initial_framebuffer = false;
                    self.incremental = true;
                    break;
                }
            }
        }
    }
}

/// An action to download a file or a folder from the server.
#[derive(Debug, Clone)]
pub struct FileDownloadAction {
    /// A full path to the file on the server side.
    pub path: WinPathBuf,
    /// Whether download file compressed.
    pub compression: bool,
}

impl SessionAction for FileDownloadAction {}

pub fn on_file_download(
    FileDownloadAction { path, compression }: FileDownloadAction,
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

/// An action to download a directory from the server.
#[derive(Debug, Clone)]
pub struct DirectoryDownloadAction {
    /// A full path to the directory on the server side.
    pub path: WinPathBuf,
    /// Whether download directory compressed.
    pub compression: bool,
}

impl SessionAction for DirectoryDownloadAction {}

pub fn on_directory_download(
    DirectoryDownloadAction { path, compression }: DirectoryDownloadAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    // If request a download of a folder, we can't just ask the server to download a folder under the folder path,
    // like "C:\Users\quest\test_folder". We need to send a special path if we want to download a folder, like this
    // "C:\Users\quest\[ test_folder ]".
    let folder_name = path.file_name();
    if folder_name.is_none() && folder_name.as_ref().is_some_and(|folder_name| folder_name.is_empty()) {
        return Err(anyhow::anyhow!("invalid folder name"));
    }

    let base = path.parent().map(WinPath::as_str);
    if base.is_none() && base.is_some_and(|parent| parent.is_empty()) {
        return Err(anyhow::anyhow!("can't extract base path from {path}"));
    }

    let folder_name = folder_name.expect("checked before");
    let base = base.expect("checked before");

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

/// An action to start a file upload to the server
#[derive(Clone)]
pub struct FileTransferUploadAction {
    /// Local path to the file.
    pub path: WinPathBuf,
    /// A full path to the place on the server side where to transfer the file.
    pub dst_path: WinPathBuf,
    /// Whether send file compressed.
    ///
    /// Note: if fie is already compressed, it's send as is.
    pub compression: bool,
    /// A zip archiver used for compressing files before transferring of a directory.
    pub zip_archiver: Box<dyn ZipArchiver>,
}

impl SessionAction for FileTransferUploadAction {}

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

/// An action to send next file chunk to the server.
/// The caller side is responsible to drive file sending progress.
#[derive(Clone)]
pub struct FileTransferSendNextChunkAction;

impl SessionAction for FileTransferSendNextChunkAction {}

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

        UltraFileTransfer::FilePacket(file_packet).encode_buf(out)?;

        ctx.event_queue
            .enqueue(SessionEvent::FileTransfer(FileTransferEvent::TransferredChunk { size }));
    }

    Ok(())
}

/// An action to abort an ongoing file transfer.
#[derive(Copy, Clone)]
pub struct FileTransferAbortAction;

impl SessionAction for FileTransferAbortAction {}

fn on_file_transfer_abort_action(
    _: FileTransferAbortAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    if let Err(err) = file_transfer_finished(ctx, out) {
        file_transfer_failed(ctx, anyhow!("failed to open a file transfer session: {err}"))?;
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

/// An action to open a file transfer session with UltraVNC server.
/// During session open, server sends if file transfer is available. No transfer will be possible
/// if it is not available. A file transfer session must be opened before any download/upload.
#[derive(Clone)]
pub struct FileTransferSessionOpenAction {
    pub fs_provider: Box<dyn FileSystemProvider>,
    pub zip_archiver: Box<dyn ZipArchiver>,
}

impl SessionAction for FileTransferSessionOpenAction {}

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

/// An action to end file transfer session.
/// If there's any file transfer ongoing at the time, it will be finished first.
#[derive(Copy, Clone)]
pub struct FileTransferSessionEndAction;

impl SessionAction for FileTransferSessionEndAction {}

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

/// Ask server to create a directory at given path.
#[derive(Clone)]
pub struct CreateRemoteDirectoryAction {
    /// Path to the new directory.
    pub path: WinPathBuf,
}

impl SessionAction for CreateRemoteDirectoryAction {}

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

/// Ask server to delete a file at the given path.
#[derive(Clone)]
pub struct DeleteRemoteFileAction {
    /// Path to the file to delete.
    pub path: WinPathBuf,
}

impl SessionAction for DeleteRemoteFileAction {}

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

/// Ask server to rename an item.
///
/// Although, it's defined like "rename" in _UltraVNC_ file transfer protocol,
/// the server uses [`MoveFile`] to rename, so it should be possible to move a file with this action.
///
/// [MoveFile]: https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefile
#[derive(Clone)]
pub struct RenameRemoteItemAction {
    /// Path to a file or directory to rename.
    pub path: WinPathBuf,
    /// New path for the item.
    pub new_path: WinPathBuf,
}

impl SessionAction for RenameRemoteItemAction {}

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
