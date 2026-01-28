use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::{IntoIter, Vec};
use alloc::{format, vec};

use anyhow::{Context as _, anyhow};
use ironultravnc_pdu::file_transfer::{
    Abort, FileChecksums, FileHeader, FilePacket, FileStatus, SystemTime, UltraFileTransfer,
    UltraFileTransferHeaderResponse, UltraFileTransferVersion,
};
use ironvnc_compression::zlib::{CompressionConfig, Compressor, DecompressionConfig, Decompressor};
use ironvnc_core::{Encode as _, StaticName, VncSlice, VncStr, WriteBuf, cast_int, cast_length};
use ironvnc_file_transfer::{
    Date, FileSystemProvider, FileTimes, FileTransferStorage, Month, OffsetDateTime, Time, ZipArchiver,
};
use ironvnc_session::SessionResult;
use simd_adler32::adler32;
use tracing::{debug, warn};

const ULTRA_PARTIAL_FILE_PREFIX: &str = "UVNCPFT-";
const ULTRA_ZIPPED_DIRECTORY_PREFIX: &str = "!UVNCDIR-";
const ZIP_EXTENSION: &str = ".zip";

pub const ULTRA_FT_BLOCK_SIZE: usize = 8192;

/// Stores file transfer-related information.
pub struct UltraFileTransferCtx {
    pub status: TransferStatus,
    pub fs_provider: Box<dyn FileSystemProvider>,
    pub zip_archiver: Box<dyn ZipArchiver>,
    pub file_transfer_available: Option<bool>,
    pub server_version: Option<UltraFileTransferVersion>,
}

impl UltraFileTransferCtx {
    pub fn is_session_open(&self) -> bool {
        !matches!(self.status, TransferStatus::SessionIdle)
    }

    pub fn is_session_running(&self) -> bool {
        matches!(
            self.status,
            TransferStatus::DownloadPending(_) | TransferStatus::UploadPending(_)
        )
    }

    pub fn session_open(&mut self, out: &mut WriteBuf) -> SessionResult<()> {
        UltraFileTransfer::SessionStart.encode_buf(out)?;
        self.status = TransferStatus::SessionOpen;

        Ok(())
    }

    pub fn session_end(&mut self, out: &mut WriteBuf) -> SessionResult<()> {
        UltraFileTransfer::SessionEnd.encode_buf(out)?;
        self.status = TransferStatus::SessionClosed;

        Ok(())
    }

    pub fn file_transfer_finish(&mut self) {
        debug_assert!(matches!(
            self.status,
            TransferStatus::UploadPending(_) | TransferStatus::DownloadPending(_)
        ));

        self.status = TransferStatus::SessionOpen;
    }

    pub fn session_abort(&mut self, out: &mut WriteBuf) -> SessionResult<()> {
        UltraFileTransfer::Abort(Abort {
            permission: 0,
            version: UltraFileTransferVersion::V3,
        })
        .encode_buf(out)?;

        self.status = TransferStatus::SessionOpen;

        Ok(())
    }

    pub fn storage(&self) -> Option<&FileTransferStorage> {
        match &self.status {
            TransferStatus::UploadPending(upload) => Some(&upload.storage),
            TransferStatus::DownloadPending(download) => Some(&download.storage),
            _ => None,
        }
    }
}

/// Represents file transfer status.
#[derive(Default)]
pub enum TransferStatus {
    #[default]
    SessionIdle,
    SessionClosed,
    SessionOpen,
    DownloadPending(FtDownloadContext),
    UploadPending(FtUploadContext),
}

impl TransferStatus {
    pub fn is_running(&self) -> bool {
        matches!(
            self,
            TransferStatus::DownloadPending(_) | TransferStatus::UploadPending(_)
        )
    }
}

/// Represents an ongoing file download of a *single* file.
pub struct FtDownloadContext {
    file_name: String,
    storage: FileTransferStorage,
    remaining_bytes: usize,
    timestamp: Option<SystemTime>,
    zlib_decompressor: Decompressor,
    zlib_buffer: WriteBuf,
    fs_provider: Box<dyn FileSystemProvider>,
    zip_archiver: Box<dyn ZipArchiver>,
}

