use ironvnc_core::{
    ensure_body_fixed_part_size, impl_pdu_pod, BodyFindLength, DecodeBody, EncodeBody, Error, Hint, Padding,
    ReadCursor, StaticHint, TypeTag, WriteCursor,
};

use crate::IDRAC_MESSAGE_TYPE;

const KEY2_MESSAGE_SUBTYPE: u8 = 179;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct IDracKey2Message {
    pub key2: [u8; 24],
}

impl TypeTag for IDracKey2Message {
    const MESSAGE_TYPE: u8 = IDRAC_MESSAGE_TYPE;
}

impl StaticHint for IDracKey2Message {
    const HINT: &'static dyn Hint = &IDracKey2MessageHint;
}

impl BodyFindLength for IDracKey2Message {
    const BODY_FIXED_PART_SIZE: usize = 1 /* message subtype */ + 24 /* key2 */ + 8 /* padding */;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl EncodeBody for IDracKey2Message {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        dst.write_u8(KEY2_MESSAGE_SUBTYPE);
        dst.write_array(&self.key2);
        Padding::<8>::write(dst);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl DecodeBody<'_> for IDracKey2Message {
    fn decode_body_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let _message_subtype = src.read_u8();
        let key2 = src.read_array();
        Padding::<8>::read(src);

        Ok(IDracKey2Message { key2 })
    }
}

impl_pdu_pod!(IDracKey2Message);

#[derive(Debug, Copy, Clone)]
pub struct IDracKey2MessageHint;

impl Hint for IDracKey2MessageHint {
    fn as_str(&self) -> &'static str {
        "Key2Message"
    }
}
