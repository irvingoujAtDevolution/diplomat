use ironvnc_core::{ensure_fixed_part_size, Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor};

use crate::AccessMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SharingRequestApproved {
    pub approved_mode: AccessMode,
}

impl FindLength for SharingRequestApproved {
    const FIXED_PART_SIZE: usize = 1 /* approved mode */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for SharingRequestApproved {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u8(self.approved_mode.0);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for SharingRequestApproved {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(SharingRequestApproved {
            approved_mode: AccessMode(src.read_u8()),
        })
    }
}

impl StaticName for SharingRequestApproved {
    const NAME: &'static str = "SharingRequestApproved";
}