impl FtDownloadContext {
    pub fn start(
        fs_provider: Box<dyn FileSystemProvider>,
        zip_archiver: Box<dyn ZipArchiver>,
        size: usize,
        file_name: &str,
        timestamp: Option<SystemTime>,
        out: &mut WriteBuf,
    ) -> SessionResult<Self> {
        let file_name = if !file_name.starts_with(ULTRA_ZIPPED_DIRECTORY_PREFIX) {
            format!("{ULTRA_PARTIAL_FILE_PREFIX}{file_name}")
        } else {
            file_name.to_owned()
        };

        let mut storage = fs_provider.create_storage(file_name.as_ref())?;
        debug!(?file_name, "Opened a temporary local file");

        // Detect if we need to do a delta file transfer.
        let filesize = storage.size().context("failed to get file size")?;
        if filesize > 0 {
            let checksums = compute_storage_checksums(&mut storage, filesize).context("checksums compute")?;
            UltraFileTransfer::FileChecksums(FileChecksums(checksums.into())).encode_buf(out)?;
            debug!("Requested a delta file transfer");

            storage
                .rewind()
                .context("failed to rewind storage after computing checksums")?;
        }

        let filesize: u64 = cast_int!(size, "filesize")?;
        #[expect(clippy::as_conversions, reason = "truncating on purpose")]
        let size_low = (filesize & u64::from(u32::MAX)) as u32;
        UltraFileTransferHeaderResponse::accept(size_low)?.encode_buf(out)?;

        Ok(FtDownloadContext {
            file_name,
            remaining_bytes: size,
            timestamp,
            storage,
            zlib_decompressor: Decompressor::new(DecompressionConfig::default().with_header()),
            zlib_buffer: WriteBuf::new(),
            fs_provider,
            zip_archiver,
        })
    }

    pub fn is_finished(&self) -> bool {
        self.remaining_bytes == 0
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

        if let Some(file_name) = self.file_name.clone().strip_prefix(ULTRA_ZIPPED_DIRECTORY_PREFIX) {
            self.finish_folder_reception(file_name)?;
        }

        UltraFileTransfer::SessionEnd.encode_buf(out)?; // FIXME: We shouldn't end the session here

        Ok(())
    }

    fn finish_folder_reception(&mut self, file_name: &str) -> SessionResult<()> {
        self.storage
            .rename_file(file_name)
            .with_context(|| format!("failed to rename a file into {file_name}"))?;

        let folder_name = file_name.strip_suffix(ZIP_EXTENSION).unwrap_or(file_name);
        debug!("Unzipping {} to {}", self.file_name, folder_name);

        let mut data = WriteBuf::new();
        self.storage.rewind()?;
        self.storage.read_to_end(&mut data)?;

        let parent = self.storage.parent()?;

        let path = self.fs_provider.join(&parent, folder_name)?;

        let container = self
            .fs_provider
            .create_directory(&path)
            .with_context(|| format!("failed to create folder {path}"))?;

        self.zip_archiver
            .unzip_directory(data.filled(), container)
            .with_context(|| format!("failed to unzip {}", self.file_name))?;

        self.fs_provider
            .remove_storage(&mut self.storage)
            .with_context(|| format!("failed to remove {} archive", self.file_name))?;

        Ok(())
    }

    pub fn write_file_chunk(&mut self, file_packet: FilePacket<'_>) -> SessionResult<usize> {
        let read = match file_packet {
            FilePacket::Plain(data) => {
                self.storage.write_all(data.as_bytes())?;
                data.len()
            }
            FilePacket::Compressed(compressed) => {
                self.zlib_buffer.clear();

                self.zlib_decompressor
                    .decompress(compressed.as_bytes(), &mut self.zlib_buffer)
                    .context("Zlib decompress file chunk")?;

                self.zlib_decompressor.reset(true);

                self.storage.write_all(self.zlib_buffer.filled())?;
                self.zlib_buffer.filled_len()
            }
            FilePacket::Delta(length) => {
                let length = cast_length!(length, "delta length")?;
                self.storage.advance(length)?;
                length
            }
        };

        self.remaining_bytes = self
            .remaining_bytes
            .checked_sub(read)
            .ok_or_else(|| anyhow!("received more file data than expected"))?;

        Ok(read)
    }
}

impl StaticName for FtDownloadContext {
    const NAME: &'static str = "FtDownloadContext";
}

/// Represents an ongoing file upload of a *single* file.
pub struct FtUploadContext {
    checksums: Option<IntoIter<u32>>,
    file_name: String,
    storage: FileTransferStorage,
    remaining_bytes: usize,
    read_buffer: Vec<u8>,
    compression: bool,
    zlib_compressor: Compressor,
    zlib_buffer: WriteBuf,
    fs_api_provider: Box<dyn FileSystemProvider>,
}

