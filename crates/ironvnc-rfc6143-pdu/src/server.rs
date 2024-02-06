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

use ironvnc_core::{
    BodyFindLength, BodyFindLengthWithCtx, EncodingId, EncodingSet, Error, FindLength as _, FindLengthWithCtx, GetHint,
    Hint, IntoOwned, NeedsContext, Padding, Pdu, PduDecode, PduDecodeWithContext, PduEncode, PixelFormat, ReadCursor,
    Rectangle, RectangleHeader, ServerPdu, StaticHint, StaticName, TypeTag, TypedPduDecode, TypedPduEncode, VncStr,
    WriteCursor,
};

use crate::clipboard::VncClipboard;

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

impl Hint for ServerPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::FramebufferUpdate => "FramebufferUpdate",
            Self::SetColorMapEntries => "SetColorMapEntries",
            Self::Bell => "Bell",
            Self::ServerCutText => "ServerCutText",
        }
    }
}

// TODO(@CBenoit): consider removing this type
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MandatoryServerMessage<'a> {
    FramebufferUpdate(FramebufferUpdate<'a>),
    SetColorMapEntries(SetColorMapEntries),
    Bell(Bell),
    ServerCutText(ServerCutText<'a>),
}

#[derive(Clone, Copy)]
pub struct MandatoryServerMessageContext<'a> {
    pub pixel_format: PixelFormat,
    pub encoding_set: &'a dyn EncodingSet,
}

#[cfg(feature = "arbitrary")]
impl<'a> ironvnc_core::ArbitraryWithContext<'a> for MandatoryServerMessage<'a> {
    type Context<'ctx> = &'ctx MandatoryServerMessageContext<'ctx>;

    fn arbitrary_with_context<'ctx>(
        u: &mut arbitrary::Unstructured<'a>,
        ctx: Self::Context<'ctx>,
    ) -> arbitrary::Result<Self> {
        use arbitrary::Arbitrary as _;

        match u.choose_index(4)? {
            0 => Ok(MandatoryServerMessage::FramebufferUpdate(
                FramebufferUpdate::arbitrary_with_context(u, ctx)?,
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

impl Pdu for MandatoryServerMessage<'_> {}

impl StaticName for MandatoryServerMessage<'_> {
    const NAME: &'static str = "MandatoryServerMessage";
}

pub type OwnedMandatoryServerMessage = MandatoryServerMessage<'static>;

impl IntoOwned for MandatoryServerMessage<'_> {
    type Owned = OwnedMandatoryServerMessage;

    fn into_owned(self) -> Self::Owned {
        match self {
            MandatoryServerMessage::FramebufferUpdate(message) => {
                MandatoryServerMessage::FramebufferUpdate(message.into_owned())
            }
            MandatoryServerMessage::SetColorMapEntries(message) => MandatoryServerMessage::SetColorMapEntries(message),
            MandatoryServerMessage::Bell(message) => MandatoryServerMessage::Bell(message),
            MandatoryServerMessage::ServerCutText(message) => {
                MandatoryServerMessage::ServerCutText(message.into_owned())
            }
        }
    }
}

impl<'a> ServerPdu for MandatoryServerMessage<'a> {}

impl NeedsContext for MandatoryServerMessage<'_> {
    type Context<'ctx> = &'ctx MandatoryServerMessageContext<'ctx>;
}

impl<'a> FindLengthWithCtx for MandatoryServerMessage<'a> {
    const FIXED_PART_SIZE: usize = 1 /* message-type */;

    fn find_frame_length_with_ctx(bytes: &[u8], ctx: Self::Context<'_>) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        match bytes[0] {
            0 => FramebufferUpdate::find_frame_length_with_ctx(bytes, ctx),
            1 => SetColorMapEntries::find_frame_length(bytes),
            2 => Bell::find_frame_length(bytes),
            3 => ServerCutText::find_frame_length(bytes),
            unexpected => Err(Error::UnexpectedMessageType {
                name: Self::NAME,
                got: unexpected,
            }),
        }
    }
}

impl GetHint for MandatoryServerMessage<'_> {
    fn hint(&self) -> &'static dyn Hint {
        match self {
            MandatoryServerMessage::FramebufferUpdate(_) => FramebufferUpdate::HINT,
            MandatoryServerMessage::SetColorMapEntries(_) => SetColorMapEntries::HINT,
            MandatoryServerMessage::Bell(_) => Bell::HINT,
            MandatoryServerMessage::ServerCutText(_) => ServerCutText::HINT,
        }
    }
}

