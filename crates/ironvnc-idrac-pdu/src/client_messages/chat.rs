use ironvnc_core::{
    Decode, Encode, Error, FindLength, IntoOwned, ReadCursor, StaticName, VncSlice, WriteCursor, cast_int,
    ensure_fixed_part_size, ensure_size,
};

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Chat<'a> {
    pub message: VncSlice<'a>,
}

impl FindLength for Chat<'_> {
    const FIXED_PART_SIZE: usize = 2 /* message length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        ensure_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let message_len = usize::from(src.read_u16_le());

        Ok(Some(Self::FIXED_PART_SIZE + message_len))
    }
}

impl Encode for Chat<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u16_le(cast_int!(self.message.len(), "message length")?);
        dst.write_slice(&self.message);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(self.message.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl<'a, 'de: 'a> Decode<'de> for Chat<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let message_len = cast_int!(src.read_u16_le(), "message len")?;
        ensure_size!(in: src, size: message_len);

        Ok(Chat {
            message: VncSlice::from_slice(src.read_slice(message_len)),
        })
    }
}

impl IntoOwned for Chat<'_> {
    type Owned = Chat<'static>;

    fn into_owned(self) -> Self::Owned {
        Chat {
            message: self.message.into_owned(),
        }
    }
}

impl StaticName for Chat<'_> {
    const NAME: &'static str = "ClientMessageChat";
}
