//! Client to Server messages
//!
//! This crate only provides mandatory client message types:
//!
//! - SetPixelFormat
//! - SetEncodings
//! - FramebufferUpdateRequest
//! - KeyEvent
//! - PointerEvent
//! - ClientCutText
//!
//! Extensions may be provided in other crates by implementing the `ClientMessage` trait.

use core::fmt;

use crate::cursor::{ReadCursor, WriteCursor};
use crate::padding::Padding;
use crate::pixel_format::PixelFormat;
use crate::{Error, Pdu, PduDecode, PduEncode, PduHint};

pub trait ClientPdu {
    const HINT: &'static dyn PduHint;

    const MESSAGE_TYPE: u8;

    const BODY_FIXED_PART_SIZE: usize;

    fn find_body_length(bytes: &[u8]) -> Result<usize, Error>;
}

impl<T> Pdu for T
where
    T: ClientPdu,
{
    const HINT: &'static dyn PduHint = <Self as ClientPdu>::HINT;

    const FIXED_PART_SIZE: usize = 1 /* message-type */ + <Self as ClientPdu>::BODY_FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);
        let body_length = Self::find_body_length(&bytes[1..])?;
        Ok(1 + body_length)
    }
}

pub trait ClientPduEncode {
    fn encode_body(&self, dst: &mut [u8]) -> Result<(), Error> {
        let mut cursor = WriteCursor::new(dst);
        self.encode_body_cursor(&mut cursor)
    }

    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error>;

    fn hint(&self) -> &'static dyn PduHint;

    fn body_length(&self) -> usize;
}

assert_obj_safe!(ClientPduEncode);

impl<T> PduEncode for T
where
    T: ClientPduEncode + ClientPdu,
{
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(T::MESSAGE_TYPE);
        self.encode_body_cursor(dst)
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as ClientPduEncode>::hint(self)
    }

    fn frame_length(&self) -> usize {
        1 + self.body_length()
    }
}

pub trait ClientPduDecode<'de>: Sized {
    fn decode_body(src: &'de [u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_body_cursor(&mut cursor)
    }

    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>;
}

impl<'de, T> PduDecode<'de> for T
where
    T: ClientPduDecode<'de> + ClientPdu,
{
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let message_type = src.read_u8();

        if message_type != T::MESSAGE_TYPE {
            return Err(Error::UnexpectedMessageType {
                name: Self::HINT.as_str(),
                got: message_type,
            });
        }

        Self::decode_body_cursor(src)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ClientPduHint {
    SetPixelFormat,
    SetEncodings,
    FramebufferUpdateRequest,
    KeyEvent,
    PointerEvent,
    ClientCutText,
}

impl fmt::Debug for ClientPduHint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ClientPduHint::{}", self.as_str())
    }
}

impl PduHint for ClientPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::SetPixelFormat => "SetPixelFormat",
            Self::SetEncodings => "SetEncodings",
            Self::FramebufferUpdateRequest => "FramebufferUpdateRequest",
            Self::KeyEvent => "KeyEvent",
            Self::PointerEvent => "PointerEvent",
            Self::ClientCutText => "ClientCutText",
        }
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MandatoryClientMessageHint;

impl PduHint for MandatoryClientMessageHint {
    fn as_str(&self) -> &'static str {
        "MandatoryClientMessage"
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

/// Convenience enum wrapping the client to server messages that all servers must support.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum MandatoryClientMessage {
    SetPixelFormat(SetPixelFormat),
    SetEncodings(()),             // TODO: SetEncodings
    FramebufferUpdateRequest(()), // TODO: FramebufferUpdateRequest
    KeyEvent(()),                 // TODO: KeyEvent
    PointerEvent(()),             // TODO: PointerEvent
    ClientCutText(()),            // TODO: ClientCutText
}

impl_pdu_pod!(MandatoryClientMessage);

impl Pdu for MandatoryClientMessage {
    const HINT: &'static dyn PduHint = &MandatoryClientMessageHint;

