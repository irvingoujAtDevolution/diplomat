use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};

use anyhow::{anyhow, bail, Context};
use ironultravnc_pdu::chat::{UltraChatCommand, UltraChatMessage};
use ironultravnc_pdu::file_transfer::{
    Abort, FileAcceptHeader, FileAcceptHeaderStatus, FileHeader, FileStatus, FileTransferRequest, SystemTime,
    UltraFileTransfer, UltraFileTransferVersion,
};
use ironvnc_core::{cast_int, cast_length, Decode, Encode, Error, FindLength, TypeTag, VncStr, WriteBuf};
use ironvnc_file_transfer::StorageFactory;
use ironvnc_session::{
    make_action_handler, ChatEvent, FileTransferEvent, FileTransferKind, MessageHandler, Session, SessionAction,
    SessionCtx, SessionEvent, SessionPreset, SessionResult,
};

use crate::{file_name_from_path, FtDownloadContext, FtUploadContext, TransferStatus, UltraFileTransferCtx};

pub struct UltraPreset;

impl SessionPreset for UltraPreset {
    fn apply(&mut self, session: &mut Session) {
        session.register_message_handler(UltraFileTransferHandler);
        session.register_action_handler(make_action_handler(on_session_open));
        session.register_action_handler(make_action_handler(on_session_end));
        session.register_action_handler(make_action_handler(on_file_download));
        session.register_action_handler(make_action_handler(on_file_transfer_upload));
        session.register_action_handler(make_action_handler(on_file_transfer_abort_action));
        session.register_action_handler(make_action_handler(on_send_next_file_chunk));

        session.register_action_handler(make_action_handler(on_client_chat_action));
        session.register_message_handler(UltraChatMessageHandler);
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
            UltraFileTransfer::DirectoryPacket(packet) => {
                info!(?packet, "Server sent content response");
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
                    let error = if let Err(err) = UltraFileTransfer::FileHeader(FileHeader {
                        path: VncStr::new(),
                        status: FileStatus::Failed,
                    })
                    .encode_buf(out)
                    .with_context(|| format!("Failed to inform server that file transfer couldn't start: {err}"))
                    {
                        err
                    } else {
                        anyhow!("Failed to start file transfer: {err}")
                    };

                    file_transfer_failed(ctx, error)?;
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
            | UltraFileTransfer::SessionEnd => {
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

    let file_name = file_name_from_path(path).with_context(|| anyhow!("`{path}` is not a valid path"))?;

    let size = cast_length!(size, "start file download", "size")?;

    file_transfer_ctx.status = TransferStatus::DownloadPending(FtDownloadContext::start(
        file_transfer_ctx.storage_factory.as_ref(),
        size,
        file_name.as_str(),
        timestamp,
        out,
    )?);

    file_transfer_start(ctx, file_name, size, FileTransferKind::Download);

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

/// An action to download a file from the server.
#[derive(Debug, Clone)]
pub struct FileDownloadAction {
    /// A full path to the file on the server side.
    pub path: String,
    /// /// Whether download file compressed.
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
        path: VncStr::from_slice(path.as_bytes()),
    })
    .encode_buf(out)?;

    Ok(())
}

/// An action to start a file upload to the server
#[derive(Debug, Clone)]
pub struct FileTransferUploadAction {
    /// Local path to the file.
    pub path: String,
    /// A full path to the place on the server side where to transfer the file.
    pub dst_path: String,
    /// Whether send file compressed.
    ///
    /// Note: if fie is already compressed, it's send as is.
    pub compression: bool,
}

impl SessionAction for FileTransferUploadAction {}

fn on_file_transfer_upload(
    FileTransferUploadAction {
        path,
        dst_path,
        compression,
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
        file_transfer_ctx.storage_factory.as_ref(),
        &path,
        &dst_path,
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
    pub storage_factory: Box<dyn StorageFactory>,
}

impl SessionAction for FileTransferSessionOpenAction {}

fn on_session_open(
    FileTransferSessionOpenAction { storage_factory }: FileTransferSessionOpenAction,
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
        storage_factory,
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

#[derive(Clone)]
pub enum UltraChatAction {
    Message(String),
    Open,
    Close,
}

impl SessionAction for UltraChatAction {}

pub fn on_client_chat_action(action: UltraChatAction, out: &mut WriteBuf) -> SessionResult<()> {
    let message = match action {
        UltraChatAction::Message(mut message) => {
            // UltraVNC expects each incoming messages to take a single line otherwise the messages end up
            // be wrapped into a single line. We need to add a Windows new line to each message.
            message.push_str("\r\n");
            UltraChatMessage::Text(VncStr::from_bytes(message.into_bytes()))
        }
        UltraChatAction::Open => UltraChatMessage::Command(UltraChatCommand::Open),
        UltraChatAction::Close => UltraChatMessage::Command(UltraChatCommand::Close),
    };

    message.encode_buf(out)?;

    Ok(())
}

struct UltraChatMessageHandler;

impl MessageHandler for UltraChatMessageHandler {
    fn interest(&self) -> u8 {
        UltraChatMessage::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        UltraChatMessage::find_frame_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()> {
        let message = UltraChatMessage::decode(frame)?;
        match message {
            UltraChatMessage::Text(text) => {
                // UltraVNC sends messages with Windows style newlines ("\r\n") present.
                // We want the messages to be without newlines, so it's why they're removed here.
                let text = String::from_utf8_lossy(text.as_bytes()).replace(['\r', '\n'], "");

                ctx.event_queue.enqueue(SessionEvent::Chat(ChatEvent::Message(text)))
            }
            UltraChatMessage::Command(command) => match command {
                UltraChatCommand::Open => {
                    ctx.event_queue.enqueue(SessionEvent::Chat(ChatEvent::Open));
                    UltraChatMessage::Command(UltraChatCommand::Open).encode_buf(out)?;
                }
                UltraChatCommand::Finish | UltraChatCommand::Close => {
                    ctx.event_queue.enqueue(SessionEvent::Chat(ChatEvent::Finish))
                }
            },
        }

        Ok(())
    }
}
