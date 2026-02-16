use ironvnc_core::{
    Encode, Error, ErrorContext, FindLength, Hint, ReadCursor, StaticHint, StaticName, WriteCursor,
    ensure_fixed_part_size,
};

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ResolutionRequest {
    pub width: i16,
    pub height: i16,
}

impl FindLength for ResolutionRequest {
    const FIXED_PART_SIZE: usize = 2 /* width */ + 2 /* height */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl ResolutionRequest {
    // Can't implement Decode trait since we need to pass length to validate length.
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is not equal to [`ResolutionRequest::FIXED_PART_SIZE`].
    /// * `src` does not have enough data to read the [`ResolutionRequest`].
    pub fn decode_cursor(src: &mut ReadCursor<'_>, length: usize) -> Result<Self, Error> {
        if length != Self::FIXED_PART_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("invalid length").with_reason(format!(
                    "given length ({}) while expected length ({})",
                    length,
                    ResolutionRequest::FIXED_PART_SIZE
                )),
            });
        }

        ensure_fixed_part_size!(in: src);

        let width = src.read_i16();
        let height = src.read_i16();

        Ok(ResolutionRequest { width, height })
    }
}

impl Encode for ResolutionRequest {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_i16(self.width);
        dst.write_i16(self.height);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

#[derive(Debug)]
struct ResolutionRequestHint;

impl Hint for ResolutionRequestHint {
    fn as_str(&self) -> &'static str {
        "ResolutionRequest"
    }
}

impl StaticHint for ResolutionRequest {
    const HINT: &'static dyn Hint = &ResolutionRequestHint;
}

impl StaticName for ResolutionRequest {
    const NAME: &'static str = "ResolutionRequest";
}
