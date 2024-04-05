use alloc::boxed::Box;
use alloc::string::{String, ToString};

use anyhow::{anyhow, bail, Context};
use ironultravnc_pdu::file_transfer::{
    Abort, FileAcceptHeader, FileAcceptHeaderStatus, FileHeader, FileStatus, FileTransferRequest, SystemTime,
    UltraFileTransfer, UltraFileTransferVersion,
};
use ironvnc_core::{cast_int, cast_length, Decode, Encode, Error, FindLength, TypeTag, VncStr, WriteBuf};
use ironvnc_file_transfer::StorageFactory;
use ironvnc_session::{
    make_action_handler, FileTransferEvent, FileTransferKind, MessageHandler, Session, SessionAction, SessionCtx,
    SessionEvent, SessionPreset, SessionResult,
};

use crate::{FtDownloadContext, FtUploadContext, TransferStatus, UltraFileTransferCtx};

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
                let file_transfer_ctx = ctx
                    .extensions
                    .get_mut::<UltraFileTransferCtx>()
                    .context("FileTransferCtx must be present upon file transfer start")?;

                let path = String::from_utf8_lossy(path.as_bytes()).to_string();
                debug!(?path, ?status, "Server sent file header");

                let (size, timestamp) = match status {
                    FileStatus::Opened { size, timestamp } => (size, timestamp),
                    FileStatus::Failed => {
                        file_transfer_failed(ctx, anyhow!("server failed to open the `{path}`"), out)?;
                        return Ok(());
                    }
                };

                match start_file_download(file_transfer_ctx.storage_factory.as_ref(), size, &path, timestamp, out) {
                    Ok(download_ctx) => {
                        let file_name = download_ctx.file_name().to_string();
                        file_transfer_ctx.status = TransferStatus::DownloadPending(download_ctx);

                        file_transfer_start(
                            ctx,
                            file_name,
                            cast_int!(size, "file transfer start", "size")?,
                            FileTransferKind::Download,
                        );
                    }
                    Err(err) => {
                        // Notify the server that file transfer failed to start.
                        let error = if let Err(err) = UltraFileTransfer::FileHeader(FileHeader {
                            path: VncStr::from_static(&[]),
                            status: FileStatus::Failed,
                        })
                        .encode_buf(out)
                        .context("Failed to inform server that file transfer couldn't start :{err}")
                        {
                            err
                        } else {
                            anyhow!("Failed to start file transfer: {err}")
                        };

                        file_transfer_failed(ctx, error, out)?;
                    }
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
                    file_transfer_failed(ctx, anyhow!("server sent EOF because an error happened"), out)?;
                } else {
                    match file_transfer.finish_file_reception(out) {
                        Ok(()) => {
                            file_transfer_finish(ctx)?;
                        }
                        Err(err) => file_transfer_failed(ctx, err, out)?,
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
                        file_transfer_failed(ctx, err, out)?;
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
                    file_transfer_failed(ctx, anyhow!("server requested an abort"), out)?;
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
                    file_transfer_failed(
                        ctx,
                        anyhow!("server couldn't create the {file_name} for some reason"),
                        out,
                    )?;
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

                debug!("Server sent file checksums");
                if let TransferStatus::UploadPending(ft_upload_ctx) = &mut file_transfer_ctx.status {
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
    storage_factory: &dyn StorageFactory,
    size: u64,
    filepath: &str,
    timestamp: Option<SystemTime>,
    out: &mut WriteBuf,
) -> SessionResult<FtDownloadContext> {
    let filename = filepath
        .rsplit('\\')
        .next()
        .ok_or_else(|| anyhow!("{filepath} is not a valid path"))?;

    if filename.is_empty() {
        bail!("{filepath} is not a valid path");
    }

    let size = cast_length!(size, "start file transfer", "size")?;

    let file_transfer = FtDownloadContext::start(storage_factory, size, filename, timestamp, out)?;

    Ok(file_transfer)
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
        .context("FileTransferCtx must be present upon receiving UltraFileTransfer message")?;

    file_transfer_ctx.file_transfer_finish();

    // Since the file transfer is finished, enable FramebufferUpdateRequest's.
    ctx.continuous_updates = false;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished {}));

    Ok(())
}

