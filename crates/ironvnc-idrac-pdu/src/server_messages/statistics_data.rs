use ironvnc_core::{Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor, ensure_fixed_part_size};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct StatisticsData {
    pub frame_rate: u16,
    pub compression: u16,
    pub packet_rate: u16,
}

impl FindLength for StatisticsData {
    const FIXED_PART_SIZE: usize = 2 /* frame rate */ + 2 /* compression */ + 2 /* packet rate */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for StatisticsData {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u16_le(self.frame_rate);
        dst.write_u16_le(self.compression);
        dst.write_u16_le(self.packet_rate);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for StatisticsData {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(StatisticsData {
            frame_rate: src.read_u16_le(),
            compression: src.read_u16_le(),
            packet_rate: src.read_u16_le(),
        })
    }
}

impl StaticName for StatisticsData {
    const NAME: &'static str = "StatisticsData";
}
