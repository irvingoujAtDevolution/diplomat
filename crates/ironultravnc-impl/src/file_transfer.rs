use ironvnc_core::VncString;
use ironvnc_file_transfer::{Storage, StorageFactory};

/// Stores file transfer-related information.
#[derive(Debug)]
pub struct FileTransferCtx {
    pub status: TransferStatus,
    pub storage_factory: Box<dyn StorageFactory>,
    pub file_transfer_available: Option<bool>,
    pub directory_contents_reception: bool,
}

impl FileTransferCtx {
    pub fn with_storage_factory(storage_factory: Box<dyn StorageFactory>) -> Self {
        FileTransferCtx {
            status: Default::default(),
            storage_factory,
            file_transfer_available: None,
            directory_contents_reception: false,
        }
    }
}

/// Representes file transfer status.
#[derive(Default, Debug)]
pub enum TransferStatus {
    #[default]
    SessionIdle,
    SessionClosed,
    SessionOpen,
    DownloadPending(FileTransfer),
    UploadPending(FileTransfer),
}

/// Represents an ongoing file transfer of a *single* file.
///
/// `checksums` are present only when uploading a file and that file was already partially uploaded to the server.
#[derive(Debug)]
pub struct FileTransfer {
    pub checksums: Option<Vec<u32>>,
    pub file_name: VncString,
    pub storage: Box<dyn Storage>,
}

impl FileTransfer {
    pub fn new(file_name: VncString, storage: Box<dyn Storage>) -> Self {
        FileTransfer {
            checksums: Default::default(),
            file_name,
            storage,
        }
    }
}
