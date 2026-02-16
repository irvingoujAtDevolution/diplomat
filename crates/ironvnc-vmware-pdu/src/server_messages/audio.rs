use ironvnc_core::{
    Encode, Error, ErrorContext, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, StaticName, VncSlice,
    WriteCursor, cast_int, cast_length, check_fixed_part_size, ensure_fixed_part_size, ensure_size,
};

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Audio<'a> {
    pub sample_rate: i32,
    pub num_channels: i32,
    pub sample_size: i32,
    pub container_size: i32,
    pub audio_timestamp: i64,
    pub flags: i32,
    pub data: VncSlice<'a>,
}

impl FindLength for Audio<'_> {
    const FIXED_PART_SIZE: usize = 4 /* length of data slice */ + 4 /* sample rate */
        + 4 /* number of channels */ + 4 /* sample size */ + 4 /* container size */
        + 8 /* audio timestamp */ + 4 /* flags */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);

        let length = src.read_i32();

        let length: usize = cast_length!(length, "length")?;

        let frame_length = Self::FIXED_PART_SIZE.checked_add(length).ok_or(Error::FieldTooBig {
            name: Self::NAME,
            field: "frame_length",
        })?;

        Ok(Some(frame_length))
    }
}
impl<'a> Audio<'a> {
    // Can't implement Decode trait since we need to pass length to validate length.
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * The sum of `data length` (read from input) and [`Audio::FIXED_PART_SIZE`] cannot be represented as `usize`.
    /// * `length` is not equal to the message length computed as sum of
    ///   `data length` (read from input) and [`Audio::FIXED_PART_SIZE`].
    /// * `src` does not have enough data to read the [`Audio`].
    pub fn decode_cursor(src: &mut ReadCursor<'a>, length: usize) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);
        let data_length: usize = cast_length!(src.read_i32(), "length")?;

        let message_size = data_length
            .checked_add(Self::FIXED_PART_SIZE)
            .ok_or(Error::FieldTooBig {
                name: Self::NAME,
                field: "message_size",
            })?;

        if message_size != length {
            return Err(Error::Other {
                context: ErrorContext::new("invalid length").with_reason(format!(
                    "given length ({length}) while expected length ({message_size})"
                )),
            });
        }

        let sample_rate = src.read_i32();
        let num_channels = src.read_i32();
        let sample_size = src.read_i32();
        let container_size = src.read_i32();
        let audio_timestamp = src.read_i64_be_low_high();
        let flags = src.read_i32();

        ensure_size!(in: src, size: data_length);
        let data = VncSlice::from_slice(src.read_slice(data_length));

        Ok(Audio {
            sample_rate,
            num_channels,
            sample_size,
            container_size,
            audio_timestamp,
            flags,
            data,
        })
    }
}

impl Encode for Audio<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_i32(cast_int!(self.data.len(), "data length")?);
        dst.write_i32(self.sample_rate);
        dst.write_i32(self.num_channels);
        dst.write_i32(self.sample_size);
        dst.write_i32(self.container_size);
        dst.write_i64_be_low_high(self.audio_timestamp);
        dst.write_i32(self.flags);
        dst.write_slice(self.data.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(self.data.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

#[derive(Debug)]
struct AudioHint;

impl Hint for AudioHint {
    fn as_str(&self) -> &'static str {
        "Audio"
    }
}

impl StaticHint for Audio<'_> {
    const HINT: &'static dyn Hint = &AudioHint;
}

impl IntoOwned for Audio<'_> {
    type Owned = Audio<'static>;

    fn into_owned(self) -> Self::Owned {
        Audio {
            sample_rate: self.sample_rate,
            num_channels: self.num_channels,
            sample_size: self.sample_size,
            container_size: self.container_size,
            audio_timestamp: self.audio_timestamp,
            flags: self.flags,
            data: self.data.into_owned(),
        }
    }
}

impl StaticName for Audio<'_> {
    const NAME: &'static str = "Audio";
}
