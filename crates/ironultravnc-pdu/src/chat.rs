use ironvnc_core::{
    BodyFindLength, DecodeBody, EncodeBody, Error, GetHint, Hint, IntoOwned, Padding, ReadCursor, StaticName as _,
    TypeTag, VncStr, WriteCursor, cast_length, check_body_fixed_part_size, encode_string, ensure_body_fixed_part_size,
    ensure_size, impl_pdu_borrowing,
};

const CHAT_OPEN: usize = 0xFFFFFFFF;
const CHAT_CLOSE: usize = 0xFFFFFFFE;
const CHAT_FINISH: usize = 0xFFFFFFFD;

const CHAT_TEXT_MAX_SIZE: usize = 4096;

#[derive(Debug)]
pub enum UltraChatHint {
    Text,
    Command,
}

impl Hint for UltraChatHint {
    fn as_str(&self) -> &'static str {
        match &self {
            UltraChatHint::Command => "Command",
            UltraChatHint::Text => "Text",
        }
    }
}

/// [UltraVNC chat message][Source]. This is a bidirectional message.
///
/// [Source]: https://github.com/ultravnc/UltraVNC/blob/2efe98e909cce5139cd72b44a715f516c2dbbb4e/rfb/rfbproto.h#L1199-L1205
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum UltraChatMessage<'a> {
    /// Represent a message sent by a peer.
    Text(VncStr<'a>),
    /// A peer sent a chat control command.
    Command(UltraChatCommand),
}

impl TypeTag for UltraChatMessage<'_> {
    const MESSAGE_TYPE: u8 = 11;
}

impl GetHint for UltraChatMessage<'_> {
    fn hint(&self) -> &'static dyn Hint {
        match &self {
            UltraChatMessage::Text(_) => &UltraChatHint::Text,
            UltraChatMessage::Command(_) => &UltraChatHint::Command,
        }
    }
}

impl_pdu_borrowing!(UltraChatMessage, OwnedUltraChatMessage);

impl BodyFindLength for UltraChatMessage<'_> {
    const BODY_FIXED_PART_SIZE: usize = 3 /* padding */ + 4 /* data length */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);

        Padding::<3>::read(&mut src);
        let length: usize = cast_length!(src.read_u32(), "length")?;

        let text_length = if UltraChatCommand::try_from(length).is_ok() {
            0
        } else {
            length
        };

        let body_length = Self::BODY_FIXED_PART_SIZE
            .checked_add(text_length)
            .ok_or(Error::FieldTooBig {
                name: Self::NAME,
                field: "body_length",
            })?;

        Ok(Some(body_length))
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for UltraChatMessage<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<3>::read(src);
        let length: usize = cast_length!(src.read_u32(), "length")?;

        match UltraChatCommand::try_from(length) {
            Ok(command) => Ok(UltraChatMessage::Command(command)),
            Err(_) if length <= CHAT_TEXT_MAX_SIZE => {
                ensure_size!(in: src, size: length);
                let text = VncStr::from_slice(src.read_slice(length));
                Ok(UltraChatMessage::Text(text))
            }
            Err(err) => Err(err),
        }
    }
}

impl EncodeBody for UltraChatMessage<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<3>::write(dst);

        match &self {
            UltraChatMessage::Text(text) => {
                encode_string!(dst, text, "text");
            }
            UltraChatMessage::Command(command) => {
                dst.write_u32(cast_length!(Into::<usize>::into(*command), "length")?);
            }
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        let text_length = match &self {
            UltraChatMessage::Text(text) => text.len(),
            UltraChatMessage::Command(_) => 0,
        };

        let body_length = Self::BODY_FIXED_PART_SIZE.saturating_add(text_length);
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl IntoOwned for UltraChatMessage<'_> {
    type Owned = OwnedUltraChatMessage;

    fn into_owned(self) -> Self::Owned {
        match self {
            UltraChatMessage::Text(text) => UltraChatMessage::Text(text.into_owned()),
            UltraChatMessage::Command(command) => UltraChatMessage::Command(command),
        }
    }
}

/// UltraVNC chat control commands.
#[derive(Debug, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum UltraChatCommand {
    /// Peer wants to open the chat session.
    /// When sent by server, the client needs to send `UltraChatCommand::Open` to open chat on the server side.
    Open,
    /// Peer wants to close chat session.
    Close,
    /// The same as `Close`.
    Finish,
}

impl TryFrom<usize> for UltraChatCommand {
    type Error = Error;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            CHAT_OPEN => Ok(UltraChatCommand::Open),
            CHAT_CLOSE => Ok(UltraChatCommand::Close),
            CHAT_FINISH => Ok(UltraChatCommand::Finish),
            _ => Err(Error::InvalidMessage {
                name: "UltraChatCommand",
                field: "chat command",
                reason: "unknown chat command",
            }),
        }
    }
}

impl From<UltraChatCommand> for usize {
    fn from(value: UltraChatCommand) -> Self {
        match value {
            UltraChatCommand::Open => CHAT_OPEN,
            UltraChatCommand::Close => CHAT_CLOSE,
            UltraChatCommand::Finish => CHAT_FINISH,
        }
    }
}
