//! Server to Client messages
//!
//! This crate only provides mandatory server message types:
//!
//! - FramebufferUpdate
//! - SetColourMapEntries
//! - Bell
//! - ServerCutText
//!
//! Extensions may be provided by other crates by implementing the `ServerMessage` trait.

use alloc::fmt;
use alloc::vec::Vec;

use crate::cursor::{ReadCursor, WriteCursor};
use crate::encoding::Rectangle;
use crate::padding::Padding;
use crate::pixel_format::PixelFormat;
use crate::{
    Error, IntoOwnedPdu, Pdu, PduDecodeWithContext, PduEncode, PduHint, PduWithContext, TypedPdu, TypedPduEncode,
};

pub trait ServerPdu {}

pub trait ServerPduDecodeWithContext<'de>: Sized + PduWithContext {
    fn decode_body_with_context<'c>(context: Self::Context<'c>, src: &'de [u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_body_cursor_with_context(context, &mut cursor)
    }

    fn decode_body_cursor_with_context<'c>(
        context: Self::Context<'c>,
        src: &mut ReadCursor<'de>,
    ) -> Result<Self, Error>;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ServerPduHint {
    FramebufferUpdate,
    SetColorMapEntries,
    Bell,
    ServerCutText,
}

impl fmt::Debug for ServerPduHint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ServerPduHint::{}", self.as_str())
    }
}

impl PduHint for ServerPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::FramebufferUpdate => "FramebufferUpdate",
            Self::SetColorMapEntries => "SetColorMapEntries",
            Self::Bell => "Bell",
            ServerPduHint::ServerCutText => "ServerCutText",
        }
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MandatoryServerMessageHint;

impl PduHint for MandatoryServerMessageHint {
    fn as_str(&self) -> &'static str {
        "MandatoryServerMessageHint"
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MandatoryServerMessage<'a> {
    FramebufferUpdate(FramebufferUpdate<'a>),
    SetColorMapEntries(()),
    Bell(()),
    ServerCutText(()),
}

// we can replace it with derive macro when all server messages will be implemented
#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for MandatoryServerMessage<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(1)? {
            0 => Ok(MandatoryServerMessage::FramebufferUpdate(FramebufferUpdate::arbitrary(
                u,
            )?)),
            _ => unreachable!(),
        }
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> MandatoryServerMessage<'a> {
    pub fn arbitrary_with_context(
        context: <MandatoryServerMessage as PduWithContext>::Context<'_>,
        u: &mut arbitrary::Unstructured<'a>,
    ) -> arbitrary::Result<Self> {
        match u.choose_index(1)? {
            0 => Ok(MandatoryServerMessage::FramebufferUpdate(
                FramebufferUpdate::arbitrary_with_context(&context.pixel_format, u)?,
            )),
            _ => unreachable!(),
        }
    }
}

impl<'a> ServerPdu for MandatoryServerMessage<'a> {}

pub type OwnedMandatoryServerMessage = MandatoryServerMessage<'static>;

impl IntoOwnedPdu for MandatoryServerMessage<'_> {
    type Owned = OwnedMandatoryServerMessage;

    fn into_owned_pdu(self) -> Self::Owned {
        match self {
            MandatoryServerMessage::FramebufferUpdate(message) => {
                MandatoryServerMessage::FramebufferUpdate(message.into_owned_pdu())
            }
            MandatoryServerMessage::SetColorMapEntries(_) => todo!(),
            MandatoryServerMessage::Bell(_) => todo!(),
            MandatoryServerMessage::ServerCutText(_) => todo!(),
        }
    }
}

impl<'a> Pdu for MandatoryServerMessage<'a> {
    const HINT: &'static dyn PduHint = &MandatoryServerMessageHint;

    const FIXED_PART_SIZE: usize = 1 /* message-type */;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Err(Error::Other {
            reason: "Can not determine MandatoryServerMessage frame length.",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct MandatoryServerMessageContext {
    pub pixel_format: PixelFormat,
}

impl<'a> PduWithContext for MandatoryServerMessage<'a> {
    type Context<'c> = &'c MandatoryServerMessageContext;

    fn find_frame_length(context: Self::Context<'_>, bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        match bytes[0] {
            0 => <FramebufferUpdate as PduWithContext>::find_frame_length(&context.pixel_format, bytes),
            1 => todo!(),
            2 => todo!(),
            3 => todo!(),
            unexpected => Err(Error::UnexpectedMessageType {
                name: Self::HINT.as_str(),
                got: unexpected,
            }),
        }
    }
}

impl<'a> PduEncode for MandatoryServerMessage<'a> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            MandatoryServerMessage::FramebufferUpdate(message) => message.encode_cursor(dst),
            MandatoryServerMessage::SetColorMapEntries(_) => todo!(),
            MandatoryServerMessage::Bell(_) => todo!(),
            MandatoryServerMessage::ServerCutText(_) => todo!(),
        }
    }

    fn hint(&self) -> &'static dyn PduHint {
        match self {
            MandatoryServerMessage::FramebufferUpdate(_) => <FramebufferUpdate as TypedPdu>::HINT,
            MandatoryServerMessage::SetColorMapEntries(_) => todo!(),
            MandatoryServerMessage::Bell(_) => todo!(),
            MandatoryServerMessage::ServerCutText(_) => todo!(),
        }
    }

    fn frame_length(&self) -> usize {
        match self {
            MandatoryServerMessage::FramebufferUpdate(message) => message.frame_length(),
            MandatoryServerMessage::SetColorMapEntries(_) => todo!(),
            MandatoryServerMessage::Bell(_) => todo!(),
            MandatoryServerMessage::ServerCutText(_) => todo!(),
        }
    }
}

