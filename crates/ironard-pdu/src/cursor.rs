use ironvnc_core::{
    cast_length, check_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing, impl_pdu_pod,
    Encoding, EncodingId, Error, FindLength, Hint, IntoOwned, PduDecode, PduEncode, PixelFormat, ReadCursor,
    StaticHint, VncSlice, WriteCursor,
};

#[derive(Debug, Clone, Copy)]
pub enum CursorPduHint {
    ArdCursorImageAlpha,
    ArdCursorPosition,
}

impl Hint for CursorPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            CursorPduHint::ArdCursorImageAlpha => "ArdCursorImageAlpha",
            CursorPduHint::ArdCursorPosition => "ArdCursorPosition",
        }
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdCursorImageAlpha<'a> {
    pub cursor_id: u32,
    pub cursor: VncSlice<'a>,
}

impl_pdu_borrowing!(ArdCursorImageAlpha, OwnedArdCursorImageAlpha);

impl StaticHint for ArdCursorImageAlpha<'_> {
    const HINT: &'static dyn Hint = &CursorPduHint::ArdCursorImageAlpha;
}

impl FindLength for ArdCursorImageAlpha<'_> {
    const FIXED_PART_SIZE: usize = 4 /* cursor_id */ + 4 /* cursor length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut src = ReadCursor::new(bytes);
        check_fixed_part_size!(in: src);
        let _cursor_id = src.read_u32();
        let cursor_length: usize = cast_length!(src.read_u32(), "ArdCursorImageAlpha-encoding", "CursorSize")?;

        Ok(Some(Self::FIXED_PART_SIZE + cursor_length))
    }
}

impl<'de> PduDecode<'de> for ArdCursorImageAlpha<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let cursor_id = src.read_u32();

        let cursor_length: usize = cast_length!(src.read_u32(), "ArdCursorImageAlpha-encoding", "CursorSize")?;
        ensure_size!(in: src, size: cursor_length);

        Ok(Self {
            cursor_id,
            cursor: src.read_slice(cursor_length).into(),
        })
    }
}

impl IntoOwned for ArdCursorImageAlpha<'_> {
    type Owned = OwnedArdCursorImageAlpha;

    fn into_owned(self) -> Self::Owned {
        ArdCursorImageAlpha {
            cursor_id: self.cursor_id,
            cursor: self.cursor.into_owned(),
        }
    }
}

impl<'a> PduEncode for ArdCursorImageAlpha<'a> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "ArdCursorImageAlpha encode", in: dst, size: self.frame_length());

        dst.write_u32(self.cursor_id);
        dst.write_u32(cast_length!(
            self.cursor.len(),
            "ArdCursorImageAlpha encode",
            "CursorSize"
        )?);
        dst.write_slice(&self.cursor);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.cursor.len()
    }
}

impl<'a> Encoding for ArdCursorImageAlpha<'a> {
    const ID: EncodingId = EncodingId::ARD_CURSOR_IMAGE_ALPHA;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        ArdCursorImageAlpha::find_frame_length(bytes)
    }
}

#[derive(Default, Debug, PartialEq, Clone, Copy)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdCursorPosition;

impl_pdu_pod!(ArdCursorPosition);

impl StaticHint for ArdCursorPosition {
    const HINT: &'static dyn Hint = &CursorPduHint::ArdCursorPosition;
}

impl FindLength for ArdCursorPosition {
    const FIXED_PART_SIZE: usize = 0;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl<'de> PduDecode<'de> for ArdCursorPosition {
    fn decode_cursor(_: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(Self)
    }
}

impl PduEncode for ArdCursorPosition {
    fn encode_cursor(&self, _: &mut WriteCursor<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Encoding for ArdCursorPosition {
    const ID: EncodingId = EncodingId::ARD_CURSOR_POSITION;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(_: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        Ok(Some(0))
    }
}
