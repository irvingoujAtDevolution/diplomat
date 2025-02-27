use ironvnc_core::{Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor, ensure_fixed_part_size};

use crate::AccessMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SharingApproval {
    pub approval_type: AccessMode,
    pub client_id: u32,
}

impl FindLength for SharingApproval {
    const FIXED_PART_SIZE: usize = 1 /* approval type */ + 4 /* client id */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for SharingApproval {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u8(self.approval_type.0);
        dst.write_u32_le(self.client_id);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for SharingApproval {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(SharingApproval {
            approval_type: AccessMode(src.read_u8()),
            client_id: src.read_u32_le(),
        })
    }
}

impl StaticName for SharingApproval {
    const NAME: &'static str = "SharingApproval";
}
