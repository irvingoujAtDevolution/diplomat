use bitflags::bitflags;
use ironvnc_core::{
    Encode, Encoding, EncodingId, Error, ErrorContext, Hint, PixelFormat, ReadCursor, StaticHint, StaticName,
    WriteCursor, ensure_fixed_part_size,
};

bitflags! {
    /// These flags represent various capabilities that a server can support.
    /// Each capability is represented by a unique bit mask, which allows for
    /// combinations of multiple capabilities to be enabled simultaneously.
    ///
    /// Reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/libfreevnc/vmrc.c#L20-33
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct VmrcServerCaps: u32 {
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

impl Encode for VmrcServerCaps {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u32(self.bits());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl VmrcServerCaps {
    const FIXED_PART_SIZE: usize = 4 /* caps */;
    // Can't implement Decode trait since we need to pass length to validate length.
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is not equal to [`VmrcServerCaps::FIXED_PART_SIZE`].
    /// * `src` does not have enough data to read the [`VmrcServerCaps`].
    pub fn decode_cursor(src: &mut ReadCursor<'_>, length: usize) -> Result<Self, Error> {
        if length != VmrcServerCaps::FIXED_PART_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("invalid length").with_reason(format!(
                    "given length ({}) while expected length ({})",
                    length,
                    VmrcServerCaps::FIXED_PART_SIZE
                )),
            });
        }
        ensure_fixed_part_size!(in: src);

        Ok(VmrcServerCaps::from_bits_retain(src.read_u32()))
    }
}

#[derive(Debug)]
struct VmrcServerCapsHint;

impl Hint for VmrcServerCapsHint {
    fn as_str(&self) -> &'static str {
        "VmrcServerCaps"
    }
}

impl StaticHint for VmrcServerCaps {
    const HINT: &'static dyn Hint = &VmrcServerCapsHint;
}

impl StaticName for VmrcServerCaps {
    const NAME: &'static str = "VmrcServerCaps";
}

impl Encoding for VmrcServerCaps {
    const ID: EncodingId = EncodingId::VMWARE_SERVER_CAPS;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;
    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }
    fn find_data_length(_: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        Ok(Some(0))
    }
}
