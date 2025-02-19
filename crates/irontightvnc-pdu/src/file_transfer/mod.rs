pub use file_download_request::{FileDownloadRequest, OwnedFileDownloadRequest};
pub use file_list_request::{FileListRequest, OwnedFileListRequest};
use ironvnc_core::Hint;

mod file_download_request;
mod file_list_request;

#[derive(Debug)]
pub enum TightFileTransferHint {
    FileListRequest,
    FileDownloadRequest,
}

impl Hint for TightFileTransferHint {
    fn as_str(&self) -> &'static str {
        match self {
            TightFileTransferHint::FileListRequest => "FileListRequest",
            TightFileTransferHint::FileDownloadRequest => "FileDownloadRequest",
        }
    }
}
