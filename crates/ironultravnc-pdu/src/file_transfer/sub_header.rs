use ironvnc_core::{
    Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor, cast_length, check_fixed_part_size,
    ensure_fixed_part_size, ensure_size,
};

use super::ContentParam;

pub(super) struct UltraFileTransferSubHeader {
    pub content_param: ContentParam,
    pub size: u32,
    pub length: usize,
}

impl StaticName for UltraFileTransferSubHeader {
    const NAME: &'static str = "UltraFileTransferSubHeader";
}

impl FindLength for UltraFileTransferSubHeader {
    const FIXED_PART_SIZE: usize = 2 /* content param */ + 4 /* size */ + 4 /* length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);

        let _content_param = src.read_u16();
        let _size = src.read_u32();

        let length: usize = cast_length!(src.read_u32(), "length")?;

        let frame_length = Self::FIXED_PART_SIZE.checked_add(length).ok_or(Error::FieldTooBig {
            name: Self::NAME,
            field: "frame_length",
        })?;

        Ok(Some(frame_length))
    }
}

impl<'de> Decode<'de> for UltraFileTransferSubHeader {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let content_param = ContentParam(src.read_u16_le());
        let size = src.read_u32();
        let length: usize = cast_length!(src.read_u32(), "length")?;

        Ok(Self {
            content_param,
            size,
            length,
        })
    }
}

impl Encode for UltraFileTransferSubHeader {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u16_le(self.content_param.0);
        dst.write_u32(self.size);
        dst.write_u32(cast_length!(self.length, "length")?);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}
