use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, VncStr, WriteCursor, ensure_size,
    impl_pdu_borrowing,
};

use crate::file_transfer::ContentParam;
use crate::file_transfer::sub_header::UltraFileTransferSubHeader;

#[derive(Debug)]
struct FileAcceptHint;

impl Hint for FileAcceptHint {
    fn as_str(&self) -> &'static str {
        "FileAccept"
    }
}

/// Status of the file creation on the remote machine.
#[derive(Debug, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum FileAcceptHeaderStatus {
    /// The specified file was created on the remote machine.
    Successful,
    /// The specified file on the remote machine could not be created for some reason (locked, etc).
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct FileAcceptHeader<'a> {
    pub path: VncStr<'a>,
    pub status: FileAcceptHeaderStatus,
}

impl_pdu_borrowing!(FileAcceptHeader, OwnedFileAcceptHeader);

impl StaticHint for FileAcceptHeader<'_> {
    const HINT: &'static dyn Hint = &FileAcceptHint;
}

impl FindLength for FileAcceptHeader<'_> {
    const FIXED_PART_SIZE: usize = UltraFileTransferSubHeader::FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        UltraFileTransferSubHeader::find_frame_length(bytes)
    }
}

impl<'a, 'de: 'a> Decode<'de> for FileAcceptHeader<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        let UltraFileTransferSubHeader { size, length, .. } = UltraFileTransferSubHeader::decode_cursor(src)?;

        ensure_size!(in: src, size: length);
        let file_name = VncStr::from_slice(src.read_slice(length));

        let status = if size == u32::MAX {
            FileAcceptHeaderStatus::Failed
        } else {
            FileAcceptHeaderStatus::Successful
        };

        Ok(Self {
            path: file_name,
            status,
        })
    }
}

impl Encode for FileAcceptHeader<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        let size = if self.status == FileAcceptHeaderStatus::Failed {
            u32::MAX
        } else {
            0
        };

        UltraFileTransferSubHeader {
            content_param: ContentParam(0),
            size,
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

impl IntoOwned for FileAcceptHeader<'_> {
    type Owned = OwnedFileAcceptHeader;

    fn into_owned(self) -> Self::Owned {
        FileAcceptHeader {
            path: self.path.into_owned(),
            status: self.status,
        }
    }
}
