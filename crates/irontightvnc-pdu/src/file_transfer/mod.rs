pub use file_create_dir_request::{FileCreateDirRequest, OwnedFileCreateDirRequest};
pub use file_data::{FileData, ModTime};
pub use file_download_cancel::{FileDownloadCancel, OwnedFileDownloadCancel};
pub use file_download_data::{FileDownloadData, OwnedFileDownloadData};
pub use file_download_failed::{FileDownloadFailed, OwnedFileDownloadFailed};
pub use file_download_request::{FileDownloadRequest, OwnedFileDownloadRequest};
pub use file_list_data::{FileListData, OwnedFileListData, SizeData};
pub use file_list_request::{FileListRequest, OwnedFileListRequest, TightFileListFlags};
pub use file_upload_cancel::{FileUploadCancel, OwnedFileUploadCancel};
pub use file_upload_data::{FileUploadData, OwnedFileUploadData};
pub use file_upload_failed::{FileUploadFailed, OwnedFileUploadFailed};
pub use file_upload_request::{FileUploadRequest, OwnedFileUploadRequest};
use ironvnc_core::Hint;

mod file_create_dir_request;
mod file_data;
mod file_download_cancel;
mod file_download_data;
mod file_download_failed;
mod file_download_request;
mod file_list_data;
mod file_list_request;
mod file_upload_cancel;
mod file_upload_data;
mod file_upload_failed;
mod file_upload_request;

// Windows has a path length limit of 260 bytes. However, the TightVNC server has
// a stricter limit of 255 bytes due to possible path conversions on the server.
pub const MAX_PATH: usize = 255;

#[derive(Debug)]
pub enum TightFileTransferHint {
    FileListRequest,
    FileDownloadRequest,
    FileUploadRequest,
    FileUploadData,
    FileDownloadCancel,
    FileUploadFailed,
    FileCreateDirRequest,
    FileListData,
    FileDownloadData,
    FileUploadCancel,
    FileDownloadFailed,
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
            TightFileTransferHint::FileCreateDirRequest => "FileCreateDirRequest",
            TightFileTransferHint::FileListData => "FileListData",
            TightFileTransferHint::FileDownloadData => "FileDownloadData",
            TightFileTransferHint::FileUploadCancel => "FileUploadCancel",
            TightFileTransferHint::FileDownloadFailed => "FileDownloadFailed",
        }
    }
}
