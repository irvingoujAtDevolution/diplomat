use ironultravnc_pdu::file_transfer::UltraFileTransferVersion;
use ironvnc_core::VncString;

pub type StorageFactory = Box<dyn ironvnc_file_transfer::StorageFactory + Send + Sync + 'static>;
pub type Storage = Box<dyn ironvnc_file_transfer::Storage + Send + Sync + 'static>;

/// Stores file transfer-related information.
#[derive(Debug)]
pub struct FileTransferCtx {
    pub status: TransferStatus,
    pub storage_factory: StorageFactory,
    pub file_transfer_available: Option<bool>,
    pub directory_contents_reception: bool,
    pub version: Option<UltraFileTransferVersion>,
}

impl FileTransferCtx {
    pub fn with_storage_factory(storage_factory: StorageFactory) -> Self {
        FileTransferCtx {
            status: Default::default(),
            storage_factory,
            file_transfer_available: None,
            directory_contents_reception: false,
            version: None,
        }
    }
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
    pub file_name: VncString,
    pub storage: Storage,
}

impl FileTransfer {
    pub fn new(file_name: VncString, storage: Storage) -> Self {
        FileTransfer {
            checksums: Default::default(),
            file_name,
            storage,
        }
    }
}
