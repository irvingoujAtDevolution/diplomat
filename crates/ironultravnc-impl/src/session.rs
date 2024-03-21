use anyhow::{anyhow, Context};
use ironultravnc_pdu::file_transfer::{
    Abort, FileAcceptHeader, FileAcceptHeaderStatus, FilePacket, FileStatus, UltraFileTransfer,
    UltraFileTransferVersion,
};
use ironvnc_compression::zlib::{DecompressionConfig, Decompressor};
use ironvnc_core::{cast_int, cast_length, Decode, Error, FindLength, TypeTag, WriteBuf};
use ironvnc_file_transfer::{Date, FileTimes, Month, OffsetDateTime, Time};
use ironvnc_session::{MessageHandler, Session, SessionCtx, SessionPreset, SessionResult};

use crate::{FileTransfer, FileTransferCtx, StorageFactory, TransferStatus};

const ULTRA_PARTIAL_FILE_SUFFIX: &str = "UVNCPFT-\0";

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
            zlib_decompressor: Decompressor::new(DecompressionConfig::default().with_header()),
            buffer: WriteBuf::new(),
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

                let (size, timestamp) = match file_header.status {
                    FileStatus::Opened { size, timestamp } => {
                        (cast_length!(size, "FileHeader", "file size")?, timestamp)
                    }
                    FileStatus::Failed => {
                        error!(?filename, "Server failed to open the file");
                        return Ok(());
                    }
                };

                let storage = file_transfer_ctx.storage_factory.open_storage(filename.as_ref())?;
                debug!(?filename, "Server opened the file");

                file_transfer_ctx.status =
                    TransferStatus::DownloadPending(FileTransfer::new(filename.to_string(), size, timestamp, storage));
            }
            UltraFileTransfer::Eof => {
                let TransferStatus::DownloadPending(file_transfer) = &mut file_transfer_ctx.status else {
                    return Err(anyhow!("Server sent EOF, but there isn't an ongoing download"));
                };

                if file_transfer.left_bytes != 0 {
                    error!("Server sent EOF because an error happened");
                    file_transfer_ctx.status = TransferStatus::SessionClosed;
                } else {
                    info!("File transfer finished. Server sent an EOF");

                    if let Some(timestamp) = file_transfer.timestamp {
                        let month: u8 = cast_int!(timestamp.month, "EndOfFile", "month")?;
                        let day: u8 = cast_int!(timestamp.day, "EndOfFile", "day")?;

                        let date = Date::from_calendar_date(i32::from(timestamp.year), Month::try_from(month)?, day)
                            .context("Date::from_calendar_date")?;

                        let hour: u8 = cast_int!(timestamp.hour, "EndOfFile", "hour")?;
                        let minute: u8 = cast_int!(timestamp.minute, "EndOfFile", "minute")?;
                        let second: u8 = cast_int!(timestamp.second, "EndOfFile", "second")?;

                        let time = Time::from_hms(hour, minute, second).context("Time::from_hms")?;

                        let date_time = OffsetDateTime::new_utc(date, time);

                        file_transfer
                            .storage
                            .set_times(FileTimes::new().set_accessed(date_time).set_modified(date_time))?;
                    }

                    // Ultra adds a special suffix to unfinished files (directories aren't renamed).
                    // We need to rename the file after the download completes.
                    if let Some(filename) = file_transfer.file_name.strip_suffix(ULTRA_PARTIAL_FILE_SUFFIX) {
                        file_transfer
                            .storage
                            .rename_file(filename)
                            .context("Storage::rename_file")?;
                    }

                    file_transfer_ctx.status = TransferStatus::SessionClosed;
                }
            }
            UltraFileTransfer::FilePacket(file_packet) => {
                let TransferStatus::DownloadPending(file_transfer) = &mut file_transfer_ctx.status else {
                    return Err(anyhow!("Server sent FilePacket, but there isn't an ongoing download"));
                };

                trace!(%file_packet, "Server sent a file chunk");

                let read = match file_packet {
                    FilePacket::Plain(data) => {
                        file_transfer
                            .storage
                            .write_chunk(data.as_bytes())
                            .context("FileStorage::write_chunk")?;

                        data.len()
                    }
                    FilePacket::Compressed(compressed) => {
                        file_transfer_ctx.buffer.clear();

                        file_transfer_ctx
                            .zlib_decompressor
                            .decompress(compressed.as_bytes(), &mut file_transfer_ctx.buffer)
                            .context("Zlib decompress file chunk")?;

                        file_transfer_ctx.zlib_decompressor.reset(true);

                        file_transfer
                            .storage
                            .write_chunk(file_transfer_ctx.buffer.filled())
                            .context("FileStorage::write_chunk with decompressed data")?;

                        file_transfer_ctx.buffer.filled().len()
                    }
                    FilePacket::Delta(length) => {
                        let length = cast_length!(length, "FilePacket", "delta length")?;
                        file_transfer.storage.seek(length).context("FileStorage::seek")?;

                        length
                    }
                };

                file_transfer.left_bytes -= read;
            }
            UltraFileTransfer::Abort(Abort { permission, .. }) => {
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
            UltraFileTransfer::FileTransferOffer(offer) => {
                warn!(
                    ?offer,
                    "Server sent FileTransferOffer that is only expected to be sent by client"
                );
            }
            UltraFileTransfer::FileAcceptHeader(FileAcceptHeader { file_name, status }) => {
                let file_name = String::from_utf8_lossy(file_name.as_bytes());

                if status == FileAcceptHeaderStatus::Failed {
                    error!(?file_name, "Server couldn't create the file for some reason");
                } else {
                    info!(?file_name, "Server created the file");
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
