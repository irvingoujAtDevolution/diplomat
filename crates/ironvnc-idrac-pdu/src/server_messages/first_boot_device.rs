use ironvnc_core::{Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor, ensure_fixed_part_size};

use crate::BootOption;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct FirstBootDevice {
    pub boot_device: BootOption,
}

impl FindLength for FirstBootDevice {
    const FIXED_PART_SIZE: usize = 1 /* boot device */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for FirstBootDevice {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u8(self.boot_device.0);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for FirstBootDevice {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(FirstBootDevice {
            boot_device: BootOption(src.read_u8()),
        })
    }
}

impl StaticName for FirstBootDevice {
    const NAME: &'static str = "FirstBootDevice";
}
