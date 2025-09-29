use ironvnc_core::{Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor, ensure_fixed_part_size};

use crate::server_messages::{IDracString, VFlashLabel};

pub(super) const VFLASH_LABEL_SIZE: usize = 7;
const NUM_LABELS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VFlashPartitionList {
    pub labels: [VFlashLabel; NUM_LABELS],
}

impl FindLength for VFlashPartitionList {
    const FIXED_PART_SIZE: usize = NUM_LABELS * VFLASH_LABEL_SIZE;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for VFlashPartitionList {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        for label in &self.labels {
            dst.write_array(&label.0);
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for VFlashPartitionList {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let mut labels = [IDracString([0; VFLASH_LABEL_SIZE]); NUM_LABELS];
        for label in labels.iter_mut().take(NUM_LABELS) {
            *label = IDracString(src.read_array());
        }

        Ok(VFlashPartitionList { labels })
    }
}

impl StaticName for VFlashPartitionList {
    const NAME: &'static str = "VFlashPartitionList";
}
