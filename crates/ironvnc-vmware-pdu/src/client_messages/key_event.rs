use ironvnc_core::{
    Encode, Error, ErrorContext, Hint, Padding, ReadCursor, StaticHint, StaticName, WriteCursor, ensure_fixed_part_size,
};

#[derive(Debug, Copy, Clone, Ord, PartialOrd, Eq, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct KeyEvent {
    pub key: u16,
    pub down_flag: bool,
}

impl Encode for KeyEvent {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u16(self.key);
        dst.write_u8(self.down_flag.into());

        Padding::<1>::write(dst);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl KeyEvent {
    const FIXED_PART_SIZE: usize = 2 /* key */ + 1 /* down flag */ + 1 /* padding */;

    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is not equal to [`KeyEvent::FIXED_PART_SIZE`].
    /// * `src` does not have enough data to read the [`KeyEvent`].
    pub fn decode_cursor(src: &mut ReadCursor<'_>, length: usize) -> Result<Self, Error> {
        if length != Self::FIXED_PART_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("invalid length").with_reason(format!(
                    "given length ({}) while expected length ({})",
                    length,
                    Self::FIXED_PART_SIZE
                )),
            });
        }

        ensure_fixed_part_size!(in: src);

        let key = src.read_u16();
        let down_flag = src.read_u8() != 0;
        Padding::<1>::read(src);

        Ok(KeyEvent { key, down_flag })
    }
}

#[derive(Debug)]
struct KeyEventHint;

impl Hint for KeyEventHint {
    fn as_str(&self) -> &'static str {
        "KeyEvent"
    }
}

impl StaticHint for KeyEvent {
    const HINT: &'static dyn Hint = &KeyEventHint;
}

impl StaticName for KeyEvent {
    const NAME: &'static str = "KeyEvent";
}
