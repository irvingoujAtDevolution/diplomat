use ironvnc_core::{
    ensure_fixed_part_size, impl_pdu_pod, Decode, Encode, Encoding, EncodingId, Error, FindLength, Hint, PixelFormat,
    ReadCursor, StaticHint, WriteCursor,
};

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VmrcStampUpdate {
    pub frame_time: i64,
}

impl_pdu_pod!(VmrcStampUpdate);

impl FindLength for VmrcStampUpdate {
    const FIXED_PART_SIZE: usize = 8 /* frame time */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for VmrcStampUpdate {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_i64_be_low_high(self.frame_time);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for VmrcStampUpdate {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            frame_time: src.read_i64_be_low_high(),
        })
    }
}

#[derive(Debug)]
pub struct VmrcStampUpdateHint;

impl Hint for VmrcStampUpdateHint {
    fn as_str(&self) -> &'static str {
        "VmrcStampUpdate"
    }
}

impl StaticHint for VmrcStampUpdate {
    const HINT: &'static dyn Hint = &VmrcStampUpdateHint;
}

impl Encoding for VmrcStampUpdate {
    const ID: EncodingId = EncodingId::VMWARE_FRAME_STAMP;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        VmrcStampUpdate::find_frame_length(bytes)
    }
}
