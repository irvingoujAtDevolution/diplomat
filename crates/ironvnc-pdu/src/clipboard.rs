use crate::cursor::{ReadCursor, WriteCursor};
use crate::padding::Padding;
use crate::string::VncStr;
use crate::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VncClipboardBody<'a> {
    pub text: VncStr<'a>,
}

impl<'a> VncClipboardBody<'a> {
    pub const FIXED_PART_SIZE: usize = 3 /* padding */ + 4 /* length */;

    pub fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        let mut src = ReadCursor::new(bytes);
        ensure_size!(name: "VncClipboardBody", in: src, size: Self::FIXED_PART_SIZE);

        Padding::<3>::read(&mut src);

        let text_length: usize = cast_length!(src.read_u32(), "VncClipboardBody", "text length")?;

        Ok(Self::FIXED_PART_SIZE + text_length)
    }

    pub fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.text.as_bytes().len()
    }
    pub fn encode(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "VncClipboardBody", in: dst, size: self.frame_length());

        Padding::<3>::write(dst);

        encode_string!(dst, self.text, "VncClipboardBody", "text");

        Ok(())
    }

    pub fn decode<'de: 'a>(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_size!(name: "VncClipboardBody", in: src, size: Self::FIXED_PART_SIZE);

        Padding::<3>::read(src);

        Ok(Self {
            text: decode_string!(src, "VncClipboardBody", "text"),
        })
    }
}
