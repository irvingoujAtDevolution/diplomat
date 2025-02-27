use irontightvnc_pdu::{
    FileCreateDirRequest, FileData, FileDownloadCancel, FileDownloadData, FileDownloadFailed, FileDownloadRequest,
    FileListData, FileListRequest, FileUploadCancel, FileUploadData, FileUploadFailed, FileUploadRequest, ModTime,
    OwnedFileCreateDirRequest, OwnedFileDownloadCancel, OwnedFileDownloadData, OwnedFileDownloadFailed,
    OwnedFileDownloadRequest, OwnedFileListData, OwnedFileListRequest, OwnedFileUploadCancel, OwnedFileUploadData,
    OwnedFileUploadFailed, OwnedFileUploadRequest, SizeData, TightFileListFlags,
};
use ironvnc_core::VncSlice;
use proptest::collection::vec;
use proptest::prelude::*;

use crate::fs::filename;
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
        dirname in filename()
    ) -> OwnedFileListRequest {
        FileListRequest::new(TightFileListFlags::from_bits_retain(flags), dirname).expect("dirname size is less than 256 bytes")
    }
}

prop_compose! {
    pub fn file_download_request()
    (
        compressed_level in 0..10u8,
        position in any::<u32>(),
        filename in filename()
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
        filename in filename()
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
        dirname in filename()
    ) -> OwnedFileCreateDirRequest {
        FileCreateDirRequest::new(dirname).expect("dirname size is less than 256 bytes")
    }
}

prop_compose! {
    pub fn size_data()
    (
        size in any::<u32>(),
        data in any::<u32>(),
    ) -> SizeData {
        SizeData {
            size,
            data,
        }
    }
}

prop_compose! {
    pub fn file_list_data()
    (num_files in 0..128usize)
    (
        flags in any::<u8>(),
        size_data in vec(size_data(), num_files),
        filenames in vec(filename(), num_files)
    ) -> OwnedFileListData {
        FileListData::new(
            TightFileListFlags::from_bits_retain(flags),
            size_data,
            filenames,
        ).expect("filenames summary length is less than u16::MAX")
    }
}

prop_compose! {
    pub fn file_download_data()
    (
        compress_level in 0..10u8,
        file_data in file_data()
    ) -> OwnedFileDownloadData {
        FileDownloadData::new(compress_level, file_data).expect("file content size is less than u16::MAX")
    }
}

prop_compose! {
    pub fn file_upload_cancel()
    (
        reason in vnc_string()
    ) -> OwnedFileUploadCancel {
        FileUploadCancel {
            reason,
        }
    }
}

prop_compose! {
    pub fn file_download_failed()
    (
        reason in vnc_string()
    ) -> OwnedFileDownloadFailed {
        FileDownloadFailed {
            reason,
        }
    }
}
