use irontightvnc_pdu::{
    FileData, FileDownloadCancel, FileDownloadRequest, FileListRequest, FileUploadData, FileUploadRequest, ModTime,
    OwnedFileDownloadCancel, OwnedFileDownloadRequest, OwnedFileListRequest, OwnedFileUploadData,
    OwnedFileUploadRequest,
};
use ironvnc_core::VncSlice;
use proptest::collection::vec;
use proptest::prelude::*;

use crate::rfb::vnc_string;

fn file_data() -> impl Strategy<Value = FileData<'static>> {
    prop_oneof![
        vec(any::<u8>(), 1..=128)
            .prop_map(VncSlice::from)
            .prop_map(FileData::FileContent),
        any::<u32>().prop_map(ModTime).prop_map(FileData::ModTime),
    ]
}

prop_compose! {
    pub fn file_list_request()
    (
        flags in any::<u8>(),
        dirname in vnc_string()
    ) -> OwnedFileListRequest {
        FileListRequest {
            flags,
            dirname
        }
    }
}

prop_compose! {
    pub fn file_download_request()
    (
        compressed_level in 0..10u8,
        position in any::<u32>(),
        filename in vnc_string()
    ) -> OwnedFileDownloadRequest {
        FileDownloadRequest {
            compressed_level,
            position,
            filename
        }
    }
}

prop_compose! {
    pub fn file_upload_request()
    (
        compressed_level in 0..10u8,
        position in any::<u32>(),
        filename in vnc_string()
    ) -> OwnedFileUploadRequest {
        FileUploadRequest {
            compressed_level,
            position,
            filename
        }
    }
}

prop_compose! {
    pub fn file_upload_data()
    (
        compressed_level in 0..10u8,
        file_data in file_data()
    ) -> OwnedFileUploadData {
        FileUploadData::new(compressed_level, file_data).expect("file content size is less than u16::MAX")
    }
}

prop_compose! {
    pub fn file_download_cancel()
    (
        reason in vnc_string()
    ) -> OwnedFileDownloadCancel {
        FileDownloadCancel {
            reason,
        }
    }
}
