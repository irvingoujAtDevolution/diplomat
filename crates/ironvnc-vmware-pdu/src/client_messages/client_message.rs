use ironvnc_core::{
    BodyFindLength, DecodeBody, Encode as _, EncodeBody, Error, ErrorContext, FindLength as _, GetHint, Hint,
    ReadCursor, StaticName as _, TypeTag, WriteCursor, cast_int, check_body_fixed_part_size,
    ensure_body_fixed_part_size, ensure_size, impl_pdu_pod,
};

use crate::VMRC_MESSAGE_TYPE;
use crate::client_messages::{
    AudioAck, CacheInfo, ClientAcknowledge, ClientCaps, KeyEvent, PointerEvent2, ResolutionRequest,
};

#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
struct ClientHeaderSubType(pub u8);

impl ClientHeaderSubType {
    pub(crate) const KEY_EVENT: Self = Self(0);
    pub(crate) const POINTER_EVENT_2: Self = Self(2);
    pub(crate) const CAPS: Self = Self(3);
    pub(crate) const ACKNOWLEDGE: Self = Self(4);
    pub(crate) const RESOLUTION_REQUEST: Self = Self(5);
    // Plain KEY_EVENT is enough for us. There's no need to use second version (which uses Unicode).
    // pub const KEY_EVENT_2: Self = Self(6);
    pub(crate) const AUDIO_ACKNOWLEDGE: Self = Self(7);
    // This one is defined in FreeVNC, but there isn't message in which it's used.
    // pub const TOPOLOGY_REQUEST: Self = Self(10);
    pub(crate) const UPDATE_CACHE_INFO: Self = Self(11);
    // The message is defined in FreeVNC, but it's not used.
    // pub const SESSION_CLOSE: Self = Self(12);
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum VmrcClientMessage {
    Caps(ClientCaps),
    KeyEvent(KeyEvent),
    AudioAck(AudioAck),
    Acknowledge(ClientAcknowledge),
    CacheInfo(CacheInfo),
    ResolutionRequest(ResolutionRequest),
    PointerEvent2(PointerEvent2),
}

impl VmrcClientMessage {
    fn subtype(&self) -> ClientHeaderSubType {
        match self {
            VmrcClientMessage::Caps(_) => ClientHeaderSubType::CAPS,
            VmrcClientMessage::KeyEvent(_) => ClientHeaderSubType::KEY_EVENT,
            VmrcClientMessage::AudioAck(_) => ClientHeaderSubType::AUDIO_ACKNOWLEDGE,
            VmrcClientMessage::Acknowledge(_) => ClientHeaderSubType::ACKNOWLEDGE,
            VmrcClientMessage::CacheInfo(_) => ClientHeaderSubType::UPDATE_CACHE_INFO,
            VmrcClientMessage::ResolutionRequest(_) => ClientHeaderSubType::RESOLUTION_REQUEST,
            VmrcClientMessage::PointerEvent2(_) => ClientHeaderSubType::POINTER_EVENT_2,
        }
    }
}

impl_pdu_pod!(VmrcClientMessage);

impl TypeTag for VmrcClientMessage {
    const MESSAGE_TYPE: u8 = VMRC_MESSAGE_TYPE;
}

impl BodyFindLength for VmrcClientMessage {
    const BODY_FIXED_PART_SIZE: usize = 1 /* header subtype */ + 2 /* length */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);
        let mut src = ReadCursor::new(bytes);

        let _sub_type = src.read_u8();

        let length = usize::from(src.read_u16());
        if length < Self::FIXED_PART_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("invalid length").with_reason(format!(
                    "given length ({}) can't be lower than the ({})",
                    length,
                    Self::FIXED_PART_SIZE
                )),
            });
        }

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`length` >= `Self::FIXED_PART_SIZE`, so `length` - 1 can't underflow"
        )]
        Ok(Some(length - 1))
    }
}

impl EncodeBody for VmrcClientMessage {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        dst.write_u8(self.subtype().0);
        dst.write_u16(cast_int!(self.frame_length(), "length")?);

