use core::fmt::Debug;

use ironvnc_pdu::client::ClientPdu;
use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::padding::Padding;
use ironvnc_pdu::{
    ensure_body_fixed_part_size, impl_pdu_pod, Error, PduHint, TypedPdu, TypedPduDecode, TypedPduEncode,
};

use crate::ArdClientPduHint;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdAutoFrameUpdate {
    pub enabled: bool,
    pub interval: u32,
    pub x_pos: u16,
    pub y_pos: u16,
    pub width: u16,
    pub height: u16,
}

impl ClientPdu for ArdAutoFrameUpdate {}

impl_pdu_pod!(ArdAutoFrameUpdate);

impl TypedPdu for ArdAutoFrameUpdate {
    const HINT: &'static dyn PduHint = &ArdClientPduHint::ArdAutoFrameUpdate;
    const MESSAGE_TYPE: u8 = 9;

    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2
        /* enabled */ + 4/* interval */ + 2 /* x_pos */ + 2 /* y_pos */
        + 2 /* width */ + 2 /* height */;

    fn find_body_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::BODY_FIXED_PART_SIZE)
    }
}

impl<'de> TypedPduDecode<'de> for ArdAutoFrameUpdate {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);
        Padding::<1>::read(src);

        Ok(Self {
            enabled: src.read_u16() != 0,
            interval: src.read_u32(),
            x_pos: src.read_u16(),
            y_pos: src.read_u16(),
            width: src.read_u16(),
            height: src.read_u16(),
        })
    }
}

impl TypedPduEncode for ArdAutoFrameUpdate {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        Padding::<1>::write(dst);
        dst.write_u16(u16::from(self.enabled));
        dst.write_u32(self.interval);
        dst.write_u16(self.x_pos);
        dst.write_u16(self.y_pos);
        dst.write_u16(self.width);
        dst.write_u16(self.height);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPdu>::HINT
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}
