use ironvnc_core::{
    BodyFindLength, DecodeBody, Encode as _, EncodeBody, Error, ErrorContext, FindLength as _, GetHint, Hint,
    IntoOwned, ReadCursor, StaticName as _, TypeTag, WriteCursor, cast_int, check_body_fixed_part_size,
    ensure_body_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

use crate::VMRC_MESSAGE_TYPE;
use crate::server_messages::heartbeat::Heartbeat;
use crate::server_messages::{Audio, AudioMixer, SessionClose, VmrcServerCaps};

#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub(super) struct ServerHeaderSubType(pub u8);

impl ServerHeaderSubType {
    pub(super) const CAPS: Self = Self(0);
    pub(super) const AUDIO: Self = Self(3);
    pub(super) const HEARTBEAT: Self = Self(4);
    pub(super) const SESSION_CLOSE: Self = Self(7);
    pub(super) const AUDIO_MIXER: Self = Self(8);
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum VmrcServerMessage<'a> {
    Caps(VmrcServerCaps),
    Audio(Audio<'a>),
    AudioMixer(AudioMixer),
    Heartbeat(Heartbeat),
    SessionClose(SessionClose),
}

impl VmrcServerMessage<'_> {
    fn subtype(&self) -> ServerHeaderSubType {
        match self {
            VmrcServerMessage::Caps(_) => ServerHeaderSubType::CAPS,
            VmrcServerMessage::Audio(_) => ServerHeaderSubType::AUDIO,
            VmrcServerMessage::AudioMixer(_) => ServerHeaderSubType::AUDIO_MIXER,
            VmrcServerMessage::Heartbeat(_) => ServerHeaderSubType::HEARTBEAT,
            VmrcServerMessage::SessionClose(_) => ServerHeaderSubType::SESSION_CLOSE,
        }
    }
}

impl_pdu_borrowing!(VmrcServerMessage, OwnedVmrcServerMessage);

impl TypeTag for VmrcServerMessage<'_> {
    const MESSAGE_TYPE: u8 = VMRC_MESSAGE_TYPE;
}

impl BodyFindLength for VmrcServerMessage<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* header subtype */ + 2 /* length */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);
        let mut src = ReadCursor::new(bytes);

        let _sub_type = src.read_u8();

        let length = usize::from(src.read_u16());
        if length < Self::FIXED_PART_SIZE {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "length",
                reason: "length can't be lower than the `FIXED_PART_SIZE`",
            });
        }

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`length` >= `Self::FIXED_PART_SIZE`, so `length` - 1 can't underflow"
        )]
        Ok(Some(length - 1))
    }
}

#[derive(Debug, Copy, Clone)]
pub enum VmrcServerMessageHint {
    Caps,
    Audio,
    AudioMixer,
    Heartbeat,
    SessionCLose,
}

impl Hint for VmrcServerMessageHint {
    fn as_str(&self) -> &'static str {
        match &self {
            VmrcServerMessageHint::Caps => "ServerCaps",
            VmrcServerMessageHint::Audio => "Audio",
            VmrcServerMessageHint::AudioMixer => "AudioMixer",
            VmrcServerMessageHint::Heartbeat => "Heartbeat",
            VmrcServerMessageHint::SessionCLose => "SessionClose",
        }
    }
}

impl GetHint for VmrcServerMessage<'_> {
    fn hint(&self) -> &'static dyn Hint {
        match &self {
            VmrcServerMessage::Caps(_) => &VmrcServerMessageHint::Caps,
            VmrcServerMessage::Audio(_) => &VmrcServerMessageHint::Audio,
            VmrcServerMessage::AudioMixer(_) => &VmrcServerMessageHint::AudioMixer,
            VmrcServerMessage::Heartbeat(_) => &VmrcServerMessageHint::Heartbeat,
            VmrcServerMessage::SessionClose(_) => &VmrcServerMessageHint::SessionCLose,
        }
    }
}

impl EncodeBody for VmrcServerMessage<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        dst.write_u8(self.subtype().0);

        let length: u16 = cast_int!(self.frame_length(), "length")?;
        dst.write_u16(length);

        match &self {
            VmrcServerMessage::Caps(caps) => caps.encode_cursor(dst)?,
            VmrcServerMessage::Audio(audio) => audio.encode_cursor(dst)?,
            VmrcServerMessage::AudioMixer(audio_mixer) => audio_mixer.encode_cursor(dst)?,
            VmrcServerMessage::Heartbeat(heartbeat) => heartbeat.encode_cursor(dst)?,
            VmrcServerMessage::SessionClose(session_close) => session_close.encode_cursor(dst)?,
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        let message_len = match self {
            VmrcServerMessage::Caps(caps) => caps.frame_length(),
            VmrcServerMessage::Audio(audio) => audio.frame_length(),
            VmrcServerMessage::AudioMixer(audio_mixer) => audio_mixer.frame_length(),
            VmrcServerMessage::Heartbeat(heartbeat) => heartbeat.frame_length(),
            VmrcServerMessage::SessionClose(session_close) => session_close.frame_length(),
        };

        let body_length = message_len.saturating_add(Self::BODY_FIXED_PART_SIZE);
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for VmrcServerMessage<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);
        let subtype = ServerHeaderSubType(src.read_u8());

        let length = usize::from(src.read_u16());
        let message_len = length.checked_sub(Self::FIXED_PART_SIZE).ok_or_else(|| Error::Other {
            context: ErrorContext::new("invalid length").with_reason(format!(
                "given length ({}) can't be lower than the ({})",
                length,
                Self::FIXED_PART_SIZE
            )),
        })?;

        match subtype {
            ServerHeaderSubType::CAPS => Ok(Self::Caps(VmrcServerCaps::decode_cursor(src, message_len)?)),
            ServerHeaderSubType::AUDIO => Ok(Self::Audio(Audio::decode_cursor(src, message_len)?)),
            ServerHeaderSubType::AUDIO_MIXER => Ok(Self::AudioMixer(AudioMixer::decode_cursor(src, message_len)?)),
            ServerHeaderSubType::HEARTBEAT => Ok(Self::Heartbeat(Heartbeat::decode_cursor(src, message_len)?)),
            ServerHeaderSubType::SESSION_CLOSE => {
                Ok(Self::SessionClose(SessionClose::decode_cursor(src, message_len)?))
            }
            _ => Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "subtype",
                reason: "unknown server subtype",
            }),
        }
    }
}

impl IntoOwned for VmrcServerMessage<'_> {
    type Owned = OwnedVmrcServerMessage;

    fn into_owned(self) -> Self::Owned {
        match self {
            VmrcServerMessage::Caps(caps) => VmrcServerMessage::Caps(caps),
            VmrcServerMessage::Audio(audio) => VmrcServerMessage::Audio(audio.into_owned()),
            VmrcServerMessage::AudioMixer(audio) => VmrcServerMessage::AudioMixer(audio),
            VmrcServerMessage::Heartbeat(heartbeat) => VmrcServerMessage::Heartbeat(heartbeat),
            VmrcServerMessage::SessionClose(session_close) => VmrcServerMessage::SessionClose(session_close),
        }
    }
}