    const FIXED_PART_SIZE: usize = 1 /* message-type */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        match bytes[0] {
            0 => SetPixelFormat::find_frame_length(bytes),
            2 => todo!(),
            3 => todo!(),
            4 => todo!(),
            5 => todo!(),
            6 => todo!(),
            unexpected @ (1 | 7..) => Err(Error::UnexpectedMessageType {
                name: Self::HINT.as_str(),
                got: unexpected,
            }),
        }
    }
}

impl PduEncode for MandatoryClientMessage {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            Self::SetPixelFormat(message) => message.encode_cursor(dst),
            Self::SetEncodings(_) => todo!(),
            Self::FramebufferUpdateRequest(_) => todo!(),
            Self::KeyEvent(_) => todo!(),
            Self::PointerEvent(_) => todo!(),
            Self::ClientCutText(_) => todo!(),
        }
    }

    fn hint(&self) -> &'static dyn PduHint {
        match self {
            Self::SetPixelFormat(_) => <SetPixelFormat as ClientPdu>::HINT,
            Self::SetEncodings(_) => todo!(),
            Self::FramebufferUpdateRequest(_) => todo!(),
            Self::KeyEvent(_) => todo!(),
            Self::PointerEvent(_) => todo!(),
            Self::ClientCutText(_) => todo!(),
        }
    }

    fn frame_length(&self) -> usize {
        match self {
            Self::SetPixelFormat(message) => message.frame_length(),
            Self::SetEncodings(_) => todo!(),
            Self::FramebufferUpdateRequest(_) => todo!(),
            Self::KeyEvent(_) => todo!(),
            Self::PointerEvent(_) => todo!(),
            Self::ClientCutText(_) => todo!(),
        }
    }
}

impl<'de> PduDecode<'de> for MandatoryClientMessage {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: src);

        let message = match src.peek_u8() {
            0 => SetPixelFormat::decode_cursor(src).map(MandatoryClientMessage::SetPixelFormat)?,
            2 => todo!(),
            3 => todo!(),
            4 => todo!(),
            5 => todo!(),
            6 => todo!(),
            unexpected @ (1 | 7..) => {
                return Err(Error::UnexpectedMessageType {
                    name: Self::HINT.as_str(),
                    got: unexpected,
                });
            }
        };

        Ok(message)
    }
}

/// Sets the format in which pixel values should be sent in FramebufferUpdate
/// messages. If the client does not send a SetPixelFormat message then the server
/// sends pixel values in its natural format as specified in the ServerInit message.
///
/// If true-colour-flag is zero (false) then this indicates that a "colour map" is
/// to be used. The server can set any of the entries in the colour map using the
/// SetColourMapEntries message. Immediately after the client
/// has sent this message the colour map is empty, even if entries had previously
/// been set by the server.
///
/// Note that a client must not have an outstanding FramebufferUpdateRequest when
/// it sends SetPixelFormat as it would be impossible to determine if the next
/// FramebufferUpdate is using the new or the previous pixel format.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#741setpixelformat)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SetPixelFormat {
    pub pixel_format: PixelFormat,
}

impl_pdu_pod!(SetPixelFormat);

impl ClientPdu for SetPixelFormat {
    const HINT: &'static dyn PduHint = &ClientPduHint::SetPixelFormat;

    const BODY_FIXED_PART_SIZE: usize = 3 /* padding */ + PixelFormat::SIZE /* pixel-format */;

    const MESSAGE_TYPE: u8 = 0;

    fn find_body_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::BODY_FIXED_PART_SIZE)
    }
}

impl ClientPduEncode for SetPixelFormat {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        Padding::<3>::write(dst);

        self.pixel_format.write(dst);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as ClientPdu>::HINT
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl<'de> ClientPduDecode<'de> for SetPixelFormat {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>
    where
        Self: Sized,
    {
        Padding::<3>::read(src);

        Ok(Self {
            pixel_format: PixelFormat::read(src)?,
        })
    }
}