        match &self {
            VmrcClientMessage::Caps(caps) => caps.encode_cursor(dst)?,
            VmrcClientMessage::KeyEvent(key_event) => key_event.encode_cursor(dst)?,
            VmrcClientMessage::AudioAck(audio_ack) => audio_ack.encode_cursor(dst)?,
            VmrcClientMessage::Acknowledge(ack) => ack.encode_cursor(dst)?,
            VmrcClientMessage::CacheInfo(cache_info) => cache_info.encode_cursor(dst)?,
            VmrcClientMessage::ResolutionRequest(resolution_request) => resolution_request.encode_cursor(dst)?,
            VmrcClientMessage::PointerEvent2(event) => event.encode_cursor(dst)?,
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        let message_len = match self {
            VmrcClientMessage::Caps(caps) => caps.frame_length(),
            VmrcClientMessage::KeyEvent(key_event) => key_event.frame_length(),
            VmrcClientMessage::AudioAck(audio_ack) => audio_ack.frame_length(),
            VmrcClientMessage::Acknowledge(ack) => ack.frame_length(),
            VmrcClientMessage::CacheInfo(cache_info) => cache_info.frame_length(),
            VmrcClientMessage::ResolutionRequest(resolution_request) => resolution_request.frame_length(),
            VmrcClientMessage::PointerEvent2(event) => event.frame_length(),
        };

        let body_length = message_len.saturating_add(Self::BODY_FIXED_PART_SIZE);
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl<'de> DecodeBody<'de> for VmrcClientMessage {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);
        let subtype = ClientHeaderSubType(src.read_u8());

        let length = usize::from(src.read_u16());
        let message_len = length.checked_sub(Self::FIXED_PART_SIZE).ok_or(Error::InvalidMessage {
            name: Self::NAME,
            field: "length",
            reason: "length can't be lower than the size of the header",
        })?;

        match subtype {
            ClientHeaderSubType::CAPS => Ok(Self::Caps(ClientCaps::decode_cursor(src, message_len)?)),
            ClientHeaderSubType::KEY_EVENT => Ok(Self::KeyEvent(KeyEvent::decode_cursor(src, message_len)?)),
            ClientHeaderSubType::AUDIO_ACKNOWLEDGE => Ok(Self::AudioAck(AudioAck::decode_cursor(src, message_len)?)),
            ClientHeaderSubType::ACKNOWLEDGE => {
                Ok(Self::Acknowledge(ClientAcknowledge::decode_cursor(src, message_len)?))
            }
            ClientHeaderSubType::UPDATE_CACHE_INFO => Ok(Self::CacheInfo(CacheInfo::decode_cursor(src, message_len)?)),
            ClientHeaderSubType::RESOLUTION_REQUEST => Ok(Self::ResolutionRequest(ResolutionRequest::decode_cursor(
                src,
                message_len,
            )?)),
            ClientHeaderSubType::POINTER_EVENT_2 => {
                Ok(Self::PointerEvent2(PointerEvent2::decode_cursor(src, message_len)?))
            }
            _ => Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "subtype",
                reason: "unknown client subtype",
            }),
        }
    }
}

#[derive(Debug, Copy, Clone)]
pub enum VmrcClientMessageHint {
    Caps,
    KeyEvent,
    AudioAck,
    Acknowledge,
    CacheInfo,
    ResolutionRequest,
    PointerEvent2,
}

impl Hint for VmrcClientMessageHint {
    fn as_str(&self) -> &'static str {
        match &self {
            VmrcClientMessageHint::Caps => "ClientCaps",
            VmrcClientMessageHint::KeyEvent => "KeyEvent",
            VmrcClientMessageHint::AudioAck => "AudioAck",
            VmrcClientMessageHint::Acknowledge => "ClientAcknowledge",
            VmrcClientMessageHint::CacheInfo => "CacheInfo",
            VmrcClientMessageHint::ResolutionRequest => "ResolutionRequest",
            VmrcClientMessageHint::PointerEvent2 => "PointerEvent2",
        }
    }
}

impl GetHint for VmrcClientMessage {
    fn hint(&self) -> &'static dyn Hint {
        match &self {
            VmrcClientMessage::Caps(_) => &VmrcClientMessageHint::Caps,
            VmrcClientMessage::KeyEvent(_) => &VmrcClientMessageHint::KeyEvent,
            VmrcClientMessage::AudioAck(_) => &VmrcClientMessageHint::AudioAck,
            VmrcClientMessage::Acknowledge(_) => &VmrcClientMessageHint::Acknowledge,
            VmrcClientMessage::CacheInfo(_) => &VmrcClientMessageHint::CacheInfo,
            VmrcClientMessage::ResolutionRequest(_) => &VmrcClientMessageHint::ResolutionRequest,
            VmrcClientMessage::PointerEvent2(_) => &VmrcClientMessageHint::PointerEvent2,
        }
    }
}
