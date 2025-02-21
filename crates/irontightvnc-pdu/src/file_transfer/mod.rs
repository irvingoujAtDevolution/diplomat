pub use file_download_cancel::{FileDownloadCancel, OwnedFileDownloadCancel};
pub use file_download_request::{FileDownloadRequest, OwnedFileDownloadRequest};
pub use file_list_request::{FileListRequest, OwnedFileListRequest};
pub use file_upload_data::{FileData, FileUploadData, ModTime, OwnedFileUploadData};
pub use file_upload_failed::{FileUploadFailed, OwnedFileUploadFailed};
pub use file_upload_request::{FileUploadRequest, OwnedFileUploadRequest};
use ironvnc_core::Hint;

mod file_download_cancel;
mod file_download_request;
mod file_list_request;
mod file_upload_data;
mod file_upload_failed;
mod file_upload_request;

#[derive(Debug)]
pub enum TightFileTransferHint {
    FileListRequest,
    FileDownloadRequest,
    FileUploadRequest,
    FileUploadData,
    FileDownloadCancel,
    FileUploadFailed,
}

impl Hint for TightFileTransferHint {
    fn as_str(&self) -> &'static str {
        match self {
            TightFileTransferHint::FileListRequest => "FileListRequest",
            TightFileTransferHint::FileDownloadRequest => "FileDownloadRequest",
            TightFileTransferHint::FileUploadRequest => "FileUploadRequest",
            TightFileTransferHint::FileUploadData => "FileUploadData",
            TightFileTransferHint::FileDownloadCancel => "FileDownloadCancel",
            TightFileTransferHint::FileUploadFailed => "FileUploadFailed",
        }
    }
}
