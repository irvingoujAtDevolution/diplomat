use bitflags::bitflags;
use ironvnc_core::{
    Encode, Error, ErrorContext, Hint, ReadCursor, StaticHint, StaticName, WriteCursor, ensure_fixed_part_size,
};

bitflags! {
    /// These flags represent various capabilities that a client can support.
    /// Each capability is represented by a unique bit mask, which allows for
    /// combinations of multiple capabilities to be enabled simultaneously.
    ///
    /// Reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/libfreevnc/vmrc.c#L10-L18
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct ClientCaps: u32 {
        const HEARTBEAT = 1 << 8;
        const VORBIS_AUDIO_CLIPS = 1 << 9;
        const OPUS_AUDIO_CLIPS = 1 << 10;
        const AAC_AUDIO_CLIPS = 1 << 11;
        const AUDIO_ACK = 1 << 12;
        const SET_RECONNECT_TOKEN = 1 << 14;
        const SESSION_CLOSE = 1 << 15;
        const USE_MKSV_CHAN_CLIPBOARD = 1 << 16;
        const USE_AUDIO_MIXER = 1 << 17;

        const _ = !0;
    }
}

impl Encode for ClientCaps {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u32(self.bits());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}
impl ClientCaps {
    const FIXED_PART_SIZE: usize = 4 /* caps */;
    // Can't implement Decode trait since we need to pass length to validate length.
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is not equal to [`ClientCaps::FIXED_PART_SIZE`].
    /// * `src` does not have enough data to read the [`ClientCaps`].
    pub fn decode_cursor(src: &mut ReadCursor<'_>, length: usize) -> Result<Self, Error> {
        if length != ClientCaps::FIXED_PART_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("invalid length").with_reason(format!(
                    "given length ({}) while expected length ({})",
                    length,
                    ClientCaps::FIXED_PART_SIZE
                )),
            });
        }
        ensure_fixed_part_size!(in: src);

        Ok(ClientCaps::from_bits_retain(src.read_u32()))
    }
}

#[derive(Debug)]
struct ClientCapsHint;

impl Hint for ClientCapsHint {
    fn as_str(&self) -> &'static str {
        "ClientCaps"
    }
}

impl StaticHint for ClientCaps {
    const HINT: &'static dyn Hint = &ClientCapsHint;
}

impl StaticName for ClientCaps {
    const NAME: &'static str = "ClientCaps";
}