impl FtUploadContext {
    pub fn start(
        fs_provider: &dyn FileSystemProvider,
        mut zip_archiver: Box<dyn ZipArchiver>,
        path: &str,
        dst_path: &str,
        compression: bool,
        out: &mut WriteBuf,
    ) -> SessionResult<Self> {
        let mut file_name = fs_provider
            .file_name(path)
            .with_context(|| format!("failed to get the file name from `{path}`"))?
            .to_owned();

        let storage = if fs_provider.is_directory(path) {
            file_name = format!("{ULTRA_ZIPPED_DIRECTORY_PREFIX}{file_name}{ZIP_EXTENSION}");

            zip_archiver
                .zip_directory(fs_provider.open_directory(path)?, &file_name)
                .with_context(|| format!("failed to zip {path} folder"))?
        } else {
            fs_provider
                .open_storage(path)
                .with_context(|| format!("failed to open `{path}`"))?
        };

        let size = storage.size()?;

        #[expect(clippy::missing_panics_doc, reason = "modified time year is positive")]
        let timestamp = storage
            .modified()
            .inspect_err(|err| warn!("failed to get last modified time of `{path}`: {err}"))
            .map(|modified| SystemTime {
                year: u16::try_from(modified.year()).expect("modified time year is positive"),
                month: u8::from(modified.month()),
                day: modified.day(),
                hour: modified.hour(),
                minute: modified.minute(),
            })
            .ok();

        let dst_full_path = format!("{dst_path}{file_name}");
        UltraFileTransfer::FileTransferOffer(FileHeader {
            path: VncStr::from_slice(dst_full_path.as_bytes()),
            status: FileStatus::Opened {
                size: cast_int!(size, "size")?,
                timestamp,
            },
        })
        .encode_buf(out)?;

        Ok(FtUploadContext {
            checksums: None,
            file_name,
            storage,
            remaining_bytes: size,
            read_buffer: vec![0; ULTRA_FT_BLOCK_SIZE],
            compression,
            zlib_compressor: Compressor::new(CompressionConfig::default().with_header()),
            zlib_buffer: WriteBuf::new(),
            fs_api_provider: fs_provider.boxed_clone(),
        })
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn remaining_bytes(&self) -> usize {
        self.remaining_bytes
    }

    pub fn set_checksums(&mut self, checksums: Vec<u32>) {
        self.checksums = Some(checksums.into_iter());
    }

    pub fn is_finished(&self) -> bool {
        self.remaining_bytes == 0
    }

    pub fn read_file_chunk(&mut self) -> SessionResult<FilePacket<'_>> {
        let size = usize::min(self.remaining_bytes, ULTRA_FT_BLOCK_SIZE);

        // Note: we don't need to reallocate `read_buffer` because
        // it's already allocated with the max size (`ULTRA_FT_BLOCK_SIZE`) in `FtUploadContext::start` above.
        let chunk = &mut self.read_buffer[0..size];
        self.storage.read_exact(chunk)?;

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`self.remaining_bytes` >= `size`, so it can't underflow"
        )]
        {
            self.remaining_bytes -= size;
        }

        let delta_packet = if let Some(checksums) = &mut self.checksums {
            let expected = adler32(&&*chunk);
            checksums.next().is_some_and(|checksum| checksum == expected)
        } else {
            false
        };

        let file_packet = if delta_packet {
            FilePacket::Delta(cast_int!(chunk.len(), "delta size")?)
        } else if self.compression {
            self.zlib_buffer.clear();

            self.zlib_compressor
                .compress(chunk, &mut self.zlib_buffer)
                .context("failed to compress a chunk")?;

            self.zlib_compressor.reset();

            // Note: Ultra server is not able to decompress compressed chunks larger than ULTRA_FT_BLOCK_SIZE (8192 bytes).
            // This can happen only if the file is already compressed since we read chunks by ULTRA_FT_BLOCK_SIZE
            // bytes and compression should make it even smaller.
            if self.zlib_buffer.filled_len() > chunk.len() {
                warn!(
                    file = self.file_name,
                    "File is already compressed. Disabling compression"
                );

                self.compression = false;
                FilePacket::Plain(VncSlice::from_slice(chunk))
            } else {
                FilePacket::Compressed(VncSlice::from_slice(self.zlib_buffer.filled()))
            }
        } else {
            FilePacket::Plain(VncSlice::from_slice(chunk))
        };

        Ok(file_packet)
    }

    pub fn finish_file_reception(&mut self) -> SessionResult<()> {
        if self.file_name.contains(ULTRA_ZIPPED_DIRECTORY_PREFIX) {
            self.fs_api_provider
                .remove_storage(&mut self.storage)
                .context("failed to remove a storage")?;
            debug!("Removed temporary file `{}`", self.file_name);
        }

        Ok(())
    }
}

impl StaticName for FtUploadContext {
    const NAME: &'static str = "FtUploadContext";
}

pub fn ultra_file_transfer_chunk_checksum(chunk: &[u8]) -> u32 {
    adler32(&chunk)
}

fn compute_storage_checksums(storage: &mut FileTransferStorage, mut filesize: usize) -> SessionResult<Vec<u32>> {
    let mut checksums = Vec::with_capacity(filesize / ULTRA_FT_BLOCK_SIZE);
    let mut buffer = vec![0; ULTRA_FT_BLOCK_SIZE];

    while filesize > 0 {
        let available = usize::min(filesize, ULTRA_FT_BLOCK_SIZE);
        storage
            .read_exact(&mut buffer[0..available])
            .context("failed to read file to compute checksums")?;

        let hash = ultra_file_transfer_chunk_checksum(&buffer[..available]);
        checksums.push(hash);

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`filesize` >= `available`, so it can't underflow"
        )]
        {
            filesize -= available;
        }
    }

    Ok(checksums)
}
