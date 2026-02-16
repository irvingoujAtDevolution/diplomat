use ironvnc_core::{
    Encode, Error, ErrorContext, Hint, Padding, ReadCursor, StaticHint, StaticName, WriteCursor, ensure_fixed_part_size,
};

#[derive(Default, Debug, PartialEq, Clone, Copy)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ClientAcknowledge {
    pub request_id: i8,
    pub render_time: i16,
}

impl Encode for ClientAcknowledge {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_i8(self.request_id);
        Padding::<1>::write(dst);
        dst.write_i16(self.render_time);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl ClientAcknowledge {
    const FIXED_PART_SIZE: usize = 1 /* request id */ + 1 /* padding */ + 2 /* render time */;

    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is not equal to [`ClientAcknowledge::FIXED_PART_SIZE`].
    /// * `src` does not have enough data to read the [`ClientAcknowledge`].
    pub fn decode_cursor(src: &mut ReadCursor<'_>, length: usize) -> Result<Self, Error> {
        if length != ClientAcknowledge::FIXED_PART_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("invalid length").with_reason(format!(
                    "given length ({}) while expected length ({})",
                    length,
                    ClientAcknowledge::FIXED_PART_SIZE
                )),
            });
        }
        ensure_fixed_part_size!(in: src);

        let request_id = src.read_i8();
        Padding::<1>::read(src);
        let render_time = src.read_i16();

        Ok(Self {
            request_id,
            render_time,
        })
    }
}

#[derive(Debug)]
struct ClientAcknowledgeHint;

impl Hint for ClientAcknowledgeHint {
    fn as_str(&self) -> &'static str {
        "ClientAcknowledge"
    }
}

impl StaticHint for ClientAcknowledge {
    const HINT: &'static dyn Hint = &ClientAcknowledgeHint;
}

impl StaticName for ClientAcknowledge {
    const NAME: &'static str = "ClientAcknowledge";
}