impl<'a> PduEncode for MandatoryServerMessage<'a> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            MandatoryServerMessage::FramebufferUpdate(message) => message.encode_cursor(dst),
            MandatoryServerMessage::SetColorMapEntries(message) => message.encode_cursor(dst),
            MandatoryServerMessage::Bell(message) => message.encode_cursor(dst),
            MandatoryServerMessage::ServerCutText(message) => message.encode_cursor(dst),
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

impl<'de> PduDecodeWithContext<'de> for MandatoryServerMessage<'de> {
    fn decode_cursor_with_context<'ctx>(src: &mut ReadCursor<'de>, ctx: Self::Context<'ctx>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        match src.peek_u8() {
            0 => FramebufferUpdate::decode_cursor_with_context(src, ctx).map(MandatoryServerMessage::FramebufferUpdate),
            1 => SetColorMapEntries::decode_cursor(src).map(MandatoryServerMessage::SetColorMapEntries),
            2 => Bell::decode_cursor(src).map(MandatoryServerMessage::Bell),
            3 => ServerCutText::decode_cursor(src).map(MandatoryServerMessage::ServerCutText),
            unexpected => Err(Error::UnexpectedMessageType {
                name: Self::NAME,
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
pub struct FramebufferUpdate<'a> {
    pub rectangles: Vec<Rectangle<'a>>,
}

impl Pdu for FramebufferUpdate<'_> {}

pub type OwnedFramebufferUpdate = FramebufferUpdate<'static>;

impl<'a> ServerPdu for FramebufferUpdate<'a> {}

impl IntoOwned for FramebufferUpdate<'_> {
    type Owned = OwnedFramebufferUpdate;

    fn into_owned(self) -> Self::Owned {
        FramebufferUpdate {
            rectangles: self.rectangles.into_iter().map(|r| r.into_owned()).collect(),
        }
    }
}

impl StaticName for FramebufferUpdate<'_> {
    const NAME: &'static str = "FramebufferUpdate";
}

impl StaticHint for FramebufferUpdate<'_> {
    const HINT: &'static dyn Hint = &ServerPduHint::FramebufferUpdate;
}

impl TypeTag for FramebufferUpdate<'_> {
    const MESSAGE_TYPE: u8 = 0;
}

impl NeedsContext for FramebufferUpdate<'_> {
    type Context<'ctx> = &'ctx MandatoryServerMessageContext<'ctx>;
}

impl BodyFindLengthWithCtx for FramebufferUpdate<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* number of rectangles */;

    fn find_body_length_with_ctx(bytes: &[u8], ctx: Self::Context<'_>) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);
        let mut src = ReadCursor::new(bytes);

        Padding::<1>::read(&mut src);

        let number_of_rectangles = usize::from(src.read_u16());

        let mut size_for_all_rectangles = 0;

        for _ in 0..number_of_rectangles {
            let Some(rectangle_size) = Rectangle::find_length(src.remaining(), ctx.encoding_set, &ctx.pixel_format)?
            else {
                return Ok(None);
            };

            size_for_all_rectangles += rectangle_size;

            // Stop parsing after we receive LastRect
            if is_last_rect(rectangle_size, src.remaining()) {
                break;
            }

            src.advance(rectangle_size);
        }

        return Ok(Some(Self::BODY_FIXED_PART_SIZE + size_for_all_rectangles));

        fn is_last_rect(rectangle_size: usize, bytes: &[u8]) -> bool {
            if rectangle_size != RectangleHeader::FIXED_PART_SIZE {
                return false;
            }

            let mut src = ReadCursor::new(bytes);
            // can't fail as we already did the same step in find_length
            let header = RectangleHeader::read(&mut src).unwrap();

            header.encoding_type == EncodingId::LAST_RECT
        }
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

    fn body_length(&self) -> usize {
        let mut len = Self::BODY_FIXED_PART_SIZE;
        for rectangle in self.rectangles.iter() {
            len += rectangle.length();
        }
        len
    }
}

