use core::fmt::{Display, Formatter};

use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, StaticName as _, VncSlice, WriteCursor,
    cast_int, cast_length, check_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

use crate::file_transfer::ContentParam;
use crate::file_transfer::sub_header::UltraFileTransferSubHeader;

const FILE_PACKET_MODE_DELTA: u32 = 2;
const FILE_PACKET_MODE_COMPRESSED: u32 = 1;
const FILE_PACKET_MODE_PLAIN: u32 = 0;

#[derive(Debug)]
pub(super) struct FilePacketHint;

impl Hint for FilePacketHint {
    fn as_str(&self) -> &'static str {
        "FilePacket"
    }
}

/// A slice of the transferred file.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum FilePacket<'a> {
    /// Data is sent uncompressed. The max length is 8K.
    Plain(VncSlice<'a>),
    /// Data is sent compressed. The max length is 9K.
    Compressed(VncSlice<'a>),
    /// Delta transfer. Skip the given amount of bytes from the current position.
    Delta(u32),
}

impl FilePacket<'_> {
    /// # Errors
    ///
    /// Returns an error if `self` is `FilePacket::Delta(delta)` and `delta` cannot be represented as `usize`.
    pub fn size(&self) -> Result<usize, Error> {
        match &self {
            FilePacket::Plain(slice) => Ok(slice.len()),
            FilePacket::Compressed(compressed) => Ok(compressed.len()),
            FilePacket::Delta(delta) => Ok(cast_int!(*delta, "delta value")?),
        }
    }
}

impl StaticHint for FilePacket<'_> {
    const HINT: &'static dyn Hint = &FilePacketHint;
}

impl_pdu_borrowing!(FilePacket, OwnedFilePacket);

impl FindLength for FilePacket<'_> {
    const FIXED_PART_SIZE: usize = UltraFileTransferSubHeader::FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let UltraFileTransferSubHeader { size, length, .. } = UltraFileTransferSubHeader::decode(bytes)?;

        if size == FILE_PACKET_MODE_DELTA {
            Ok(Some(Self::FIXED_PART_SIZE))
        } else {
            let frame_length = length.checked_add(Self::FIXED_PART_SIZE).ok_or(Error::FieldTooBig {
                name: Self::NAME,
                field: "frame_length",
            })?;

            Ok(Some(frame_length))
        }
    }
}

impl<'a, 'de: 'a> Decode<'de> for FilePacket<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        let UltraFileTransferSubHeader { length, size, .. } = UltraFileTransferSubHeader::decode_cursor(src)?;

        if size == FILE_PACKET_MODE_DELTA {
            return Ok(Self::Delta(cast_length!(length, "delta length")?));
        }

        ensure_size!(in: src, size: length);
        let data = VncSlice::from_slice(src.read_slice(length));

        if size == FILE_PACKET_MODE_PLAIN {
            Ok(Self::Plain(data))
        } else {
            // Any other size is threaded as a compressed data, although there is FILE_PACKET_MODE_COMPRESSED constant.
            Ok(Self::Compressed(data))
        }
    }
}

impl Encode for FilePacket<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        let (size, length, payload) = match &self {
            FilePacket::Plain(data) => (FILE_PACKET_MODE_PLAIN, data.len(), data.as_bytes()),
            FilePacket::Compressed(data) => (FILE_PACKET_MODE_COMPRESSED, data.len(), data.as_bytes()),
            FilePacket::Delta(length) => {
                #[expect(
                    clippy::as_conversions,
                    reason = "`as` used here to help the compiler to infer target type"
                )]
                let payload = &[] as &[u8];
                (FILE_PACKET_MODE_DELTA, cast_length!(*length, "delta length")?, payload)
            }
        };

        UltraFileTransferSubHeader {
            content_param: ContentParam(0),
            size,
            length,
        }
        .encode_cursor(dst)?;

        dst.write_slice(payload);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let data_length = match self {
            FilePacket::Plain(data) => data.len(),
            FilePacket::Compressed(data) => data.len(),
            FilePacket::Delta(_) => 0,
        };

        let frame_length = UltraFileTransferSubHeader::FIXED_PART_SIZE.saturating_add(data_length);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl IntoOwned for FilePacket<'_> {
    type Owned = OwnedFilePacket;

    fn into_owned(self) -> Self::Owned {
        match self {
            FilePacket::Plain(data) => FilePacket::Plain(data.into_owned()),
            FilePacket::Compressed(data) => FilePacket::Compressed(data.into_owned()),
            FilePacket::Delta(length) => FilePacket::Delta(length),
        }
    }
}

impl Display for FilePacket<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        match &self {
            FilePacket::Plain(data) => write!(f, "FilePacket with {} of bytes", data.len()),
            FilePacket::Compressed(data) => write!(f, "FilePacket with {} of compressed bytes", data.len()),
            FilePacket::Delta(length) => write!(f, "FilePacket delta transfer of {length} bytes"),
        }
    }
}
