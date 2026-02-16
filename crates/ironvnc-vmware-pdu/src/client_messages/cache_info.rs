use bitflags::bitflags;
use ironvnc_core::{
    Encode, Error, ErrorContext, FindLength, Hint, ReadCursor, StaticHint, StaticName, WriteCursor,
    ensure_fixed_part_size, ensure_size,
};

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct CacheInfo {
    pub flags: CacheInfoFlags,
    pub cache_size_entries: i16,
    pub cache_size_kb: u32,
}

impl FindLength for CacheInfo {
    const FIXED_PART_SIZE: usize = 4 /* flags */ + 2 /* cache size entries */
        + 4 /* cache size */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl CacheInfo {
    // Can't implement Decode trait since we need to pass length to validate length.
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is not equal to [`CacheInfo::FIXED_PART_SIZE`].
    /// * `src` does not have enough data to read the [`CacheInfo`].
    pub fn decode_cursor(src: &mut ReadCursor<'_>, length: usize) -> Result<Self, Error> {
        if length != Self::FIXED_PART_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("invalid length").with_reason(format!(
                    "given length ({}) while expected length ({})",
                    length,
                    CacheInfo::FIXED_PART_SIZE
                )),
            });
        }

        ensure_fixed_part_size!(in: src);

        let flags = CacheInfoFlags::from_bits_retain(src.read_u32());
        let cache_size_entries = src.read_i16();
        let cache_size_kb = src.read_u32();

        Ok(CacheInfo {
            flags,
            cache_size_entries,
            cache_size_kb,
        })
    }
}

impl Encode for CacheInfo {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u32(self.flags.bits());
        dst.write_i16(self.cache_size_entries);
        dst.write_u32(self.cache_size_kb);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

#[derive(Debug)]
struct CacheInfoHint;

impl Hint for CacheInfoHint {
    fn as_str(&self) -> &'static str {
        "CacheInfo"
    }
}

impl StaticHint for CacheInfo {
    const HINT: &'static dyn Hint = &CacheInfoHint;
}

impl StaticName for CacheInfo {
    const NAME: &'static str = "CacheInfo";
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct CacheInfoFlags: u32 {
        const DISABLE_OFFSCREEN_SURFACE = 2;
        const REPLAY = 4;

        const _ = !0;
    }
}