impl<'de> PduDecodeWithContext<'de> for FramebufferUpdate<'de> {
    fn decode_cursor_with_context<'ctx>(src: &mut ReadCursor<'de>, ctx: Self::Context<'ctx>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let message_type = src.read_u8();

        if message_type != Self::MESSAGE_TYPE {
            return Err(Error::UnexpectedMessageType {
                name: Self::NAME,
                got: message_type,
            });
        }

        Padding::<1>::read(src);

        let number_of_rectangles = usize::from(src.read_u16());
        let mut rectangles = Vec::with_capacity(number_of_rectangles);

        for _ in 0..number_of_rectangles {
            let rectangle = Rectangle::read(src, ctx.encoding_set, &ctx.pixel_format)?;

            let is_last_rect = rectangle.header.encoding_type == EncodingId::LAST_RECT;

            rectangles.push(rectangle);

            if is_last_rect {
                // Stop parsing after we receive LastRect
                break;
            }
        }

        Ok(Self { rectangles })
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for FramebufferUpdate<'a> {
    fn arbitrary<'ctx>(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let number_of_rectangles = u.int_in_range(0..=8)?;

        let rectangles = (0..number_of_rectangles)
            .map(|_| u.arbitrary())
            .collect::<Result<_, _>>()?;

        Ok(Self { rectangles })
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> ironvnc_core::ArbitraryWithContext<'a> for FramebufferUpdate<'a> {
    type Context<'ctx> = &'ctx MandatoryServerMessageContext<'ctx>;

    fn arbitrary_with_context<'ctx>(
        u: &mut arbitrary::Unstructured<'a>,
        ctx: Self::Context<'ctx>,
    ) -> arbitrary::Result<Self> {
        let number_of_rectangles = u.int_in_range(0..=8)?;

        let rectangles = (0..number_of_rectangles)
            .map(|_| Rectangle::arbitrary_with_context(u, (ctx.encoding_set, ctx.pixel_format)))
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

impl StaticHint for SetColorMapEntries {
    const HINT: &'static dyn Hint = &ServerPduHint::SetColorMapEntries;
}

impl TypeTag for SetColorMapEntries {
    const MESSAGE_TYPE: u8 = 1;
}

impl BodyFindLength for SetColorMapEntries {
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* first color */ + 2 /* number of colors */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        // 3..5 - skip padding and first color
        let number_of_colors = usize::from(u16::from_be_bytes(bytes[3..5].try_into().unwrap()));

        Ok(Some(Self::BODY_FIXED_PART_SIZE + number_of_colors * Color::SIZE))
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

impl StaticHint for Bell {
    const HINT: &'static dyn Hint = &ServerPduHint::Bell;
}

impl TypeTag for Bell {
    const MESSAGE_TYPE: u8 = 2;
}

impl BodyFindLength for Bell {
    const BODY_FIXED_PART_SIZE: usize = 0;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(0))
    }
}

impl TypedPduEncode for Bell {
    fn encode_body_cursor(&self, _: &mut WriteCursor<'_>) -> Result<(), Error> {
        Ok(())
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
    pub clipboard: VncClipboard<'a>,
}

impl<'a> ServerCutText<'a> {
    pub fn new(text: VncStr<'a>) -> Self {
        Self {
            clipboard: VncClipboard::Text(text),
        }
    }
}

impl_pdu_borrowing!(ServerCutText, OwnedServerCutText);

impl IntoOwned for ServerCutText<'_> {
    type Owned = OwnedServerCutText;

    fn into_owned(self) -> Self::Owned {
        ServerCutText {
            clipboard: self.clipboard.into_owned(),
        }
    }
}

impl ServerPdu for ServerCutText<'_> {}

impl StaticHint for ServerCutText<'_> {
    const HINT: &'static dyn Hint = &ServerPduHint::ServerCutText;
}

impl TypeTag for ServerCutText<'_> {
    const MESSAGE_TYPE: u8 = 3;
}

impl BodyFindLength for ServerCutText<'_> {
    const BODY_FIXED_PART_SIZE: usize = VncClipboard::FIXED_PART_SIZE;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        VncClipboard::find_frame_length(bytes)
    }
}

impl TypedPduEncode for ServerCutText<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.clipboard.encode(dst)?;

        Ok(())
    }

    fn body_length(&self) -> usize {
        self.clipboard.frame_length()
    }
}

impl<'de> TypedPduDecode<'de> for ServerCutText<'de> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(Self {
            clipboard: VncClipboard::decode(src)?,
        })
    }
}
