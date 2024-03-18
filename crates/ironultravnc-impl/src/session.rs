use anyhow::{anyhow, Context};
use flate2::Decompress as ZlibDecompressor;
use ironultravnc_pdu::file_transfer::{FilePacket, FileStatus, UltraFileTransfer, UltraFileTransferVersion};
use ironvnc_core::{cast_length, Decode, Error, ErrorContext, FindLength, TypeTag, WriteBuf};
use ironvnc_session::{MessageHandler, Session, SessionCtx, SessionPreset, SessionResult};

use crate::{FileTransfer, FileTransferCtx, StorageFactory, TransferStatus};

pub struct UltraPreset {
    storage_factory: Option<StorageFactory>,
}

impl UltraPreset {
    pub fn new(storage_factory: StorageFactory) -> Self {
        Self {
            storage_factory: Some(storage_factory),
        }
    }
}

impl SessionPreset for UltraPreset {
    fn apply(&mut self, session: &mut Session) {
        let storage_factory = self
            .storage_factory
            .take()
            .expect("SessionPreset::apply is expected to be called only once");

        session.ctx.extensions.insert(FileTransferCtx {
            status: TransferStatus::SessionIdle,
            storage_factory,
            file_transfer_available: None,
            directory_contents_reception: false,
            version: None,
            zlib_decompressor: ZlibDecompressor::new(true),
        });

        session.register_message_handler(UltraFileTransferHandler);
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

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], _: &mut WriteBuf) -> SessionResult<()> {
        let message = UltraFileTransfer::decode(frame)?;

        let file_transfer_ctx = ctx
            .extensions
            .get_mut::<FileTransferCtx>()
            .expect("FileTransferCtx must be present upon receiving UltraFileTransfer message");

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
            UltraFileTransfer::FileHeader(file_header) => {
                let filename = String::from_utf8_lossy(file_header.name.as_bytes());

                if file_header.status == FileStatus::Failed {
                    error!(?filename, "Server failed to open the file");
                    return Ok(());
                }

                let storage = file_transfer_ctx.storage_factory.open_storage(filename.as_ref())?;
                debug!(?filename, "Server opened the file");

                file_transfer_ctx.status =
                    TransferStatus::DownloadPending(FileTransfer::new(filename.to_string(), storage));
            }
            UltraFileTransfer::FilePacket(file_packet) => {
                let TransferStatus::DownloadPending(file_transfer) = &mut file_transfer_ctx.status else {
                    return Err(anyhow!("Server sent FilePacket, but there isn't an ongoing download"));
                };

                trace!(%file_packet, "Server sent a file chunk");

                match file_packet {
                    FilePacket::Plain(data) => {
                        file_transfer
                            .storage
                            .write_chunk(data.as_bytes())
                            .context("FileStorage::write_chunk")?;
                    }
                    FilePacket::Compressed(compressed) => {
                        let decompressed_data =
                            decompress_data(&mut file_transfer_ctx.zlib_decompressor, compressed.as_bytes())
                                .context("Zlib decompress file chunk")?;
                        file_transfer_ctx.zlib_decompressor.reset(true);

                        file_transfer
                            .storage
                            .write_chunk(&decompressed_data)
                            .context("FileStorage::write_chunk with decompressed data")?;
                    }
                    FilePacket::Delta(length) => {
                        let length = cast_length!(length, "FilePacket", "delta length")?;
                        file_transfer.storage.seek(length).context("FileStorage::seek")?;
                    }
                }
            }
            UltraFileTransfer::Abort { permission, .. } => {
                if file_transfer_ctx.status.is_running() {
                    debug!("Received file transfer abort...Closing session");
                    file_transfer_ctx.status = TransferStatus::SessionClosed;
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
            UltraFileTransfer::FileChecksums(checksums) => {
                debug!("Server sent file checksums");
                if let TransferStatus::UploadPending(file_transfer) = &mut file_transfer_ctx.status {
                    file_transfer.checksums = Some(checksums.0.to_vec());
                } else {
                    warn!("Server sent file checksums, but there isn't an ongoing upload");
                }
            }
            UltraFileTransfer::SessionStart => {
                file_transfer_ctx.status = TransferStatus::SessionOpen;
                debug!("Opened a file transfer session");
            }
            UltraFileTransfer::SessionEnd => {
                warn!("Server sent SessionClosed message which is only expected to be sent by the client side");
            }
        }

        Ok(())
    }
}

pub fn decompress_data(decompressor: &mut ZlibDecompressor, mut raw_data: &[u8]) -> SessionResult<Vec<u8>> {
    use flate2::{FlushDecompress, Status};

    let mut decompressed_data = Vec::new();
    let mut buf = [0; 1024];

    loop {
        let read_before: usize = cast_length!(decompressor.total_in(), "Zlib decompressor", "read bytes")?;
        let written_before: usize = cast_length!(decompressor.total_out(), "Zlib decompressor", "written bytes")?;

        let status = decompressor
            .decompress(raw_data, &mut buf, FlushDecompress::Finish)
            .map_err(|err| Error::Other {
                context: ErrorContext::new("Zlib decompression failed").with_reason(err.to_string()),
            })?;

        let read_after: usize = cast_length!(decompressor.total_in(), "Zlib decompressor", "read bytes")?;
        let written_after: usize = cast_length!(decompressor.total_out(), "Zlib decompressor", "written bytes")?;

        let read_len = read_after - read_before;
        let written_len = written_after - written_before;

        decompressed_data.extend_from_slice(&buf[0..written_len]);
        raw_data = &raw_data[read_len..];

        match status {
            Status::BufError => {
                if written_len == 0 && read_len == 0 {
                    break;
                }
                if written_len == 0 {
                    return Err(anyhow!("decompression error: invalid input data"));
                }
            }
            Status::StreamEnd => break,
            Status::Ok => {}
        }
    }

    Ok(decompressed_data)
}
