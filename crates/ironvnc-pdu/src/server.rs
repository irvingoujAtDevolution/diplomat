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
use core::mem::size_of;

use crate::clipboard::VncClipboardBody;
use crate::cursor::{ReadCursor, WriteCursor};
use crate::encoding::{EncodingId, EncodingType, Rectangle};
use crate::padding::Padding;
use crate::pixel_format::PixelFormat;
use crate::string::VncStr;
use crate::{
    Error, ErrorContext, IntoOwnedPdu, Pdu, PduDecode, PduDecodeWithContext, PduEncode, PduHint, PduWithContext,
    TypedPdu, TypedPduDecode, TypedPduEncode,
};

pub trait ServerPdu {}

pub trait ServerPduDecodeWithContext<'de>: Sized + PduWithContext {
    fn decode_body_with_context<'ctx>(src: &'de [u8], context: Self::Context<'ctx>) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_body_cursor_with_context(&mut cursor, context)
    }

    fn decode_body_cursor_with_context<'ctx>(
        src: &mut ReadCursor<'de>,
        context: Self::Context<'ctx>,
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
            Self::ServerCutText => "ServerCutText",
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
pub enum MandatoryServerMessage<'a, E> {
    FramebufferUpdate(FramebufferUpdate<'a, E>),
    SetColorMapEntries(SetColorMapEntries),
    Bell(Bell),
    ServerCutText(ServerCutText<'a>),
}

#[cfg(feature = "arbitrary")]
impl<'a, E> crate::ArbitraryWithContext<'a> for MandatoryServerMessage<'a, E>
where
    E: EncodingType + arbitrary::Arbitrary<'a>,
{
    type Context<'ctx> = &'ctx MandatoryServerMessageContext;

    fn arbitrary_with_context<'ctx>(
        u: &mut arbitrary::Unstructured<'a>,
        context: Self::Context<'ctx>,
    ) -> arbitrary::Result<Self> {
        use arbitrary::Arbitrary as _;

        match u.choose_index(4)? {
            0 => Ok(MandatoryServerMessage::FramebufferUpdate(
                FramebufferUpdate::arbitrary_with_context(u, &context.pixel_format)?,
            )),
            1 => Ok(MandatoryServerMessage::SetColorMapEntries(
                SetColorMapEntries::arbitrary(u)?,
            )),
            2 => Ok(MandatoryServerMessage::Bell(Bell::arbitrary(u)?)),
            3 => Ok(MandatoryServerMessage::ServerCutText(ServerCutText::arbitrary(u)?)),
            _ => unreachable!(),
        }
    }
}

impl<'a, E> ServerPdu for MandatoryServerMessage<'a, E> {}

pub type OwnedMandatoryServerMessage<E> = MandatoryServerMessage<'static, E>;

impl<E> IntoOwnedPdu for MandatoryServerMessage<'_, E>
where
    E: EncodingType + TryFrom<EncodingId, Error = Error> + 'static,
{
    type Owned = OwnedMandatoryServerMessage<E>;

    fn into_owned_pdu(self) -> Self::Owned {
        match self {
            MandatoryServerMessage::FramebufferUpdate(message) => {
                MandatoryServerMessage::FramebufferUpdate(message.into_owned_pdu())
            }
            MandatoryServerMessage::SetColorMapEntries(message) => MandatoryServerMessage::SetColorMapEntries(message),
            MandatoryServerMessage::Bell(message) => MandatoryServerMessage::Bell(message),
            MandatoryServerMessage::ServerCutText(message) => {
                MandatoryServerMessage::ServerCutText(message.into_owned_pdu())
            }
        }
    }
}

impl<'a, E> Pdu for MandatoryServerMessage<'a, E> {
    const HINT: &'static dyn PduHint = &MandatoryServerMessageHint;

