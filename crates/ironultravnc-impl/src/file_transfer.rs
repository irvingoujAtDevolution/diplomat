use ironultravnc_pdu::file_transfer::{SystemTime, UltraFileTransferVersion};
use ironvnc_compression::zlib::Decompressor;
use ironvnc_core::WriteBuf;
use ironvnc_file_transfer::FileTransferStorage;

pub type StorageFactory = Box<dyn ironvnc_file_transfer::StorageFactory + Send + Sync + 'static>;

/// Stores file transfer-related information.
pub struct FileTransferCtx {
    pub status: TransferStatus,
    pub storage_factory: StorageFactory,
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
    pub fn new(
        file_name: String,
        left_bytes: usize,
        timestamp: Option<SystemTime>,
        storage: FileTransferStorage,
    ) -> Self {
        FileTransfer {
            checksums: Default::default(),
            file_name,
            storage,
            left_bytes,
            timestamp,
        }
    }
}
