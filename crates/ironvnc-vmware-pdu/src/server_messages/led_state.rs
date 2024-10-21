use bitflags::bitflags;
use ironvnc_core::{
    ensure_fixed_part_size, impl_pdu_pod, Decode, Encode, Encoding, EncodingId, Error, FindLength, Hint, PixelFormat,
    ReadCursor, StaticHint, WriteCursor,
};

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct VmrcLedState: u32 {
        const SCROLL_LOCK = 0;
        const CAPS_LOCK = 1;
        const NUM_LOCK = 2;

        const _ = !0;
    }
}

impl Encode for VmrcLedState {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u32(self.bits());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl FindLength for VmrcLedState {
    const FIXED_PART_SIZE: usize = 4 /* flags */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Decode<'_> for VmrcLedState {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(VmrcLedState::from_bits_retain(src.read_u32()))
    }
}

#[derive(Debug)]
pub struct VmrcLedStateHint;

impl Hint for VmrcLedStateHint {
    fn as_str(&self) -> &'static str {
        "VmrcCursorState"
    }
}

impl StaticHint for VmrcLedState {
    const HINT: &'static dyn Hint = &VmrcLedStateHint;
}

impl_pdu_pod!(VmrcLedState);

impl Encoding for VmrcLedState {
    const ID: EncodingId = EncodingId::VMWARE_LED_STATE;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        VmrcLedState::find_frame_length(bytes)
    }
}