    const FIXED_PART_SIZE: usize = 1 /* message-type */;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Err(Error::Other {
            context: ErrorContext::new("Can not determine MandatoryServerMessage frame length."),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct MandatoryServerMessageContext {
    pub pixel_format: PixelFormat,
}

impl<'a, E> PduWithContext for MandatoryServerMessage<'a, E>
where
    E: EncodingType + TryFrom<EncodingId, Error = Error>,
{
    type Context<'ctx> = &'ctx MandatoryServerMessageContext;

    fn find_frame_length(bytes: &[u8], context: Self::Context<'_>) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        match bytes[0] {
            0 => <FramebufferUpdate<E> as PduWithContext>::find_frame_length(bytes, &context.pixel_format), // FIXME(@CBenoit): see FIXME in PduWithContext trait
            1 => SetColorMapEntries::find_frame_length(bytes),
            2 => Bell::find_frame_length(bytes),
            3 => ServerCutText::find_frame_length(bytes),
            unexpected => Err(Error::UnexpectedMessageType {
                name: Self::HINT.as_str(),
                got: unexpected,
            }),
        }
    }
}

impl<'a, E> PduEncode for MandatoryServerMessage<'a, E>
where
    E: EncodingType + TryFrom<EncodingId, Error = Error>,
{
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            MandatoryServerMessage::FramebufferUpdate(message) => message.encode_cursor(dst),
            MandatoryServerMessage::SetColorMapEntries(message) => message.encode_cursor(dst),
            MandatoryServerMessage::Bell(message) => message.encode_cursor(dst),
            MandatoryServerMessage::ServerCutText(message) => message.encode_cursor(dst),
        }
    }

    fn hint(&self) -> &'static dyn PduHint {
        match self {
            MandatoryServerMessage::FramebufferUpdate(_) => <FramebufferUpdate<E> as TypedPdu>::HINT,
            MandatoryServerMessage::SetColorMapEntries(_) => <SetColorMapEntries as TypedPdu>::HINT,
            MandatoryServerMessage::Bell(_) => <Bell as TypedPdu>::HINT,
            MandatoryServerMessage::ServerCutText(_) => <ServerCutText as TypedPdu>::HINT,
        }
    }

    fn frame_length(&self) -> usize {
        match self {
            MandatoryServerMessage::FramebufferUpdate(message) => message.frame_length(),
            MandatoryServerMessage::SetColorMapEntries(message) => message.frame_length(),
            MandatoryServerMessage::Bell(message) => message.frame_length(),
            MandatoryServerMessage::ServerCutText(message) => message.frame_length(),
        }
    }
}

impl<'de, E> PduDecodeWithContext<'de> for MandatoryServerMessage<'de, E>
where
    E: EncodingType + TryFrom<EncodingId, Error = Error>,
{
    fn decode_cursor_with_context<'ctx>(
        src: &mut ReadCursor<'de>,
        context: Self::Context<'ctx>,
    ) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        match src.peek_u8() {
            0 => FramebufferUpdate::decode_cursor_with_context(src, &context.pixel_format)
                .map(MandatoryServerMessage::FramebufferUpdate),
            1 => SetColorMapEntries::decode_cursor(src).map(MandatoryServerMessage::SetColorMapEntries),
            2 => Bell::decode_cursor(src).map(MandatoryServerMessage::Bell),
            3 => ServerCutText::decode_cursor(src).map(MandatoryServerMessage::ServerCutText),
            unexpected => Err(Error::UnexpectedMessageType {
                name: Self::HINT.as_str(),
                got: unexpected,
            }),
        }
    }
}

/// A framebuffer update consists of a sequence of rectangles of pixel data which
/// the client should put into its framebuffer. It is sent in response to a FramebufferUpdateRequest from the client.
/// Note that there may be an indefinite period between the FramebufferUpdateRequest and the FramebufferUpdate.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#framebufferupdate)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FramebufferUpdate<'a, E> {
    pub rectangles: Vec<Rectangle<'a, E>>,
}

impl<'a, E> ServerPdu for FramebufferUpdate<'a, E> {}

pub type OwnedFramebufferUpdate<E> = FramebufferUpdate<'static, E>;

impl<E> IntoOwnedPdu for FramebufferUpdate<'_, E>
where
    E: EncodingType + TryFrom<EncodingId, Error = Error> + 'static,
{
    type Owned = OwnedFramebufferUpdate<E>;

    fn into_owned_pdu(self) -> Self::Owned {
        FramebufferUpdate {
            rectangles: self.rectangles.into_iter().map(|r| r.into_owned()).collect(),
        }
    }
}

impl<'a, E> TypedPdu for FramebufferUpdate<'a, E> {
    const HINT: &'static dyn PduHint = &ServerPduHint::FramebufferUpdate;

    const MESSAGE_TYPE: u8 = 0;

    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* number of rectangles */;

    fn find_body_length(_bytes: &[u8]) -> Result<usize, Error> {
        Err(Error::Other {
            context: ErrorContext::new("Can not determine FramebufferUpdate frame length."),
        })
    }
}

