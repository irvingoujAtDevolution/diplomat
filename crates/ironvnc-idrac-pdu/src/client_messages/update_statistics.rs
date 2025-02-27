use ironvnc_core::{
    Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor, cast_int, ensure_fixed_part_size,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct UpdateStatistics {
    pub state: bool,
}

impl FindLength for UpdateStatistics {
    const FIXED_PART_SIZE: usize = 1 /* state */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for UpdateStatistics {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u8(cast_int!(self.state, "state")?);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for UpdateStatistics {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(UpdateStatistics {
            state: src.read_u8() != 0,
        })
    }
}

impl StaticName for UpdateStatistics {
    const NAME: &'static str = "UpdateStatistics";
}
