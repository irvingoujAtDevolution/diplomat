use ironvnc_core::{ensure_fixed_part_size, Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct GracefulShutdown(pub u8);

impl GracefulShutdown {
    pub const TERMINATED_VIA_WEB_CONSOLE: Self = Self(3);
    pub const SHARING_REQUEST_TIMEOUT: Self = Self(10);
    pub const NO_RESPONSE_FROM_CLIENT: Self = Self(15);
    pub const ERROR_CODE_PRIVILEGE_NOT_DEFINED: Self = Self(22);
}

impl FindLength for GracefulShutdown {
    const FIXED_PART_SIZE: usize = 1 /* shutdown reason */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for GracefulShutdown {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u8(self.0);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for GracefulShutdown {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(GracefulShutdown(src.read_u8()))
    }
}

impl StaticName for GracefulShutdown {
    const NAME: &'static str = "GracefulShutdown";
}
