use ironvnc_core::{
    Decode, Encode, Error, FindLength, IntoOwned, ReadCursor, StaticName, VncStr, WriteCursor, cast_int,
    ensure_fixed_part_size, ensure_size,
};

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VFlashBoot<'a> {
    pub id: VncStr<'a>,
}

impl FindLength for VFlashBoot<'_> {
    const FIXED_PART_SIZE: usize = 1 /* length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        ensure_fixed_part_size!(in: bytes);

        let length: usize = cast_int!(bytes[0], "length")?;

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`Self::FIXED_PART_SIZE` + u8::MAX = 256, which can't overflow usize"
        )]
        Ok(Some(Self::FIXED_PART_SIZE + length))
    }
}

impl Encode for VFlashBoot<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u8(cast_int!(self.id.len(), "length")?);
        dst.write_slice(&self.id);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(self.id.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl<'a, 'de: 'a> Decode<'de> for VFlashBoot<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let length = usize::from(src.read_u8());
        ensure_size!(in: src, size: length);

        let id = src.read_slice(length);

        Ok(VFlashBoot {
            id: VncStr::from_slice(id),
        })
    }
}

impl IntoOwned for VFlashBoot<'_> {
    type Owned = VFlashBoot<'static>;

    fn into_owned(self) -> Self::Owned {
        VFlashBoot {
            id: self.id.into_owned(),
        }
    }
}

impl StaticName for VFlashBoot<'_> {
    const NAME: &'static str = "VFlashBoot";
}
