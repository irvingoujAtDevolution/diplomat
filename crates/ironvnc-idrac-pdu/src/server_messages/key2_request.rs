use ironvnc_core::{Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Key2Request;

impl FindLength for Key2Request {
    const FIXED_PART_SIZE: usize = 0;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for Key2Request {
    fn encode_cursor(&self, _: &mut WriteCursor<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for Key2Request {
    fn decode_cursor(_: &mut ReadCursor<'_>) -> Result<Self, Error> {
        Ok(Key2Request)
    }
}

impl StaticName for Key2Request {
    const NAME: &'static str = "Key2RequestFromServer";
}
