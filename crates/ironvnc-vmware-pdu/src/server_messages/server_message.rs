use ironvnc_core::{
    cast_int, cast_length, check_body_fixed_part_size, ensure_body_fixed_part_size, ensure_size, impl_pdu_pod,
    BodyFindLength, DecodeBody, Encode, EncodeBody, Error, ErrorContext, FindLength, GetHint, Hint, ReadCursor,
    StaticName, TypeTag, WriteCursor,
};

use crate::server_messages::ServerCaps;
use crate::VMRC_MESSAGE_TYPE;

#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub(super) struct ServerHeaderSubType(pub u8);

impl ServerHeaderSubType {
    pub const CAPS: Self = Self(0);
    pub const AUDIO: Self = Self(3);
    pub const HEARTBEAT: Self = Self(4);
    pub const SESSION_CLOSE: Self = Self(7);
    pub const AUDIO_MIXER: Self = Self(8);
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum VmrcServerMessage {
    Caps(ServerCaps),
}

impl VmrcServerMessage {
    fn subtype(&self) -> ServerHeaderSubType {
        match self {
            VmrcServerMessage::Caps(_) => ServerHeaderSubType::CAPS,
        }
    }
}

impl_pdu_pod!(VmrcServerMessage);

impl TypeTag for VmrcServerMessage {
    const MESSAGE_TYPE: u8 = VMRC_MESSAGE_TYPE;
}

impl BodyFindLength for VmrcServerMessage {
    const BODY_FIXED_PART_SIZE: usize = 1 /* header subtype */ + 2 /* length */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);
        let mut src = ReadCursor::new(bytes);

        let _sub_type = src.read_u8();

        let length: usize = cast_length!(src.read_u16(), "length")?;
        if length < Self::FIXED_PART_SIZE {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "length",
                reason: "length can't be lower than the `FIXED_PART_SIZE`",
            });
        }

        Ok(Some(length - 1))
    }
}

#[derive(Debug, Copy, Clone)]
pub enum VmrcServerMessageHint {
    Caps,
}

impl Hint for VmrcServerMessageHint {
    fn as_str(&self) -> &'static str {
        match &self {
            VmrcServerMessageHint::Caps => "ServerCaps",
        }
    }
}

impl GetHint for VmrcServerMessage {
    fn hint(&self) -> &'static dyn Hint {
        match &self {
            VmrcServerMessage::Caps(_) => &VmrcServerMessageHint::Caps,
        }
    }
}

impl EncodeBody for VmrcServerMessage {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        dst.write_u8(self.subtype().0);

        let length: u16 = cast_int!(self.frame_length(), "length")?;
        dst.write_u16(length);

        match &self {
            VmrcServerMessage::Caps(caps) => caps.encode_cursor(dst)?,
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        let message_len = match self {
            VmrcServerMessage::Caps(caps) => caps.frame_length(),
        };
        message_len + Self::BODY_FIXED_PART_SIZE
    }
}

impl<'de> DecodeBody<'de> for VmrcServerMessage {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);
        let subtype = ServerHeaderSubType(src.read_u8());

        let length: usize = cast_length!(src.read_u16(), "length")?;
        if length < Self::FIXED_PART_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("invalid length").with_reason(format!(
                    "given length ({}) can't be lower than the ({})",
                    length,
                    Self::FIXED_PART_SIZE
                )),
            });
        }

        let message_len = length - Self::FIXED_PART_SIZE;

        match subtype {
            ServerHeaderSubType::CAPS => Ok(Self::Caps(ServerCaps::decode_cursor(src, message_len)?)),
            _ => Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "subtype",
                reason: "unknown server subtype",
            }),
        }
    }
}