fn file_transfer_abort(ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present upon receiving UltraFileTransfer message")?;

    file_transfer_ctx.session_abort(out)?;

    // Since the file transfer is finished, enable FramebufferUpdateRequest's.
    ctx.continuous_updates = false;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished {}));

    Ok(())
}

fn file_transfer_failed(ctx: &mut SessionCtx, error: anyhow::Error, out: &mut WriteBuf) -> SessionResult<()> {
    // Since the file transfer is finished, enable FramebufferUpdateRequest's.
    ctx.continuous_updates = false;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed {
            error,
        }));

    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present upon receiving UltraFileTransfer message")?;
    file_transfer_ctx.session_abort(out)?;

    Ok(())
}

#[derive(Debug, Clone)]
pub struct FileDownloadAction {
    pub path: String,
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
        .context("FileTransferCtx must be present upon FileDownloadAction")?;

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

#[derive(Debug, Clone)]
pub struct FileTransferUploadAction {
    pub path: String,
    pub dst_path: String,
    pub file_name: String,
    pub compression: bool,
}

impl SessionAction for FileTransferUploadAction {}

fn on_file_transfer_upload(
    FileTransferUploadAction {
        path,
        dst_path,
        file_name,
        compression,
    }: FileTransferUploadAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present upon FileTransferUploadAction")?;

    if !file_transfer_ctx.is_session_open() {
        bail!("can't upload a file since session is not opened");
    }

    match FtUploadContext::start(
        file_transfer_ctx.storage_factory.as_ref(),
        &path,
        &dst_path,
        file_name,
        compression,
        out,
    ) {
        Ok(upload) => {
            file_transfer_ctx.status = TransferStatus::UploadPending(upload);
        }
        Err(err) => {
            file_transfer_failed(ctx, anyhow!("failed to handle {} file upload :{err}", path), out)?;
        }
    }

    Ok(())
}

#[derive(Clone)]
pub struct FileTransferSendNextChunkAction;

impl SessionAction for FileTransferSendNextChunkAction {}

fn on_send_next_file_chunk(
    _: FileTransferSendNextChunkAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    if let Err(err) = on_send_next_file_chunk_impl(ctx, out) {
        file_transfer_failed(ctx, anyhow!("failed to send next file chunk to the server:{err}"), out)?;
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
        bail!("SendNextFileChunkAction, but there isn't a ongoing file transfer");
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

#[derive(Copy, Clone)]
pub struct FileTransferAbortAction;

impl SessionAction for FileTransferAbortAction {}

fn on_file_transfer_abort_action(
    _: FileTransferAbortAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    if let Err(err) = file_transfer_abort(ctx, out) {
        file_transfer_failed(ctx, anyhow!("failed to open session: {err}"), out)?;
    }

    Ok(())
}

fn try_to_open_session(ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present before session open action")?;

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
    .context("failed to send permission request")?;

    ctx.extensions.insert(UltraFileTransferCtx {
        status: TransferStatus::SessionIdle,
        storage_factory,
        file_transfer_available: None,
        server_version: None,
    });

    Ok(())
}

#[derive(Copy, Clone)]
pub struct FileTransferSessionEndAction;

impl SessionAction for FileTransferSessionEndAction {}

fn on_session_end(_: FileTransferSessionEndAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present before session end action")?;

    if file_transfer_ctx.is_session_running() {
        file_transfer_finish(ctx)?;
    }

    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present before session end action")?;

    file_transfer_ctx.session_end(out)?;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::SessionEnded));

    Ok(())
}