impl<'de> PduDecodeWithContext<'de> for MandatoryServerMessage<'de> {
    fn decode_cursor_with_context<'c>(context: Self::Context<'c>, src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        match src.peek_u8() {
            0 => FramebufferUpdate::decode_cursor_with_context(&context.pixel_format, src)
                .map(MandatoryServerMessage::FramebufferUpdate),
            1 => todo!(),
            2 => todo!(),
            3 => todo!(),
            unexpected => {
                return Err(Error::UnexpectedMessageType {
                    name: Self::HINT.as_str(),
                    got: unexpected,
                });
            }
        }
    }
}

/// A framebuffer update consists of a sequence of rectangles of pixel data which
/// the client should put into its framebuffer. It is sent in response to a FramebufferUpdateRequest from the client.
/// Note that there may be an indefinite period between the FramebufferUpdateRequest and the FramebufferUpdate.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#framebufferupdate)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct FramebufferUpdate<'a> {
    pub rectangles: Vec<Rectangle<'a>>,
}

#[cfg(feature = "arbitrary")]
impl<'a> FramebufferUpdate<'a> {
    pub fn arbitrary_with_context(
        pixel_format: &PixelFormat,
        u: &mut arbitrary::Unstructured<'a>,
    ) -> arbitrary::Result<Self> {
        let number_of_rectangles = u.choose_index(1024)?;

        let mut rectangles = Vec::with_capacity(number_of_rectangles);

        for _ in 0..number_of_rectangles {
            rectangles.push(Rectangle::arbitrary_with_context(pixel_format, u)?);
        }

        Ok(Self { rectangles })
    }
}

impl<'a> ServerPdu for FramebufferUpdate<'a> {}

pub type OwnedFramebufferUpdate = FramebufferUpdate<'static>;

impl IntoOwnedPdu for FramebufferUpdate<'_> {
    type Owned = OwnedFramebufferUpdate;

    fn into_owned_pdu(self) -> Self::Owned {
        FramebufferUpdate {
            rectangles: self.rectangles.into_iter().map(|r| r.into_owned()).collect(),
        }
    }
}

impl<'a> TypedPdu for FramebufferUpdate<'a> {
    const HINT: &'static dyn PduHint = &ServerPduHint::FramebufferUpdate;

    const MESSAGE_TYPE: u8 = 0;

    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* number of rectangles */;

    fn find_body_length(_bytes: &[u8]) -> Result<usize, Error> {
        Err(Error::Other {
            reason: "Can not determine FramebufferUpdate frame length.",
        })
    }
}

impl<'a> PduWithContext for FramebufferUpdate<'a> {
    type Context<'c> = &'c PixelFormat;

    fn find_frame_length(context: Self::Context<'_>, bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);

        // message-type
        let _ = src.read_u8();
        // padding
        let _ = src.read_u8();

        let number_of_rectangles = usize::from(src.read_u16());

        let mut len = Self::FIXED_PART_SIZE;

        for _ in 0..number_of_rectangles {
            len += Rectangle::find_length(context, &mut src)?;
        }

        Ok(len)
    }
}

impl<'a> TypedPduEncode for FramebufferUpdate<'a> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);

        dst.write_u16(cast_length!(self.rectangles.len(), "number-of-rectangles")?);

        self.rectangles.iter().try_for_each(|r| r.write(dst))?;

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPdu>::HINT
    }

    fn body_length(&self) -> usize {
        <Self as TypedPdu>::BODY_FIXED_PART_SIZE + self.rectangles.iter().map(|r| r.length()).sum::<usize>()
    }
}

impl<'de> PduDecodeWithContext<'de> for FramebufferUpdate<'de> {
    fn decode_cursor_with_context(context: Self::Context<'_>, src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        let message_type = src.read_u8();

        if message_type != Self::MESSAGE_TYPE {
            return Err(Error::UnexpectedMessageType {
                name: <Self as TypedPdu>::HINT.as_str(),
                got: message_type,
            });
        }

        Self::decode_body_cursor_with_context(context, src)
    }
}

impl<'de> ServerPduDecodeWithContext<'de> for FramebufferUpdate<'de> {
    fn decode_body_cursor_with_context(context: Self::Context<'_>, src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        let number_of_rectangles = usize::from(src.read_u16());
        let mut rectangles = Vec::with_capacity(number_of_rectangles);

        for _ in 0..number_of_rectangles {
            rectangles.push(Rectangle::read(context, src)?);
        }

        Ok(Self { rectangles })
    }
}
