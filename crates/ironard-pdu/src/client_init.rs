use bitflags::bitflags;
use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, ReadCursor, StaticHint, WriteCursor, ensure_fixed_part_size, impl_pdu_pod,
};
use ironvnc_rfc6143_pdu::initialisation::ClientInit;

#[derive(Debug)]
pub struct ArdClientInitHint;

impl Hint for ArdClientInitHint {
    fn as_str(&self) -> &'static str {
        "ArdClientInit"
    }
}

bitflags! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct ArdClientInitFlags: u8 {
        const SHARED = 0x01;
        const SELECT = 0x40;
        const ENHANCED = 0x80;

        const _ = !0;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdClientInit {
    pub flags: ArdClientInitFlags,
}

impl_pdu_pod!(ArdClientInit);

impl StaticHint for ArdClientInit {
    const HINT: &'static dyn Hint = &ArdClientInitHint;
}

impl FindLength for ArdClientInit {
    const FIXED_PART_SIZE: usize = 1 /* flags */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for ArdClientInit {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);
        dst.write_u8(self.flags.bits());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> Decode<'de> for ArdClientInit {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            flags: ArdClientInitFlags::from_bits_retain(src.read_u8()),
        })
    }
}

impl ClientInit for ArdClientInit {}
