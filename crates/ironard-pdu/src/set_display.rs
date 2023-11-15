use ironvnc_pdu::client::ClientPdu;
use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::{
    ensure_body_fixed_part_size, impl_pdu_pod, Error, PduHint, TypedPdu, TypedPduDecode, TypedPduEncode,
};

use crate::ArdClientPduHint;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdSetDisplay {
    pub global: bool,
    pub reserved: u16,
    pub screen_id: u32,
}

impl ClientPdu for ArdSetDisplay {}

impl_pdu_pod!(ArdSetDisplay);

impl TypedPdu for ArdSetDisplay {
    const HINT: &'static dyn PduHint = &ArdClientPduHint::ArdSetDisplay;
    const MESSAGE_TYPE: u8 = 13;

    const BODY_FIXED_PART_SIZE: usize = 1 /* global */ + 2 /* reserved */ + 4 /* screen-id */;
    fn find_body_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::BODY_FIXED_PART_SIZE)
    }
}

impl<'de> TypedPduDecode<'de> for ArdSetDisplay {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Ok(Self {
            global: src.read_u8() != 0,
            reserved: src.read_u16(),
            screen_id: src.read_u32(),
        })
    }
}

impl TypedPduEncode for ArdSetDisplay {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        dst.write_u8(u8::from(self.global));
        dst.write_u16(self.reserved);
        dst.write_u32(self.screen_id);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPdu>::HINT
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}
