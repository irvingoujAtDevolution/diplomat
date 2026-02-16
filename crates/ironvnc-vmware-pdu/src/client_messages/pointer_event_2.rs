use ironvnc_core::{
    Encode, Error, ErrorContext, FindLength, Hint, ReadCursor, StaticHint, StaticName, WriteCursor,
    ensure_fixed_part_size,
};

#[derive(Default, Debug, PartialEq, Clone, Copy)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct PointerEvent2 {
    pub is_absolute: u8,
    pub mouse_x: u32,
    pub mouse_y: u32,
    pub mouse_button_mask: u32,
    pub wheel_delta_x: i8,
    pub wheel_delta_y: i8,
}

impl FindLength for PointerEvent2 {
    const FIXED_PART_SIZE: usize = 1 /* is absolute */ + 4 /* mouse x position */
        + 4 /* mouse y position */ + 4 /* mouse button mask */ + 1 /* wheel delta x */
        + 1 /* wheel delta y */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for PointerEvent2 {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u8(self.is_absolute);
        dst.write_u32(self.mouse_x);
        dst.write_u32(self.mouse_y);
        dst.write_u32(self.mouse_button_mask);
        // VMRC firstly encodes change for the y coordinate.
        dst.write_i8(self.wheel_delta_y);
        dst.write_i8(self.wheel_delta_x);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl PointerEvent2 {
    pub const IS_ABSOLUTE: u8 = 1;

    // Can't implement Decode trait since we need to pass length to validate length.
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is not equal to [`PointerEvent2::FIXED_PART_SIZE`].
    /// * `src` does not have enough data to read the [`PointerEvent2`].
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

        let is_absolute = src.read_u8();
        let mouse_x = src.read_u32();
        let mouse_y = src.read_u32();
        let mouse_button_mask = src.read_u32();
        // VMRC firstly encodes change of the y coordinate.
        let wheel_delta_y = src.read_i8();
        let wheel_delta_x = src.read_i8();

        Ok(Self {
            is_absolute,
            mouse_x,
            mouse_y,
            mouse_button_mask,
            wheel_delta_x,
            wheel_delta_y,
        })
    }
}

#[derive(Debug)]
struct PointerEvent2Hint;

impl Hint for PointerEvent2Hint {
    fn as_str(&self) -> &'static str {
        "PointerEvent2"
    }
}

impl StaticHint for PointerEvent2 {
    const HINT: &'static dyn Hint = &PointerEvent2Hint;
}

impl StaticName for PointerEvent2 {
    const NAME: &'static str = "PointerEvent2";
}
