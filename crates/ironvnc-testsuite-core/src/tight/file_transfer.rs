use irontightvnc_pdu::{FileListRequest, OwnedFileListRequest};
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
