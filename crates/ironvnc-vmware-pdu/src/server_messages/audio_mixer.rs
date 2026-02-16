use ironvnc_core::{
    Encode, Error, ErrorContext, Hint, ReadCursor, StaticHint, StaticName, WriteCursor, ensure_fixed_part_size,
};

#[derive(Debug, Copy, Clone, Ord, PartialOrd, Eq, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct AudioMixer {
    pub channel_id: i32,
    pub msg_type: i32,
    pub data: i32,
    pub flags: i32,
}

impl Encode for AudioMixer {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_i32(self.channel_id);
        dst.write_i32(self.msg_type);
        dst.write_i32(self.data);
        dst.write_i32(self.flags);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl AudioMixer {
    const FIXED_PART_SIZE: usize = 4 /* channel id */ + 4 /* message type */ + 4 /* data */ + 4 /* flags */;

    // Can't implement Decode trait since we need to pass length to validate length.
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is not equal to [`AudioMixer::FIXED_PART_SIZE`].
    /// * `src` does not have enough data to read the [`AudioMixer`].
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

        let channel_id = src.read_i32();
        let msg_type = src.read_i32();
        let data = src.read_i32();
        let flags = src.read_i32();

        Ok(AudioMixer {
            channel_id,
            msg_type,
            data,
            flags,
        })
    }
}

#[derive(Debug)]
struct AudioMixerHint;

impl Hint for AudioMixerHint {
    fn as_str(&self) -> &'static str {
        "AudioMixer"
    }
}

impl StaticHint for AudioMixer {
    const HINT: &'static dyn Hint = &AudioMixerHint;
}

impl StaticName for AudioMixer {
    const NAME: &'static str = "AudioMixer";
}
