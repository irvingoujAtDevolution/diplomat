use bitflags::bitflags;
use ironvnc_core::{
    ensure_fixed_part_size, impl_pdu_pod, Decode, Encode, Encoding, EncodingId, Error, FindLength, Hint, PixelFormat,
    ReadCursor, StaticHint, WriteCursor,
};

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct VmrcCursorState: u16 {
        const VISIBLE = 1;
        const ABSOLUTE = 2;
        const WARP = 4;

        const _ = !0;
    }
}

impl Encode for VmrcCursorState {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u16(self.bits());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl FindLength for VmrcCursorState {
    const FIXED_PART_SIZE: usize = 2 /* flags */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Decode<'_> for VmrcCursorState {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(VmrcCursorState::from_bits_retain(src.read_u16()))
    }
}

#[derive(Debug)]
pub struct VmrcCursorStateHint;

impl Hint for VmrcCursorStateHint {
    fn as_str(&self) -> &'static str {
        "VmrcCursorState"
    }
}

impl StaticHint for VmrcCursorState {
    const HINT: &'static dyn Hint = &VmrcCursorStateHint;
}

impl_pdu_pod!(VmrcCursorState);

impl Encoding for VmrcCursorState {
    const ID: EncodingId = EncodingId::VMWARE_CURSOR_STATE;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        VmrcCursorState::find_frame_length(bytes)
    }
}
