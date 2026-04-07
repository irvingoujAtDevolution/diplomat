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

#[expect(clippy::missing_panics_doc, reason = "panic is not possible")]
pub fn file_list_request() -> impl Strategy<Value = OwnedFileListRequest> {
    (any::<u8>(), filename()).prop_map(|(flags, dirname)| {
        FileListRequest::new(TightFileListFlags::from_bits_retain(flags), dirname)
            .expect("dirname size is less than 256 bytes")
    })
}

#[expect(clippy::missing_panics_doc, reason = "panic is not possible")]
pub fn file_download_request() -> impl Strategy<Value = OwnedFileDownloadRequest> {
    (0..10u8, any::<u32>(), filename()).prop_map(|(compressed_level, position, filename)| {
        FileDownloadRequest::new(compressed_level, position, filename).expect("filename size is less than 256 bytes")
    })
}

#[expect(clippy::missing_panics_doc, reason = "panic is not possible")]
pub fn file_upload_request() -> impl Strategy<Value = OwnedFileUploadRequest> {
    (0..10u8, any::<u32>(), filename()).prop_map(|(compressed_level, position, filename)| {
        FileUploadRequest::new(compressed_level, position, filename).expect("filename size is less than 261 bytes")
    })
}

#[expect(clippy::missing_panics_doc, reason = "panic is not possible")]
pub fn file_upload_data() -> impl Strategy<Value = OwnedFileUploadData> {
    (0..10u8, file_data()).prop_map(|(compressed_level, file_data)| {
        FileUploadData::new(compressed_level, file_data).expect("file content size is less than u16::MAX")
    })
}

pub fn file_download_cancel() -> impl Strategy<Value = OwnedFileDownloadCancel> {
    vnc_string().prop_map(|reason| FileDownloadCancel { reason })
}

pub fn file_upload_failed() -> impl Strategy<Value = OwnedFileUploadFailed> {
    vnc_string().prop_map(|reason| FileUploadFailed { reason })
}

#[expect(clippy::missing_panics_doc, reason = "panic is not possible")]
pub fn file_create_dir_request() -> impl Strategy<Value = OwnedFileCreateDirRequest> {
    filename().prop_map(|dirname| FileCreateDirRequest::new(dirname).expect("dirname size is less than 256 bytes"))
}

fn size_data() -> impl Strategy<Value = SizeData> {
    (any::<u32>(), any::<u32>()).prop_map(|(size, data)| SizeData { size, data })
}

#[expect(clippy::missing_panics_doc, reason = "panic is not possible")]
pub fn file_list_data() -> impl Strategy<Value = OwnedFileListData> {
    (0..6usize)
        .prop_flat_map(|num_files| (any::<u8>(), vec(size_data(), num_files), vec(filename(), num_files)))
        .prop_map(|(flags, size_data, filenames)| {
            FileListData::new(TightFileListFlags::from_bits_retain(flags), size_data, filenames)
                .expect("filenames summary length is less than u16::MAX")
        })
}

#[expect(clippy::missing_panics_doc, reason = "panic is not possible")]
pub fn file_download_data() -> impl Strategy<Value = OwnedFileDownloadData> {
    (0..10u8, file_data()).prop_map(|(compress_level, file_data)| {
        FileDownloadData::new(compress_level, file_data).expect("file content size is less than u16::MAX")
    })
}

pub fn file_upload_cancel() -> impl Strategy<Value = OwnedFileUploadCancel> {
    vnc_string().prop_map(|reason| FileUploadCancel { reason })
}

pub fn file_download_failed() -> impl Strategy<Value = OwnedFileDownloadFailed> {
    vnc_string().prop_map(|reason| FileDownloadFailed { reason })
}
