use anyhow::{anyhow, Context};
use ironultravnc_pdu::file_transfer::{
    FileChecksums, FilePacket, SystemTime, UltraFileTransfer, UltraFileTransferVersion,
};
use ironvnc_compression::zlib::Decompressor;
use ironvnc_core::{cast_int, cast_length, Encode, WriteBuf};
use ironvnc_file_transfer::{Date, FileTimes, FileTransferStorage, Month, OffsetDateTime, StorageFactory, Time};
use ironvnc_session::SessionResult;
use simd_adler32::adler32;

pub const ULTRA_PARTIAL_FILE_PREFIX: &str = "UVNCPFT-";

const ULTRA_FT_BLOCK_SIZE: usize = 8192;

/// Stores file transfer-related information.
pub struct UltraFileTransferCtx {
    pub status: TransferStatus,
    pub storage_factory: Box<dyn StorageFactory>,
    pub file_transfer_available: Option<bool>,
    pub directory_contents_reception: bool,
    pub version: Option<UltraFileTransferVersion>,
    pub zlib_decompressor: Decompressor,
    pub buffer: WriteBuf,
}

/// Represents file transfer status.
#[derive(Default, Debug)]
pub enum TransferStatus {
    #[default]
    SessionIdle,
    SessionClosed,
    SessionOpen,
    DownloadPending(FileTransfer),
    UploadPending(FileTransfer),
}

impl TransferStatus {
    pub fn is_running(&self) -> bool {
        matches!(
            self,
            TransferStatus::DownloadPending(_) | TransferStatus::UploadPending(_)
        )
    }
}

/// Represents an ongoing file transfer of a *single* file.
///
/// `checksums` are present only when uploading a file and that file was already partially uploaded to the server.
#[derive(Debug)]
pub struct FileTransfer {
    pub checksums: Option<Vec<u32>>,
    pub file_name: String,
    pub storage: FileTransferStorage,
    pub left_bytes: usize,
    pub timestamp: Option<SystemTime>,
}

impl FileTransfer {
    pub fn start_download(
        storage_factory: &dyn StorageFactory,
        size: usize,
        file_name: &str,
        timestamp: Option<SystemTime>,
        out: &mut WriteBuf,
    ) -> SessionResult<Self> {
        let file_name = ULTRA_PARTIAL_FILE_PREFIX.to_string() + file_name;
        let mut storage = storage_factory.open_storage(file_name.as_ref())?;
        debug!(?file_name, "Opened a temporary local file");

        // Detect if we need to do a delta file transfer.
        let filesize = storage.size().context("failed to get file size")?;
        if filesize > 0 {
            let checksums = compute_storage_checksums(&mut storage, filesize).context("checksums compute")?;
            UltraFileTransfer::FileChecksums(FileChecksums(checksums.into())).encode_buf(out)?;
            debug!("Requested a delta file transfer");
        }

        let filesize: u64 = cast_int!(size, "start file download", "filesize")?;
        let size_low = (filesize & u64::from(u32::MAX)) as u32;

        out.write_slice(UltraFileTransfer::accept_remote_file(size_low).as_slice());

        Ok(FileTransfer {
            checksums: None,
            file_name,
            left_bytes: size,
            timestamp,
            storage,
        })
    }

    pub fn finish_file_reception(&mut self, out: &mut WriteBuf) -> SessionResult<()> {
        // Ultra adds a special suffix to unfinished files (directories aren't renamed).
        // We need to rename the file after the download completes.
        if let Some(filename) = self.file_name.strip_prefix(ULTRA_PARTIAL_FILE_PREFIX) {
            self.storage.rename_file(filename).context("Storage::rename_file")?;

            debug!("Renamed temporary file `{}` -> `{}`", self.file_name, filename);
        }

        if let Some(timestamp) = self.timestamp {
            let date = Date::from_calendar_date(
                i32::from(timestamp.year),
                Month::try_from(timestamp.month)?,
                timestamp.day,
            )
            .context("Date::from_calendar_date")?;

            let time = Time::from_hms(timestamp.hour, timestamp.minute, 0).context("Time::from_hms")?;

            let date_time = OffsetDateTime::new_utc(date, time);
            self.storage
                .set_times(FileTimes::new().set_accessed(date_time).set_modified(date_time))?;
        }

        UltraFileTransfer::SessionEnd.encode_buf(out)?;

        Ok(())
    }

    pub fn write_data(&mut self, data: &[u8]) -> SessionResult<()> {
        self.storage.write_all(data)?;
        self.left_bytes -= data.len();

        Ok(())
    }

    pub fn skip_bytes(&mut self, length: usize) -> SessionResult<()> {
        self.storage.seek(length)?;
        self.left_bytes -= length;

        Ok(())
    }
}

pub fn process_file_packet(
    file_transfer_ctx: &mut UltraFileTransferCtx,
    file_packet: FilePacket,
) -> SessionResult<usize> {
    let TransferStatus::DownloadPending(file_transfer) = &mut file_transfer_ctx.status else {
        return Err(anyhow!("Server sent FilePacket, but there isn't an ongoing download"));
    };

    let read = match file_packet {
        FilePacket::Plain(data) => {
            file_transfer.write_data(data.as_bytes())?;
            data.len()
        }
        FilePacket::Compressed(compressed) => {
            file_transfer_ctx.buffer.clear();

            file_transfer_ctx
                .zlib_decompressor
                .decompress(compressed.as_bytes(), &mut file_transfer_ctx.buffer)
                .context("Zlib decompress file chunk")?;

            file_transfer_ctx.zlib_decompressor.reset(true);

            file_transfer.write_data(file_transfer_ctx.buffer.filled())?;
            file_transfer_ctx.buffer.filled().len()
        }
        FilePacket::Delta(length) => {
            let length = cast_length!(length, "FilePacket", "delta length")?;
            file_transfer.skip_bytes(length)?;
            length
        }
    };

    Ok(read)
}

fn compute_storage_checksums(storage: &mut FileTransferStorage, mut filesize: usize) -> SessionResult<Vec<u32>> {
    let mut checksums = Vec::with_capacity(filesize / ULTRA_FT_BLOCK_SIZE);
    let mut buffer = vec![0; ULTRA_FT_BLOCK_SIZE];

    while filesize > 0 {
        let available = usize::min(filesize, ULTRA_FT_BLOCK_SIZE);
        storage.read_exact(&mut buffer[0..available]).expect("file read");

        let hash = adler32(&&buffer[..available]);
        checksums.push(hash);

        filesize -= available;
    }

    Ok(checksums)
}
