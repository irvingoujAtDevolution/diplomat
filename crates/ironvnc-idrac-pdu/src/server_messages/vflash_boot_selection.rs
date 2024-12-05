use ironvnc_core::{ensure_fixed_part_size, Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor};

use crate::server_messages::vflash_partition_list::VFLASH_LABEL_SIZE;
use crate::server_messages::{IDracString, VFlashLabel};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VFlashBootSelection {
    pub label: VFlashLabel,
}

impl FindLength for VFlashBootSelection {
    const FIXED_PART_SIZE: usize = VFLASH_LABEL_SIZE;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(VFLASH_LABEL_SIZE))
    }
}

impl Encode for VFlashBootSelection {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_array(&self.label.0);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for VFlashBootSelection {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(VFlashBootSelection {
            label: IDracString(src.read_array()),
        })
    }
}

impl StaticName for VFlashBootSelection {
    const NAME: &'static str = "VFlashBootSelection";
}
