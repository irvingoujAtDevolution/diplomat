use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, ReadCursor, StaticHint, StaticName as _, WriteCursor, ensure_size,
    impl_pdu_pod,
};

use crate::file_transfer::ContentParam;
use crate::file_transfer::sub_header::UltraFileTransferSubHeader;

#[derive(Debug)]
struct FileTransferAccessHint;

impl Hint for FileTransferAccessHint {
    fn as_str(&self) -> &'static str {
        "FileTransferAccess"
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct FileTransferAccess {
    pub allowed: bool,
}

impl_pdu_pod!(FileTransferAccess);

impl StaticHint for FileTransferAccess {
    const HINT: &'static dyn Hint = &FileTransferAccessHint;
}

impl FindLength for FileTransferAccess {
    const FIXED_PART_SIZE: usize = UltraFileTransferSubHeader::FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        UltraFileTransferSubHeader::find_frame_length(bytes)
    }
}

impl<'de> Decode<'de> for FileTransferAccess {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        let UltraFileTransferSubHeader { size, length, .. } = UltraFileTransferSubHeader::decode_cursor(src)?;

        ensure_size!(in: src, size: length);
        let _ = src.read_slice(length);

        let allowed = if size == u32::MAX {
            false
        } else if size == 1 {
            true
        } else {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "permission",
                reason: "unknown permission value",
            });
        };

        Ok(Self { allowed })
    }
}

impl Encode for FileTransferAccess {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        UltraFileTransferSubHeader {
            content_param: ContentParam(0),
            size: if self.allowed { 1 } else { u32::MAX },
            length: 0,
        }
        .encode_cursor(dst)
    }

    fn frame_length(&self) -> usize {
        UltraFileTransferSubHeader::FIXED_PART_SIZE
    }
}
