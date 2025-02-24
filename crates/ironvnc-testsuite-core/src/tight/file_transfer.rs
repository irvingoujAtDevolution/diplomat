use irontightvnc_pdu::{
    FileCreateDirRequest, FileData, FileDownloadCancel, FileDownloadRequest, FileListRequest, FileUploadData,
    FileUploadFailed, FileUploadRequest, ModTime, OwnedFileCreateDirRequest, OwnedFileDownloadCancel,
    OwnedFileDownloadRequest, OwnedFileListRequest, OwnedFileUploadData, OwnedFileUploadFailed, OwnedFileUploadRequest,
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
        FileListRequest::new(flags, dirname).expect("dirname size is less than 256 bytes")
    }
}

prop_compose! {
    pub fn file_download_request()
    (
        compressed_level in 0..10u8,
        position in any::<u32>(),
        filename in vnc_string()
    ) -> OwnedFileDownloadRequest {
        FileDownloadRequest::new(
            compressed_level,
            position,
            filename
        ).expect("filename size is less than 256 bytes")
    }
}

prop_compose! {
    pub fn file_upload_request()
    (
        compressed_level in 0..10u8,
        position in any::<u32>(),
        filename in vnc_string()
    ) -> OwnedFileUploadRequest {
        FileUploadRequest::new(
            compressed_level,
            position,
            filename
        ).expect("filename size is less than 261 bytes")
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

prop_compose! {
    pub fn file_upload_failed()
    (
        reason in vnc_string()
    ) -> OwnedFileUploadFailed {
        FileUploadFailed {
            reason,
        }
    }
}

prop_compose! {
    pub fn file_create_dir_request()
    (
        dirname in vnc_string()
    ) -> OwnedFileCreateDirRequest {
        FileCreateDirRequest::new(dirname).expect("dirname size is less than 256 bytes")
    }
}
