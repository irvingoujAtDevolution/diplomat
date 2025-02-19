use irontightvnc_pdu::{FileDownloadRequest, FileListRequest, OwnedFileDownloadRequest, OwnedFileListRequest};
use proptest::prelude::*;

use crate::rfb::vnc_string;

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