impl<'a, E> PduWithContext for FramebufferUpdate<'a, E>
where
    E: EncodingType + TryFrom<EncodingId, Error = Error>,
{
    type Context<'ctx> = &'ctx PixelFormat;

    fn find_frame_length(bytes: &[u8], context: Self::Context<'_>) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);

        let _message_type = src.read_u8();
        Padding::<1>::read(&mut src);

        let number_of_rectangles = usize::from(src.read_u16());

        let mut size_for_all_rectangles = 0;

        for _ in 0..number_of_rectangles {
            let rectangle_size = Rectangle::<E>::find_length(src.remaining(), context)?;
            size_for_all_rectangles += rectangle_size;
            src.advance(rectangle_size);
        }

        Ok(Self::FIXED_PART_SIZE + size_for_all_rectangles)
    }
}

impl<'a, E> TypedPduEncode for FramebufferUpdate<'a, E>
where
    E: EncodingType + TryFrom<EncodingId, Error = Error>,
{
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
        let mut len = <Self as TypedPdu>::BODY_FIXED_PART_SIZE;
        for rectangle in self.rectangles.iter() {
            len += rectangle.length();
        }
        len
    }
}

impl<'de, E> PduDecodeWithContext<'de> for FramebufferUpdate<'de, E>
where
    E: EncodingType + TryFrom<EncodingId, Error = Error>,
{
    fn decode_cursor_with_context<'ctx>(
        src: &mut ReadCursor<'de>,
        context: Self::Context<'ctx>,
    ) -> Result<Self, Error> {
        let message_type = src.read_u8();

        if message_type != Self::MESSAGE_TYPE {
            return Err(Error::UnexpectedMessageType {
                name: <Self as TypedPdu>::HINT.as_str(),
                got: message_type,
            });
        }

        Self::decode_body_cursor_with_context(src, context)
    }
}

impl<'de, E> ServerPduDecodeWithContext<'de> for FramebufferUpdate<'de, E>
where
    E: EncodingType + TryFrom<EncodingId, Error = Error>,
{
    fn decode_body_cursor_with_context<'ctx>(
        src: &mut ReadCursor<'de>,
        context: Self::Context<'ctx>,
    ) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        let number_of_rectangles = usize::from(src.read_u16());
        let mut rectangles = Vec::with_capacity(number_of_rectangles);

        for _ in 0..number_of_rectangles {
            rectangles.push(Rectangle::read(src, context)?);
        }

        Ok(Self { rectangles })
    }
}

#[cfg(feature = "arbitrary")]
impl<'a, E> arbitrary::Arbitrary<'a> for FramebufferUpdate<'a, E>
where
    E: arbitrary::Arbitrary<'a>,
{
    fn arbitrary<'ctx>(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let number_of_rectangles = u.int_in_range(0..=8)?;

        let rectangles = (0..number_of_rectangles)
            .map(|_| u.arbitrary())
            .collect::<Result<_, _>>()?;

        Ok(Self { rectangles })
    }
}

#[cfg(feature = "arbitrary")]
impl<'a, E> crate::ArbitraryWithContext<'a> for FramebufferUpdate<'a, E>
where
    E: EncodingType + arbitrary::Arbitrary<'a>,
{
    type Context<'ctx> = &'ctx PixelFormat;

    fn arbitrary_with_context<'ctx>(
        u: &mut arbitrary::Unstructured<'a>,
        context: Self::Context<'ctx>,
    ) -> arbitrary::Result<Self> {
        let number_of_rectangles = u.int_in_range(0..=8)?;

        let rectangles = (0..number_of_rectangles)
            .map(|_| Rectangle::arbitrary_with_context(u, context))
            .collect::<Result<_, _>>()?;

        Ok(Self { rectangles })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Color {
    pub red: u16,
    pub green: u16,
    pub blue: u16,
}

impl Color {
    pub const SIZE: usize = size_of::<Self>();

    pub fn write(&self, dst: &mut WriteCursor<'_>) {
        dst.write_u16(self.red);
        dst.write_u16(self.green);
        dst.write_u16(self.blue);
    }

    pub fn read(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_size!(name: "Color", in: src, size: Self::SIZE);

        Ok(Self {
            red: src.read_u16(),
            green: src.read_u16(),
            blue: src.read_u16(),
        })
    }
}

/// When the pixel format uses a "colour map", this message tells the client that
/// the specified pixel values should be mapped to the given RGB intensities.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#setcolourmapentries)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SetColorMapEntries {
    pub first_color: u16,
    pub colors: Vec<Color>,
}

