use anyhow::bail;
use irontightvnc_pdu::{FileData, FileDownloadCancel, FileDownloadData};
use ironvnc_core::{Encode, StaticName, VncStr, WriteBuf, cast_int};
use ironvnc_file_transfer::{FileSystemProvider, FileTimes, FileTransferStorage, OffsetDateTime};
use ironvnc_session::SessionResult;

pub struct TightFileTransferCtx {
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
                FileDownloadCancel {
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

    pub fn storage(&self) -> Option<&FileTransferStorage> {
        match &self.status {
            FileTransferStatus::ActiveDownload(file_download_ctx) => Some(&file_download_ctx.storage),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub enum FileTransferStatus {
    #[default]
    Idle,
    ActiveDownload(FileDownloadCtx),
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

    pub fn handle_file_data(&mut self, file_download_data: FileDownloadData) -> SessionResult<usize> {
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

        self.remaining_bytes -= written;

        Ok(written)
    }
}

impl StaticName for FileDownloadCtx {
    const NAME: &'static str = "FileDownloadCtx";
}
