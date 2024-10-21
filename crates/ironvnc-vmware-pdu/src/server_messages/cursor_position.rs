use ironvnc_core::{
    impl_pdu_pod, Decode, Encode, Encoding, EncodingId, Error, FindLength, Hint, PixelFormat, ReadCursor, StaticHint,
    WriteCursor,
};

#[derive(Default, Debug, PartialEq, Clone, Copy)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VmrcCursorPosition;

impl_pdu_pod!(VmrcCursorPosition);

#[derive(Debug)]
pub struct VmrcCursorPositionHint;

impl Hint for VmrcCursorPositionHint {
    fn as_str(&self) -> &'static str {
        "VmrcCursorPosition"
    }
}

impl StaticHint for VmrcCursorPosition {
    const HINT: &'static dyn Hint = &VmrcCursorPositionHint;
}

impl FindLength for VmrcCursorPosition {
    const FIXED_PART_SIZE: usize = 0;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl<'de> Decode<'de> for VmrcCursorPosition {
    fn decode_cursor(_: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(Self)
    }
}

impl Encode for VmrcCursorPosition {
    fn encode_cursor(&self, _: &mut WriteCursor<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Encoding for VmrcCursorPosition {
    const ID: EncodingId = EncodingId::VMWARE_CURSOR_POSITION;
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
