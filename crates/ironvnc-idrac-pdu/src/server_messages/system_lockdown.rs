use ironvnc_core::{Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor, ensure_fixed_part_size};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SystemLockdown {
    pub system_lockdown_status: u8,
}

impl FindLength for SystemLockdown {
    const FIXED_PART_SIZE: usize = 1 /* system lockdown status */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for SystemLockdown {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u8(self.system_lockdown_status);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for SystemLockdown {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(SystemLockdown {
            system_lockdown_status: src.read_u8(),
        })
    }
}

impl StaticName for SystemLockdown {
    const NAME: &'static str = "SystemLockdown";
}
