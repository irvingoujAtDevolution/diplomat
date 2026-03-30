use ironvnc_session::SessionAction;

use crate::{FileSystemProvider, WinPathBuf, ZipArchiver};

/// An action to download a file or a folder from the server.
#[derive(Debug, Clone)]
pub struct FileDownloadAction {
    /// A full path to the file on the server side.
    pub path: WinPathBuf,
    /// A size of the file (useful for TightVNC)
    pub file_size: u64,
    /// Whether download file compressed.
    pub compression: bool,
}

impl SessionAction for FileDownloadAction {}

/// An action to download a directory from the server.
#[derive(Debug, Clone)]
pub struct DirectoryDownloadAction {
    /// A full path to the directory on the server side.
    pub path: WinPathBuf,
    /// Whether download directory compressed.
    pub compression: bool,
}

impl SessionAction for DirectoryDownloadAction {}

/// An action to start a file upload to the server
#[derive(Clone)]
pub struct FileTransferUploadAction {
    /// Local path to the file.
    pub path: WinPathBuf,
    /// A full path to the place on the server side where to transfer the file.
    pub dst_path: WinPathBuf,
    /// Whether send file compressed.
    ///
    /// Note: if fie is already compressed, it's send as is.
    pub compression: bool,
    /// A zip archiver used for compressing files before transferring of a directory.
    pub zip_archiver: Box<dyn ZipArchiver>,
}

impl SessionAction for FileTransferUploadAction {}

/// An action to send next file chunk to the server.
/// The caller side is responsible to drive file sending progress.
#[derive(Clone)]
pub struct FileTransferSendNextChunkAction;

impl SessionAction for FileTransferSendNextChunkAction {}

/// An action to abort an ongoing file transfer.
#[derive(Copy, Clone)]
pub struct FileTransferAbortAction;

impl SessionAction for FileTransferAbortAction {}

/// An action to open a file transfer session with UltraVNC server.
/// During session open, server sends if file transfer is available. No transfer will be possible
/// if it is not available. A file transfer session must be opened before any download/upload.
#[derive(Clone)]
pub struct FileTransferSessionOpenAction {
    pub fs_provider: Box<dyn FileSystemProvider>,
    pub zip_archiver: Box<dyn ZipArchiver>,
}

impl SessionAction for FileTransferSessionOpenAction {}

/// An action to end file transfer session.
/// If there's any file transfer ongoing at the time, it will be finished first.
#[derive(Copy, Clone)]
pub struct FileTransferSessionEndAction;

impl SessionAction for FileTransferSessionEndAction {}

/// Ask server to create a directory at given path.
#[derive(Clone)]
pub struct CreateRemoteDirectoryAction {
    /// Path to the new directory.
    pub path: WinPathBuf,
}

impl SessionAction for CreateRemoteDirectoryAction {}

/// Ask server to delete a file at the given path.
#[derive(Clone)]
pub struct DeleteRemoteFileAction {
    /// Path to the file to delete.
    pub path: WinPathBuf,
}

impl SessionAction for DeleteRemoteFileAction {}

/// Ask server to rename an item.
///
/// Although, it's defined like "rename" in _UltraVNC_ file transfer protocol,
/// the server uses [`MoveFile`] to rename, so it should be possible to move a file with this action.
///
/// [`MoveFile`]: https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefile
#[derive(Clone)]
pub struct RenameRemoteItemAction {
    /// Path to a file or directory to rename.
    pub path: WinPathBuf,
    /// New path for the item.
    pub new_path: WinPathBuf,
}

impl SessionAction for RenameRemoteItemAction {}

/// An action to request list of drives of the server.
#[derive(Debug, Clone)]
pub struct RequestDrivesAction;

impl SessionAction for RequestDrivesAction {}

/// An action to request list of files of the directory on the server.
#[derive(Debug, Clone)]
pub struct RequestDirectoryContentAction {
    /// Path to the directory.
    pub path: WinPathBuf,
}

impl SessionAction for RequestDirectoryContentAction {}
