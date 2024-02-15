use ironvnc_core::{
    ensure_body_fixed_part_size, ensure_fixed_part_size, impl_pdu_pod, BodyFindLength, ClientPdu, Decode, DecodeBody,
    Encode, EncodeBody, Error, FindLength, Hint, Padding, ReadCursor, StaticHint, TypeTag, WriteCursor,
};
use ironvnc_rfc6143_pdu::client::PointerEvent;

const APPLE_KEYBOARD_TYPE: u16 = 42;
const POINTER_PADDING_BYTES: usize = 5;
const KEY_PADDING_BYTES: usize = 1;

#[derive(Debug, Copy, Clone)]
pub enum ArdInputEventHint {
    ArdEncryptedInputEvent,
    ArdKeyEvent,
    ArdPointerEvent,
}

impl Hint for ArdInputEventHint {
    fn as_str(&self) -> &'static str {
        match self {
            ArdInputEventHint::ArdEncryptedInputEvent => "ArdEncryptedInputEvent",
            ArdInputEventHint::ArdKeyEvent => "ArdKeyEvent",
            ArdInputEventHint::ArdPointerEvent => "ArdPointerEvent",
        }
    }
}

/// ARD-specific message for input events(keyboard, mouse button and movement).
///
/// This message is not documented anywhere and has been [reversed in FreeVNC][source].
///
/// [Source]: https://github.com/Devolutions/freevnc/blob/812f399f016d9d8b45c4059633a066b105ca9423/include/freevnc/ard.h#L206-L212
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdEncryptedInputEvent {
    pub encrypted_data: [u8; 16],
}

impl_pdu_pod!(ArdEncryptedInputEvent);

impl ClientPdu for ArdEncryptedInputEvent {}

impl TypeTag for ArdEncryptedInputEvent {
    const MESSAGE_TYPE: u8 = 16;
}

impl StaticHint for ArdEncryptedInputEvent {
    const HINT: &'static dyn Hint = &ArdInputEventHint::ArdEncryptedInputEvent;
}

impl BodyFindLength for ArdEncryptedInputEvent {
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 16 /* encrypted data */;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl EncodeBody for ArdEncryptedInputEvent {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        Padding::<1>::write(dst);
        dst.write_slice(&self.encrypted_data[..]);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl<'de> DecodeBody<'de> for ArdEncryptedInputEvent {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        Ok(Self {
            encrypted_data: src.read_array::<16>(),
        })
    }
}

// Extracted from this function: https://github.com/Devolutions/freevnc/blob/812f399f016d9d8b45c4059633a066b105ca9423/libfreevnc/vnc.c#L1928-L1946.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdKeyEvent {
    pub is_down: bool,
    pub key: u32,
    pub apple_key: u16,
    pub time_interval: u32,
}

impl ArdKeyEvent {
    const FIRST_MARKER: u8 = 0xFF;
    const SECOND_MARKER: u8 = 0;
}

impl StaticHint for ArdKeyEvent {
    const HINT: &'static dyn Hint = &ArdInputEventHint::ArdKeyEvent;
}

impl_pdu_pod!(ArdKeyEvent);

impl FindLength for ArdKeyEvent {
    const FIXED_PART_SIZE: usize = 1 /* first marker */ + 1 /* down-flag */ + 4 /* keycode */ +
        4 /* time interval */ + KEY_PADDING_BYTES + 1 /* second marker */ +
        2 /* apple keyboard type*/ +  2 /* apple keycode */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for ArdKeyEvent {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u8(Self::FIRST_MARKER);

        dst.write_u8(u8::from(self.is_down));
        dst.write_u32(self.key);

        dst.write_u32(self.time_interval);

        Padding::<KEY_PADDING_BYTES>::write(dst);

        dst.write_u8(Self::SECOND_MARKER);

        dst.write_u16(APPLE_KEYBOARD_TYPE);
        dst.write_u16(self.apple_key);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> Decode<'de> for ArdKeyEvent {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let first_marker = src.read_u8();
        if first_marker != Self::FIRST_MARKER {
            return Err(Error::InvalidMessage {
                name: "ArdKeyEvent",
                field: "first marker",
                reason: "unexpected first marker of the message",
            });
        }

        let down_flag = src.read_u8() != 0;
        let keycode = src.read_u32();

        let time_interval = src.read_u32();

        Padding::<KEY_PADDING_BYTES>::read(src);

        let second_marker = src.read_u8();
        if second_marker != Self::SECOND_MARKER {
            return Err(Error::InvalidMessage {
                name: "ArdKeyEvent",
                field: "second marker",
                reason: "unexpected second marker of the message",
            });
        }

        let apple_keyboard_type = src.read_u16();
        if apple_keyboard_type != APPLE_KEYBOARD_TYPE {
            return Err(Error::InvalidMessage {
                name: "ArdKeyEvent",
                field: "apple keyboard type",
                reason: "invalid apple keyboard type",
            });
        }

        let apple_keycode = src.read_u16();

        Ok(Self {
            is_down: down_flag,
            key: keycode,
            apple_key: apple_keycode,
            time_interval,
        })
    }
}

// Extracted from this function: https://github.com/Devolutions/freevnc/blob/812f399f016d9d8b45c4059633a066b105ca9423/libfreevnc/vnc.c#L1948-L1965.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdPointerEvent {
    pub pointer: PointerEvent,
    pub time_interval: u32,
}

impl ArdPointerEvent {
    const FIRST_MARKER: u8 = 0;
    const SECOND_MARKER: u8 = 0xFF;
}

impl StaticHint for ArdPointerEvent {
    const HINT: &'static dyn Hint = &ArdInputEventHint::ArdPointerEvent;
}

impl_pdu_pod!(ArdPointerEvent);

impl FindLength for ArdPointerEvent {
    const FIXED_PART_SIZE: usize = 1 /* first marker */ + POINTER_PADDING_BYTES +
        4 /* time interval */ + 1 /* second marker */ +
        PointerEvent::BODY_FIXED_PART_SIZE;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for ArdPointerEvent {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u8(Self::FIRST_MARKER);

        Padding::<POINTER_PADDING_BYTES>::write(dst);

        dst.write_u32(self.time_interval);

        dst.write_u8(Self::SECOND_MARKER);

        self.pointer.encode_body_cursor(dst)?;

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> Decode<'de> for ArdPointerEvent {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let first_marker = src.read_u8();
        if first_marker != Self::FIRST_MARKER {
            return Err(Error::InvalidMessage {
                name: "ArdPointerEvent",
                field: "first marker",
                reason: "unexpected first marker of the message",
            });
        }

        Padding::<POINTER_PADDING_BYTES>::read(src);

        let time_interval = src.read_u32();

        let marker = src.read_u8();
        if marker != Self::SECOND_MARKER {
            return Err(Error::InvalidMessage {
                name: "ArdPointerEvent",
                field: "marker",
                reason: "invalid packet marker",
            });
        }

        let pointer = PointerEvent::decode_body_cursor(src)?;

        Ok(Self { time_interval, pointer })
    }
}
