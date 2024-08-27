use bitflags::bitflags;
use ironvnc_core::{
    ensure_fixed_part_size, Encode, Error, ErrorContext, Hint, ReadCursor, StaticHint, StaticName, WriteCursor,
};

bitflags! {
    /// These flags represent various capabilities that a server can support.
    /// Each capability is represented by a unique bit mask, which allows for
    /// combinations of multiple capabilities to be enabled simultaneously.
    ///
    /// Reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/libfreevnc/vmrc.c#L20-33
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct ServerCaps: u32 {
        const KEY_EVENT = 1 << 1;
        const CLIENT_CAPS = 1 << 3;
        const UPDATE_ACKNOWLEDGE = 1 << 5;
        const REQUEST_RESOLUTION = 1 << 7;
        const KEY_EVENT_2 = 1 << 8;
        const KEY_EVENT_2_JS = 1 << 9;
        const AUDIO_ACK = 1 << 10;
        const MULTI_MON = 1 << 11;
        const UPDATE_CACHE_INFO = 1 << 12;
        const DISABLING_COPY_UI = 1 << 13;
        const DISABLING_PASTE_UI = 1 << 14;
        const SESSION_CLOSE = 1 << 15;
        const HAS_MKSV_CHAN_CLIPBOARD = 1 << 16;

        const _ = !0;
    }
}

impl Encode for ServerCaps {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u32(self.bits());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl ServerCaps {
    const FIXED_PART_SIZE: usize = 4 /* caps */;
    // Can't implement Decode trait since we need to pass length to validate length.
    pub fn decode_cursor(src: &mut ReadCursor, length: usize) -> Result<Self, Error> {
        if length != ServerCaps::FIXED_PART_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("invalid length").with_reason(format!(
                    "given length ({}) while expected length ({})",
                    length,
                    ServerCaps::FIXED_PART_SIZE
                )),
            });
        }
        ensure_fixed_part_size!(in: src);

        Ok(ServerCaps::from_bits_retain(src.read_u32()))
    }
}

#[derive(Debug)]
struct ServerCapsHint;

impl Hint for ServerCapsHint {
    fn as_str(&self) -> &'static str {
        "ServerCaps"
    }
}

impl StaticHint for ServerCaps {
    const HINT: &'static dyn Hint = &ServerCapsHint;
}

impl StaticName for ServerCaps {
    const NAME: &'static str = "ServerCaps";
}
