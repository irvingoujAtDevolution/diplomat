use ironvnc_core::{
    Encode, Error, ErrorContext, FindLength, Hint, ReadCursor, StaticHint, StaticName, WriteCursor,
    ensure_fixed_part_size,
};

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SessionClose {
    pub unknown: i32,
}

impl FindLength for SessionClose {
    const FIXED_PART_SIZE: usize = 4 /* unknown */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for SessionClose {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_i32(self.unknown);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl SessionClose {
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is not equal to [`SessionClose::FIXED_PART_SIZE`].
    /// * `src` does not have enough data to read the [`SessionClose`].
    pub fn decode_cursor(src: &mut ReadCursor<'_>, length: usize) -> Result<Self, Error> {
        if length != SessionClose::FIXED_PART_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("invalid length").with_reason(format!(
                    "given length ({}) while expected length ({})",
                    length,
                    SessionClose::FIXED_PART_SIZE
                )),
            });
        }
        ensure_fixed_part_size!(in: src);

        Ok(SessionClose {
            unknown: src.read_i32(),
        })
    }
}

#[derive(Debug)]
struct SessionCloseHint;

impl Hint for SessionCloseHint {
    fn as_str(&self) -> &'static str {
        "SessionClose"
    }
}

impl StaticHint for SessionClose {
    const HINT: &'static dyn Hint = &SessionCloseHint;
}

impl StaticName for SessionClose {
    const NAME: &'static str = "SessionClose";
}
