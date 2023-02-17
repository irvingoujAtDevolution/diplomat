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

use bytes::{Buf as _, BufMut as _, Bytes, BytesMut};
use tap::prelude::*;

use crate::padding::Padding;
use crate::{Error, Message};

pub trait ClientMessage {
    const NAME: &'static str;

    const BODY_FIXED_PART_SIZE: usize;

    const MESSAGE_TYPE: u8;

    fn encode_body(&self, dst: &mut BytesMut) -> Result<(), Error>;

    fn body_length(&self) -> usize;

    fn decode_body(src: &mut Bytes) -> Result<Self, Error>
    where
        Self: Sized;

    fn find_body_length(bytes: &[u8]) -> Result<usize, Error>;
}

impl<T: ClientMessage> Message for T {
    const NAME: &'static str = T::NAME;

    const FIXED_PART_SIZE: usize = 1 /* message-type */ + T::BODY_FIXED_PART_SIZE;

    fn encode(&self, dst: &mut BytesMut) -> Result<(), Error> {
        dst.put_u8(T::MESSAGE_TYPE);

        self.encode_body(dst)
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.body_length()
    }

    fn decode(src: &mut Bytes) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: src);

        let message_type = src.get_u8();

        if message_type != T::MESSAGE_TYPE {
            return Err(Error::UnexpectedMessageType {
                name: Self::NAME,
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

/// Convenience enum wrapping the client to server messages that all servers must support.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum MandatoryClientMessage {
    SetPixelFormat(SetPixelFormat),
    SetEncodings(()),
    FramebufferUpdateRequest(()),
    KeyEvent(()),
    PointerEvent(()),
    ClientCutText(()),
}

impl Message for MandatoryClientMessage {
    const NAME: &'static str = "MandatoryClientMessage";

    const FIXED_PART_SIZE: usize = 1 /* message-type */;

    fn encode(&self, dst: &mut BytesMut) -> Result<(), Error> {
        match self {
            MandatoryClientMessage::SetPixelFormat(message) => message.encode(dst),
            MandatoryClientMessage::SetEncodings(_) => todo!(),
            MandatoryClientMessage::FramebufferUpdateRequest(_) => todo!(),
            MandatoryClientMessage::KeyEvent(_) => todo!(),
            MandatoryClientMessage::PointerEvent(_) => todo!(),
            MandatoryClientMessage::ClientCutText(_) => todo!(),
        }
    }

    fn frame_length(&self) -> usize {
        match self {
            MandatoryClientMessage::SetPixelFormat(message) => message.frame_length(),
            MandatoryClientMessage::SetEncodings(_) => todo!(),
            MandatoryClientMessage::FramebufferUpdateRequest(_) => todo!(),
            MandatoryClientMessage::KeyEvent(_) => todo!(),
            MandatoryClientMessage::PointerEvent(_) => todo!(),
            MandatoryClientMessage::ClientCutText(_) => todo!(),
        }
    }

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
                    name: Self::NAME,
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
                name: Self::NAME,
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

impl ClientMessage for SetPixelFormat {
    const NAME: &'static str = "SetPixelFormat";

    const BODY_FIXED_PART_SIZE: usize = 3 /* padding */ + 16 /* pixel-format */;

    const MESSAGE_TYPE: u8 = 0;

    fn encode_body(&self, dst: &mut BytesMut) -> Result<(), Error> {
        Padding::<3>::write(dst);
        todo!("pixel-format")
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }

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