impl ServerPdu for SetColorMapEntries {}

impl_pdu_pod!(SetColorMapEntries);

impl TypedPdu for SetColorMapEntries {
    const HINT: &'static dyn PduHint = &ServerPduHint::SetColorMapEntries;

    const MESSAGE_TYPE: u8 = 1;

    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* first color */ + 2 /* number of colors */;

    fn find_body_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_body_fixed_part_size!(in: bytes);

        // 3..5 - skip padding and first color
        let number_of_colors = usize::from(u16::from_be_bytes(bytes[3..5].try_into().unwrap()));

        Ok(Self::BODY_FIXED_PART_SIZE + number_of_colors * Color::SIZE)
    }
}

impl TypedPduEncode for SetColorMapEntries {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);

        dst.write_u16(self.first_color);
        dst.write_u16(cast_length!(self.colors.len(), "number-of-colors")?);
        self.colors.iter().for_each(|c| c.write(dst));

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPdu>::HINT
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE + self.colors.len() * Color::SIZE
    }
}

impl<'de> TypedPduDecode<'de> for SetColorMapEntries {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        Ok(Self {
            first_color: src.read_u16(),
            colors: {
                let number_of_color = usize::from(src.read_u16());

                ensure_size!(in: src, size: number_of_color * Color::SIZE);

                let mut colors = Vec::with_capacity(number_of_color);
                for _ in 0..number_of_color {
                    colors.push(Color::read(src)?);
                }
                colors
            },
        })
    }
}

//= https://www.rfc-editor.org/rfc/rfc6143#section-7.6.3
//# A Bell message makes an audible signal on the client if it provides one.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Bell;

impl ServerPdu for Bell {}

impl_pdu_pod!(Bell);

impl TypedPdu for Bell {
    const HINT: &'static dyn PduHint = &ServerPduHint::Bell;

    const MESSAGE_TYPE: u8 = 2;

    const BODY_FIXED_PART_SIZE: usize = 0;

    fn find_body_length(_: &[u8]) -> Result<usize, Error> {
        Ok(0)
    }
}

impl TypedPduEncode for Bell {
    fn encode_body_cursor(&self, _: &mut WriteCursor<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPdu>::HINT
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl<'de> TypedPduDecode<'de> for Bell {
    fn decode_body_cursor(_: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(Self)
    }
}

/// The server has new ISO 8859-1 (Latin-1) text in its cut buffer.
/// Ends of lines are represented by the linefeed / newline character (value 10) alone.
/// No carriage-return (value 13) is needed.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#servercuttext)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ServerCutText<'a> {
    data: VncClipboardBody<'a>,
}

impl<'a> ServerCutText<'a> {
    pub fn new(text: VncStr<'a>) -> Self {
        Self {
            data: VncClipboardBody { text },
        }
    }

    pub fn text(&self) -> &VncStr {
        &self.data.text
    }
}

impl ServerPdu for ServerCutText<'_> {}

impl TypedPdu for ServerCutText<'_> {
    const HINT: &'static dyn PduHint = &ServerPduHint::ServerCutText;
    const MESSAGE_TYPE: u8 = 3;
    const BODY_FIXED_PART_SIZE: usize = VncClipboardBody::FIXED_PART_SIZE;

    fn find_body_length(bytes: &[u8]) -> Result<usize, Error> {
        VncClipboardBody::find_frame_length(bytes)
    }
}

impl TypedPduEncode for ServerCutText<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.data.encode(dst)?;

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPdu>::HINT
    }

    fn body_length(&self) -> usize {
        self.data.frame_length()
    }
}

impl<'a, 'de: 'a> TypedPduDecode<'de> for ServerCutText<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(Self {
            data: VncClipboardBody::decode(src)?,
        })
    }
}

impl_pdu_borrowing!(ServerCutText, OwnedServerCutText);

impl IntoOwnedPdu for ServerCutText<'_> {
    type Owned = OwnedServerCutText;

    fn into_owned_pdu(self) -> Self::Owned {
        let VncClipboardBody { text } = self.data;

        ServerCutText::new(text.into_owned())
    }
}
