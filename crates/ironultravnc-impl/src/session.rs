use anyhow::{anyhow, Context};
use ironultravnc_pdu::file_transfer::{
    Abort, FileAcceptHeader, FileAcceptHeaderStatus, FileHeader, FileStatus, FileTransferRequest, SystemTime,
    UltraFileTransfer, UltraFileTransferVersion,
};
use ironvnc_compression::zlib::{DecompressionConfig, Decompressor};
use ironvnc_core::{cast_length, Decode, Encode, Error, FindLength, TypeTag, VncStr, WriteBuf};
use ironvnc_file_transfer::StorageFactory;
use ironvnc_session::{
    make_action_handler, FileTransferEvent, MessageHandler, Session, SessionAction, SessionCtx, SessionEvent,
    SessionPreset, SessionResult,
};

use crate::{process_file_packet, FileTransfer, TransferStatus, UltraFileTransferCtx};

pub struct UltraPreset;

impl SessionPreset for UltraPreset {
    fn apply(&mut self, session: &mut Session) {
        session.register_message_handler(UltraFileTransferHandler);
        session.register_action_handler(make_action_handler(on_file_download));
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
            UltraFileTransfer::DirectoryContentRequest(_) => {
                warn!("Server sent DirectoryContentRequest that is only expected to be sent by client");
            }
            UltraFileTransfer::DirectoryPacket(packet) => {
                info!(?packet, "Server sent content response");
            }
            UltraFileTransfer::FileTransferRequest(_) => {
                warn!("Server sent FileTransferRequest that is only expected to be sent by client");
            }
            UltraFileTransfer::FileHeader(FileHeader { status, path }) => {
                let path = String::from_utf8_lossy(path.as_bytes()).to_string();
                debug!(?path, ?status, "Server sent file header");

                let (size, timestamp) = match status {
                    FileStatus::Opened { size, timestamp } => (size, timestamp),
                    FileStatus::Failed => {
                        file_transfer_failed(ctx, anyhow!("Server failed to open the `{path}`"), out)?;
                        return Ok(());
                    }
                };

                if let Err(err) = start_file_download(ctx, size, &path, timestamp, out)
                    .inspect(|_| info!(file=?path, "Started the file transfer"))
                {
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
                };
            }
            UltraFileTransfer::Eof => {
                let file_transfer_ctx = ctx
                    .extensions
                    .get_mut::<UltraFileTransferCtx>()
                    .context("FileTransferCtx must be present upon receiving EndOfFile message")?;

                let TransferStatus::DownloadPending(file_transfer) = &mut file_transfer_ctx.status else {
                    return Err(anyhow!("Server sent EOF, but there isn't an ongoing download"));
                };

                if file_transfer.left_bytes != 0 {
                    file_transfer_failed(ctx, anyhow!("Server sent EOF because an error happened"), out)?;
                } else {
                    match file_transfer.finish_file_reception(out) {
                        Ok(()) => file_transfer_finish(ctx)?,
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

                match process_file_packet(file_transfer_ctx, file_packet) {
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
                    file_transfer_failed(ctx, anyhow!("Server requested an abort"), out)?;
                } else {
                    // If server sent Abort without an active transfer, we are dealing with FT protocol version 1
                    // In this case, the value represents file transfer permission:
                    // * u32::MAX - File transfer is not allowed.
                    // * Other - File transfer is available.
                    file_transfer_ctx.version = Some(UltraFileTransferVersion::OLD);

                    file_transfer_ctx.file_transfer_available = if permission == u32::MAX {
                        Some(false)
                    } else {
                        Some(true)
                    };
                }
            }
            UltraFileTransfer::FileTransferOffer(offer) => {
                warn!(
                    ?offer,
                    "Server sent FileTransferOffer that is only expected to be sent by client"
                );
            }
            UltraFileTransfer::FileAcceptHeader(FileAcceptHeader { file_name, status }) => {
                let file_name = String::from_utf8_lossy(file_name.as_bytes());

                if status == FileAcceptHeaderStatus::Failed {
                    file_transfer_failed(ctx, anyhow!("Server couldn't create the file for some reason"), out)?;
                } else {
                    info!(?file_name, "Server created the file");
                }
            }
            UltraFileTransfer::FileChecksums(checksums) => {
                let file_transfer_ctx = ctx
                    .extensions
                    .get_mut::<UltraFileTransferCtx>()
                    .context("FileTransferCtx must be present upon receiving FileChecksums message")?;

                debug!("Server sent file checksums");
                if let TransferStatus::UploadPending(file_transfer) = &mut file_transfer_ctx.status {
                    file_transfer.checksums = Some(checksums.0.to_vec());
                } else {
                    warn!("Server sent file checksums, but there isn't an ongoing upload");
                }
            }
            UltraFileTransfer::SessionStart => {
                warn!("Server sent SessionStart message which is only expected to be sent by the client side");
            }
            UltraFileTransfer::SessionEnd => {
                warn!("Server sent SessionEnd message which is only expected to be sent by the client side");
            }
        }

        Ok(())
    }
}

fn start_file_download(
    ctx: &mut SessionCtx,
    size: u64,
    filepath: &str,
    timestamp: Option<SystemTime>,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present upon file transfer start")?;

    let filename = filepath
        .rsplit('\\')
        .next()
        .ok_or_else(|| anyhow!("{filepath} is not a valid path"))?;

    let size = cast_length!(size, "start file transfer", "size")?;

    let file_transfer = FileTransfer::start_download(
        file_transfer_ctx.storage_factory.as_ref(),
        size,
        filename,
        timestamp,
        out,
    )?;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            filename: filename.to_string(),
            size,
        }));

    // We're not supposed to send FramebufferUpdateRequest's while there's an active file transfer.
    // Disable the requests explicitly.
    ctx.continuous_updates = true;

    file_transfer_ctx.status = TransferStatus::DownloadPending(file_transfer);

    Ok(())
}

