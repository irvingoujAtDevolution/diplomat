use ironvnc_core::{
    cast_int, ensure_body_fixed_part_size, impl_pdu_pod, BodyFindLength, DecodeBody, EncodeBody, Error, Hint, Padding,
    ReadCursor, StaticHint, TypeTag, WriteCursor,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct IDracKeyEvent {
    pub down: bool,
    pub led_status: u8,
    pub keysym: u32,
}

impl TypeTag for IDracKeyEvent {
    const MESSAGE_TYPE: u8 = 246;
}

impl StaticHint for IDracKeyEvent {
    const HINT: &'static dyn Hint = &IDracKeyEventHint;
}

impl BodyFindLength for IDracKeyEvent {
    const BODY_FIXED_PART_SIZE: usize = 1 /* down */ + 1 /* padding */ + 1 /* led status */ + 4 /* keysym */;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl EncodeBody for IDracKeyEvent {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        dst.write_u8(cast_int!(self.down, "key is down")?);
        Padding::<1>::write(dst);
        dst.write_u8(self.led_status);
        dst.write_u32_le(self.keysym);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl DecodeBody<'_> for IDracKeyEvent {
    fn decode_body_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let down = src.read_u8() != 0;
        Padding::<1>::read(src);
        let led_status = src.read_u8();
        let keysym = src.read_u32_le();

        Ok(IDracKeyEvent {
            down,
            led_status,
            keysym,
        })
    }
}

impl_pdu_pod!(IDracKeyEvent);

#[derive(Debug, Clone, Copy)]
pub struct IDracKeyEventHint;

impl Hint for IDracKeyEventHint {
    fn as_str(&self) -> &'static str {
        "KeyEvent"
    }
}
