use ironvnc_core::{ensure_fixed_part_size, Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor};

use crate::server_messages::{IDracString, UserName};
use crate::USER_NAME_LENGTH;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SharingRequest {
    pub sender_client_id: u32,
    pub client_name: UserName,
}

impl FindLength for SharingRequest {
    const FIXED_PART_SIZE: usize = 4 /* sender client id */ + USER_NAME_LENGTH;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for SharingRequest {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u32_le(self.sender_client_id);
        dst.write_array(&self.client_name.0);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for SharingRequest {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(SharingRequest {
            sender_client_id: src.read_u32_le(),
            client_name: IDracString(src.read_array()),
        })
    }
}

impl StaticName for SharingRequest {
    const NAME: &'static str = "SharingRequest";
}