fn file_transfer_finish(ctx: &mut SessionCtx) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present upon receiving UltraFileTransfer message")?;
    file_transfer_ctx.status = TransferStatus::SessionOpen;

    // Since the file transfer is finished, enable FramebufferUpdateRequest's.
    ctx.continuous_updates = false;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished {}));

    Ok(())
}

fn file_transfer_failed(ctx: &mut SessionCtx, error: anyhow::Error, out: &mut WriteBuf) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<UltraFileTransferCtx>()
        .context("FileTransferCtx must be present upon receiving UltraFileTransfer message")?;

    UltraFileTransfer::Abort(Abort {
        permission: 0,
        version: UltraFileTransferVersion::V3,
    })
    .encode_buf(out)?;

    file_transfer_ctx.status = TransferStatus::SessionOpen;

    // Since the file transfer is finished, enable FramebufferUpdateRequest's.
    ctx.continuous_updates = false;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed {
            error,
        }));

    Ok(())
}

#[derive(Debug, Clone)]
pub struct FileDownloadAction {
    pub path: String,
    pub compression: bool,
    pub storage_factory: Box<dyn StorageFactory>,
}

impl SessionAction for FileDownloadAction {}

pub fn on_file_download(
    FileDownloadAction {
        path,
        compression,
        storage_factory,
    }: FileDownloadAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    UltraFileTransfer::SessionStart.encode_buf(out)?; // TODO: SessionStart and SessionEnd should be actions.

    UltraFileTransfer::FileTransferRequest(FileTransferRequest {
        compression,
        path: VncStr::from_slice(path.as_bytes()),
    })
    .encode_buf(out)?;

    ctx.extensions.insert(UltraFileTransferCtx {
        status: TransferStatus::SessionIdle,
        storage_factory,
        file_transfer_available: None,
        directory_contents_reception: false,
        version: None,
        zlib_decompressor: Decompressor::new(DecompressionConfig::default().with_header()),
        buffer: WriteBuf::new(),
    });

    Ok(())
}
