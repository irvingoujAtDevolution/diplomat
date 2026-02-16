use ironvnc_core::{
    Encode, Error, ErrorContext, FindLength, Hint, ReadCursor, StaticHint, StaticName, WriteCursor,
    ensure_fixed_part_size,
};

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Heartbeat {
    pub interval: i16,
}

impl FindLength for Heartbeat {
    const FIXED_PART_SIZE: usize = 2 /* interval */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for Heartbeat {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_i16(self.interval);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Heartbeat {
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is not equal to [`Heartbeat::FIXED_PART_SIZE`].
    /// * `src` does not have enough data to read the [`Heartbeat`].
    pub fn decode_cursor(src: &mut ReadCursor<'_>, length: usize) -> Result<Self, Error> {
        if length != Heartbeat::FIXED_PART_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("invalid length").with_reason(format!(
                    "given length ({}) while expected length ({})",
                    length,
                    Heartbeat::FIXED_PART_SIZE
                )),
            });
        }
        ensure_fixed_part_size!(in: src);

        Ok(Heartbeat {
            interval: src.read_i16(),
        })
    }
}

#[derive(Debug)]
struct HeartbeatHint;

impl Hint for HeartbeatHint {
    fn as_str(&self) -> &'static str {
        "Heartbeat"
    }
}

impl StaticHint for Heartbeat {
    const HINT: &'static dyn Hint = &HeartbeatHint;
}

impl StaticName for Heartbeat {
    const NAME: &'static str = "Heartbeat";
}
