use ironvnc_core::{
    Encode, Error, ErrorContext, Hint, ReadCursor, StaticHint, StaticName, WriteCursor, ensure_fixed_part_size,
};

#[derive(Debug, Copy, Clone, Ord, PartialOrd, Eq, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct AudioAck {
    pub audio_timestamp: i64,
}

impl Encode for AudioAck {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_i64_be_low_high(self.audio_timestamp);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl AudioAck {
    const FIXED_PART_SIZE: usize = 8 /* audio timestamp */;

    // Can't implement Decode trait since we need to pass length to validate length.
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is not equal to [`AudioAck::FIXED_PART_SIZE`].
    /// * `src` does not have enough data to read the [`AudioAck`].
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

        let audio_timestamp = src.read_i64_be_low_high();

        Ok(AudioAck { audio_timestamp })
    }
}

#[derive(Debug)]
struct AudioAckHint;

impl Hint for AudioAckHint {
    fn as_str(&self) -> &'static str {
        "AudioAck"
    }
}

impl StaticHint for AudioAck {
    const HINT: &'static dyn Hint = &AudioAckHint;
}

impl StaticName for AudioAck {
    const NAME: &'static str = "AudioAck";
}
