use anyhow::{Context as _, bail};
use irontightvnc_pdu::{FileData, FileDownloadCancel, FileDownloadData, FileUploadData, FileUploadFailed, ModTime};
use ironvnc_core::{Encode as _, StaticName, VncSlice, VncStr, WriteBuf, cast_int};
use ironvnc_file_transfer::{FileSystemProvider, FileTimes, FileTransferStorage, OffsetDateTime, WinPathBuf};
use ironvnc_session::SessionResult;

const FILE_CHUNK_SIZE: usize = 8192;

pub struct TightFileTransferCtx {
    pub current_dir: WinPathBuf,
    pub requested_dir: Option<WinPathBuf>,
    pub status: FileTransferStatus,
    pub fs_provider: Box<dyn FileSystemProvider>,
}

impl TightFileTransferCtx {
    pub fn is_active_file_transfer(&self) -> bool {
        !matches!(self.status, FileTransferStatus::Idle)
    }

    pub fn file_transfer_cancel(&mut self, reason: &str, out: &mut WriteBuf) -> SessionResult<()> {
        match &self.status {
            FileTransferStatus::DownloadPending { .. } | FileTransferStatus::ActiveDownload(_) => {
                self.remove_downloaded_file()?;

                FileDownloadCancel {
                    reason: VncStr::from(reason),
                }
                .encode_buf(out)?;
            }
            FileTransferStatus::ActiveUpload(_) => {
                FileUploadFailed {
                    reason: VncStr::from(reason),
                }
                .encode_buf(out)?;
            }
            FileTransferStatus::Idle => {
                bail!("file transfer cancel function was called, but there isn't active file transfer")
            }
        }

        self.status = FileTransferStatus::Idle;

        Ok(())
    }

    pub fn remove_downloaded_file(&mut self) -> SessionResult<()> {
        match &mut self.status {
            FileTransferStatus::ActiveDownload(FileDownloadCtx { storage, .. }) => {
                self.fs_provider.remove_storage(storage)
            }
            _ => Ok(()),
        }
    }

    pub fn storage(&self) -> Option<&FileTransferStorage> {
        match &self.status {
            FileTransferStatus::ActiveDownload(file_download_ctx) => Some(&file_download_ctx.storage),
            FileTransferStatus::ActiveUpload(file_upload_ctx) => Some(&file_upload_ctx.storage),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub enum FileTransferStatus {
    #[default]
    Idle,
    ActiveDownload(FileDownloadCtx),
    ActiveUpload(FileUploadCtx),
    DownloadPending {
        path: String,
        size: u64,
    },
}

#[derive(Debug)]
pub struct FileDownloadCtx {
    remaining_bytes: usize,
    storage: FileTransferStorage,
}

impl FileDownloadCtx {
    pub fn new(file_name: &str, size: usize, fs_provider: Box<dyn FileSystemProvider>) -> SessionResult<Self> {
        let storage = fs_provider.create_storage(file_name)?;

        Ok(FileDownloadCtx {
            remaining_bytes: cast_int!(size, "file size")?,
            storage,
        })
    }

    pub fn handle_file_data(&mut self, file_download_data: FileDownloadData<'_>) -> SessionResult<usize> {
        let written = match file_download_data.file_data() {
            FileData::FileContent(content) => {
                self.storage.write_all(content)?;
                content.len()
            }
            FileData::ModTime(mod_time) => {
                if self.remaining_bytes != 0 {
                    bail!("server sent ModTime message, but there must be more file content");
                }

                let date_time = OffsetDateTime::from_unix_timestamp(cast_int!(mod_time.0, "mod time")?)?;
                self.storage
                    .set_times(FileTimes::new().set_modified(date_time).set_accessed(date_time))?;

                0
            }
        };

        // TightVNC Server sends incorrect file size for files larger than `u32::MAX`.
        // Therefore, we use `saturating_sub` to prevent overflow when subtracting.
        self.remaining_bytes = self.remaining_bytes.saturating_sub(written);

        Ok(written)
    }
}

impl StaticName for FileDownloadCtx {
    const NAME: &'static str = "FileDownloadCtx";
}

#[derive(Debug)]
pub struct FileUploadCtx {
    file_name: String,
    remaining_bytes: usize,
    mod_time: u32,
    read_buffer: Vec<u8>,
    storage: FileTransferStorage,
}

impl FileUploadCtx {
    pub fn new(fs_provider: Box<dyn FileSystemProvider>, path: &str) -> SessionResult<Self> {
        let storage = if fs_provider.is_directory(path) {
            bail!("directory uploading is not supported");
        } else {
            fs_provider
                .open_storage(path)
                .with_context(|| format!("failed to open {path}"))?
        };

        let file_name = fs_provider
            .file_name(path)
            .with_context(|| format!("failed to get file name from {path}"))?;

        Ok(FileUploadCtx {
            file_name: file_name.to_owned(),
            remaining_bytes: storage.size()?,
            mod_time: cast_int!(storage.modified()?.unix_timestamp(), "mod time")?,
            read_buffer: vec![0; FILE_CHUNK_SIZE],
            storage,
        })
    }

    pub fn send_next_file_chunk(&mut self, out: &mut WriteBuf) -> SessionResult<usize> {
        let size = usize::min(self.remaining_bytes, FILE_CHUNK_SIZE);

        let file_data = if size > 0 {
            let chunk = &mut self.read_buffer[..size];
            self.storage.read_exact(chunk)?;

            #[expect(
                clippy::arithmetic_side_effects,
                reason = "`self.remaining_bytes` >= `size`, so it can't underflow"
            )]
            {
                self.remaining_bytes -= size;
            }

            FileData::FileContent(VncSlice::from_slice(chunk))
        } else {
            FileData::ModTime(ModTime(self.mod_time))
        };

        FileUploadData::new(0, file_data)?.encode_buf(out)?;

        Ok(size)
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn size(&self) -> usize {
        self.remaining_bytes
    }
}

impl StaticName for FileUploadCtx {
    const NAME: &'static str = "FileUploadCtx";
}
