use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::encoding::{Encoding, EncodingId};
use ironvnc_pdu::pixel_format::PixelFormat;
use ironvnc_pdu::vec::VncSlice;
use ironvnc_pdu::{
    cast_length, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing, impl_pdu_pod, Error, IntoOwnedPdu, Pdu,
    PduDecode, PduEncode, PduHint,
};

#[derive(Debug, Clone, Copy)]
pub enum CursorPduHint {
    ArdCursorImageAlpha,
    ArdCursorPosition,
}

impl PduHint for CursorPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            CursorPduHint::ArdCursorImageAlpha => "ArdCursorImageAlpha",
            CursorPduHint::ArdCursorPosition => "ArdCursorPosition",
        }
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdCursorImageAlpha<'a> {
    pub cursor_id: u32,
    pub cursor: VncSlice<'a>,
}

impl<'a> Pdu for ArdCursorImageAlpha<'a> {
    const HINT: &'static dyn PduHint = &CursorPduHint::ArdCursorImageAlpha;
    const FIXED_PART_SIZE: usize = 4 /* cursor_id */ + 4 /* cursor length */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        let mut src = ReadCursor::new(bytes);
        ensure_fixed_part_size!(in: src);
        let _cursor_id = src.read_u32();
        let cursor_length: usize = cast_length!(src.read_u32(), "ArdCursorImageAlpha-encoding", "CursorSize")?;

        Ok(Self::FIXED_PART_SIZE + cursor_length)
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

impl_pdu_borrowing!(ArdCursorImageAlpha, OwnedArdCursorImageAlpha);

impl IntoOwnedPdu for ArdCursorImageAlpha<'_> {
    type Owned = OwnedArdCursorImageAlpha;

    fn into_owned_pdu(self) -> Self::Owned {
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

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.cursor.len()
    }
}

impl<'a> Encoding for ArdCursorImageAlpha<'a> {
    const ID: EncodingId = EncodingId::ARD_CURSOR_IMAGE_ALPHA;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(data: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn read_data<'de>(src: &mut ReadCursor<'de>, _: &PixelFormat, _: u16, _: u16) -> Result<&'de [u8], Error> {
        let length = ArdCursorImageAlpha::find_frame_length(src.remaining())?;

        ensure_size!(name: "ArdCursorImageAlpha encoding cursor", in: src, size: length);
        Ok(src.read_slice(length))
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<usize, Error> {
        ArdCursorImageAlpha::find_frame_length(bytes)
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdCursorPosition {}

impl Pdu for ArdCursorPosition {
    const HINT: &'static dyn PduHint = &CursorPduHint::ArdCursorPosition;
    const FIXED_PART_SIZE: usize = 0;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl<'de> PduDecode<'de> for ArdCursorPosition {
    fn decode_cursor(_: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(Self {})
    }
}

impl PduEncode for ArdCursorPosition {
    fn encode_cursor(&self, _: &mut WriteCursor<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl_pdu_pod!(ArdCursorPosition);

impl Encoding for ArdCursorPosition {
    const ID: EncodingId = EncodingId::ARD_CURSOR_POSITION;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(data: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn read_data<'de>(_: &mut ReadCursor<'de>, _: &PixelFormat, _: u16, _: u16) -> Result<&'de [u8], Error> {
        Ok(&[])
    }

    fn find_data_length(_: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<usize, Error> {
        Ok(0)
    }
}
