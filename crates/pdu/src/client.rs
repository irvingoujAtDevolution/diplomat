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

use bytes::{Buf as _, BufMut as _, Bytes, BytesMut};
use tap::prelude::*;

use crate::padding::Padding;
use crate::{Error, PduDecode, PduEncode, PduHint};

pub trait ClientPduEncode {
    fn encode_body(&self, dst: &mut BytesMut) -> Result<(), Error>;

    fn hint(&self) -> &'static dyn PduHint;

    fn body_length(&self) -> usize;
}

impl<T: ClientPduEncode + ClientPduDecode> PduEncode for T {
    fn encode(&self, dst: &mut BytesMut) -> Result<(), Error> {
        dst.put_u8(T::MESSAGE_TYPE);

        self.encode_body(dst)
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as ClientPduEncode>::hint(self)
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.body_length()
    }
}

pub trait ClientPduDecode {
    const HINT: &'static dyn PduHint;

    const MESSAGE_TYPE: u8;

    const BODY_FIXED_PART_SIZE: usize;

    fn decode_body(src: &mut Bytes) -> Result<Self, Error>
    where
        Self: Sized;

    fn find_body_length(bytes: &[u8]) -> Result<usize, Error>;
}

impl<T: ClientPduDecode> PduDecode for T {
    const HINT: &'static dyn PduHint = <Self as ClientPduDecode>::HINT;

    const FIXED_PART_SIZE: usize = 1 /* message-type */ + <Self as ClientPduDecode>::BODY_FIXED_PART_SIZE;

    fn decode(src: &mut Bytes) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: src);

        let message_type = src.get_u8();

        if message_type != T::MESSAGE_TYPE {
            return Err(Error::UnexpectedMessageType {
                name: Self::HINT.as_str(),
                got: message_type,
            });
        }

        Self::decode_body(src)
    }

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);
        let body_length = Self::find_body_length(&bytes[1..])?;
        Ok(Self::FIXED_PART_SIZE + body_length)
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

impl PduEncode for MandatoryClientMessage {
    fn encode(&self, dst: &mut BytesMut) -> Result<(), Error> {
        match self {
            Self::SetPixelFormat(message) => message.encode(dst),
            Self::SetEncodings(_) => todo!(),
            Self::FramebufferUpdateRequest(_) => todo!(),
            Self::KeyEvent(_) => todo!(),
            Self::PointerEvent(_) => todo!(),
            Self::ClientCutText(_) => todo!(),
        }
    }

    fn hint(&self) -> &'static dyn PduHint {
        match self {
            Self::SetPixelFormat(_) => <SetPixelFormat as PduDecode>::HINT,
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

impl PduDecode for MandatoryClientMessage {
    const HINT: &'static dyn PduHint = &MandatoryClientMessageHint;

    const FIXED_PART_SIZE: usize = 1 /* message-type */;

    fn decode(buf: &mut Bytes) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: buf);

        let message = match buf[0] {
            0 => SetPixelFormat::decode(buf)?.pipe(MandatoryClientMessage::SetPixelFormat),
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
    pub pixel_format: (),
}

impl ClientPduEncode for SetPixelFormat {
    fn encode_body(&self, dst: &mut BytesMut) -> Result<(), Error> {
        Padding::<3>::write(dst);
        todo!("pixel-format")
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as ClientPduDecode>::HINT
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl ClientPduDecode for SetPixelFormat {
    const HINT: &'static dyn PduHint = &ClientPduHint::SetPixelFormat;

    const BODY_FIXED_PART_SIZE: usize = 3 /* padding */ + 16 /* pixel-format */;

    const MESSAGE_TYPE: u8 = 0;

    fn decode_body(src: &mut Bytes) -> Result<Self, Error>
    where
        Self: Sized,
    {
        Padding::<3>::read(src);
        todo!("pixel-format")
    }

    fn find_body_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::BODY_FIXED_PART_SIZE)
    }
}
