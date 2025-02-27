use ironvnc_core::{Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor, ensure_fixed_part_size};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct FpsData {
    pub frame_rate: u16,
}

impl FindLength for FpsData {
    const FIXED_PART_SIZE: usize = 2 /* frame rate */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for FpsData {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u16_le(self.frame_rate);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for FpsData {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(FpsData {
            frame_rate: src.read_u16_le(),
        })
    }
}

impl StaticName for FpsData {
    const NAME: &'static str = "FpsData";
}
