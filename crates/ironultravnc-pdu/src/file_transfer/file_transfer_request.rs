use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, StaticName as _, VncStr, WriteCursor,
    check_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

use super::ContentParam;
use crate::file_transfer::sub_header::UltraFileTransferSubHeader;

#[derive(Debug)]
struct FileTransferRequestHint;

impl Hint for FileTransferRequestHint {
    fn as_str(&self) -> &'static str {
        "FileTransferRequest"
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct FileTransferRequest<'a> {
    pub compression: bool,
    pub path: VncStr<'a>,
}

impl StaticHint for FileTransferRequest<'_> {
    const HINT: &'static dyn Hint = &FileTransferRequestHint;
}

impl_pdu_borrowing!(FileTransferRequest, OwnedFileTransferRequest);

impl FindLength for FileTransferRequest<'_> {
    const FIXED_PART_SIZE: usize = UltraFileTransferSubHeader::FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let Some(length) = UltraFileTransferSubHeader::find_frame_length(bytes)? else {
            return Ok(None);
        };

        Ok(Some(length))
    }
}

impl<'a, 'de: 'a> Decode<'de> for FileTransferRequest<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_size!(in: src, size: UltraFileTransferSubHeader::FIXED_PART_SIZE);

        let UltraFileTransferSubHeader { size, length, .. } = UltraFileTransferSubHeader::decode_cursor(src)?;

        ensure_size!(in: src, size: length);

        let path = VncStr::from_slice(src.read_slice(length));

        let compression = if size == 1 {
            true
        } else if size == 0 {
            false
        } else {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "compression",
                reason: "unknown compression value(only 1 or 0 is allowed)",
            });
        };

        Ok(Self { compression, path })
    }
}

impl Encode for FileTransferRequest<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        UltraFileTransferSubHeader {
            content_param: ContentParam(0),
            size: u32::from(self.compression),
            length: self.path.len(),
        }
        .encode_cursor(dst)?;

        dst.write_slice(self.path.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = UltraFileTransferSubHeader::FIXED_PART_SIZE.saturating_add(self.path.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl IntoOwned for FileTransferRequest<'_> {
    type Owned = OwnedFileTransferRequest;

    fn into_owned(self) -> Self::Owned {
        FileTransferRequest {
            compression: self.compression,
            path: self.path.into_owned(),
        }
    }
}
