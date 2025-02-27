use ironvnc_core::{
    Decode, Encode, Encoding, EncodingId, Error, FindLength, Hint, PixelFormat, ReadCursor, StaticHint, WriteCursor,
    ensure_fixed_part_size, impl_pdu_pod,
};

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VmrcKeyRepeatInfo {
    pub state: i16,
    pub period: i32,
    pub delay: i32,
}

impl_pdu_pod!(VmrcKeyRepeatInfo);

impl FindLength for VmrcKeyRepeatInfo {
    const FIXED_PART_SIZE: usize = 2 /* state */ + 4 /* period */ + 4 /* delay */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for VmrcKeyRepeatInfo {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_i16(self.state);
        dst.write_i32(self.period);
        dst.write_i32(self.delay);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for VmrcKeyRepeatInfo {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            state: src.read_i16(),
            period: src.read_i32(),
            delay: src.read_i32(),
        })
    }
}

#[derive(Debug)]
pub struct VmrcKeyRepeatInfoHint;

impl Hint for VmrcKeyRepeatInfoHint {
    fn as_str(&self) -> &'static str {
        "VmrcKeyRepeatInfo"
    }
}

impl StaticHint for VmrcKeyRepeatInfo {
    const HINT: &'static dyn Hint = &VmrcKeyRepeatInfoHint;
}

impl Encoding for VmrcKeyRepeatInfo {
    const ID: EncodingId = EncodingId::VMWARE_KEY_REPEAT;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        VmrcKeyRepeatInfo::find_frame_length(bytes)
    }
}
