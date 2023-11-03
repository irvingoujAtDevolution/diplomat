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

use alloc::vec::Vec;
use core::fmt;

use bitflags::bitflags;

use crate::clipboard::VncClipboardBody;
use crate::cursor::{ReadCursor, WriteCursor};
use crate::encoding::EncodingId;
use crate::padding::Padding;
use crate::pixel_format::PixelFormat;
use crate::string::VncStr;
use crate::{Error, IntoOwnedPdu, Pdu, PduDecode, PduEncode, PduHint, TypedPdu, TypedPduDecode, TypedPduEncode};

pub trait ClientPdu {}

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
pub enum MandatoryClientMessage<'a> {
    SetPixelFormat(SetPixelFormat),
    SetEncodings(SetEncodings),
    FramebufferUpdateRequest(FramebufferUpdateRequest),
    KeyEvent(KeyEvent),
    PointerEvent(PointerEvent),
    ClientCutText(ClientCutText<'a>),
}

impl ClientPdu for MandatoryClientMessage<'_> {}

impl Pdu for MandatoryClientMessage<'_> {
    const HINT: &'static dyn PduHint = &MandatoryClientMessageHint;

    const FIXED_PART_SIZE: usize = 1 /* message-type */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        match bytes[0] {
            0 => SetPixelFormat::find_frame_length(bytes),
            2 => SetEncodings::find_frame_length(bytes),
            3 => FramebufferUpdateRequest::find_frame_length(bytes),
            4 => KeyEvent::find_frame_length(bytes),
            5 => PointerEvent::find_frame_length(bytes),
            6 => ClientCutText::find_frame_length(bytes),
            unexpected @ (1 | 7..) => Err(Error::UnexpectedMessageType {
                name: Self::HINT.as_str(),
                got: unexpected,
            }),
        }
    }
}

impl PduEncode for MandatoryClientMessage<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            Self::SetPixelFormat(message) => message.encode_cursor(dst),
            Self::SetEncodings(message) => message.encode_cursor(dst),
            Self::FramebufferUpdateRequest(message) => message.encode_cursor(dst),
            Self::KeyEvent(message) => message.encode_cursor(dst),
            Self::PointerEvent(message) => message.encode_cursor(dst),
            Self::ClientCutText(message) => message.encode_cursor(dst),
        }
    }

    fn hint(&self) -> &'static dyn PduHint {
        match self {
            Self::SetPixelFormat(_) => <SetPixelFormat as TypedPdu>::HINT,
            Self::SetEncodings(_) => <SetEncodings as TypedPdu>::HINT,
            Self::FramebufferUpdateRequest(_) => <FramebufferUpdateRequest as TypedPdu>::HINT,
            Self::KeyEvent(_) => <KeyEvent as TypedPdu>::HINT,
            Self::PointerEvent(_) => <PointerEvent as TypedPdu>::HINT,
            Self::ClientCutText(_) => <ClientCutText as TypedPdu>::HINT,
        }
    }

    fn frame_length(&self) -> usize {
        match self {
            Self::SetPixelFormat(message) => message.frame_length(),
            Self::SetEncodings(message) => message.frame_length(),
            Self::FramebufferUpdateRequest(message) => message.frame_length(),
            Self::KeyEvent(message) => message.frame_length(),
            Self::PointerEvent(message) => message.frame_length(),
            Self::ClientCutText(message) => message.frame_length(),
        }
    }
}

impl<'a, 'de: 'a> PduDecode<'de> for MandatoryClientMessage<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: src);

        let message = match src.peek_u8() {
            0 => SetPixelFormat::decode_cursor(src).map(MandatoryClientMessage::SetPixelFormat)?,
            2 => SetEncodings::decode_cursor(src).map(MandatoryClientMessage::SetEncodings)?,
            3 => FramebufferUpdateRequest::decode_cursor(src).map(MandatoryClientMessage::FramebufferUpdateRequest)?,
            4 => KeyEvent::decode_cursor(src).map(MandatoryClientMessage::KeyEvent)?,
            5 => PointerEvent::decode_cursor(src).map(MandatoryClientMessage::PointerEvent)?,
            6 => ClientCutText::decode_cursor(src).map(MandatoryClientMessage::ClientCutText)?,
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

impl_pdu_borrowing!(MandatoryClientMessage, OwnedMandatoryClientMessage);

impl IntoOwnedPdu for MandatoryClientMessage<'_> {
    type Owned = OwnedMandatoryClientMessage;

    fn into_owned_pdu(self) -> Self::Owned {
        match self {
            MandatoryClientMessage::SetPixelFormat(message) => OwnedMandatoryClientMessage::SetPixelFormat(message),
            MandatoryClientMessage::SetEncodings(message) => OwnedMandatoryClientMessage::SetEncodings(message),
            MandatoryClientMessage::FramebufferUpdateRequest(message) => {
                OwnedMandatoryClientMessage::FramebufferUpdateRequest(message)
            }
            MandatoryClientMessage::KeyEvent(message) => OwnedMandatoryClientMessage::KeyEvent(message),
            MandatoryClientMessage::PointerEvent(message) => OwnedMandatoryClientMessage::PointerEvent(message),
            MandatoryClientMessage::ClientCutText(message) => {
                OwnedMandatoryClientMessage::ClientCutText(message.into_owned_pdu())
            }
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
    pub pixel_format: PixelFormat,
}

impl ClientPdu for SetPixelFormat {}

impl_pdu_pod!(SetPixelFormat);

impl TypedPdu for SetPixelFormat {
    const HINT: &'static dyn PduHint = &ClientPduHint::SetPixelFormat;

    const MESSAGE_TYPE: u8 = 0;

    const BODY_FIXED_PART_SIZE: usize = 3 /* padding */ + PixelFormat::SIZE /* pixel-format */;

    fn find_body_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::BODY_FIXED_PART_SIZE)
    }
}

impl TypedPduEncode for SetPixelFormat {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        Padding::<3>::write(dst);

        self.pixel_format.write(dst);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPdu>::HINT
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl<'de> TypedPduDecode<'de> for SetPixelFormat {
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

/// Sets the encoding types in which pixel data can be sent by the server.
/// The order of the encoding types given in this message is a hint by the client as to its preference
/// (the first encoding specified being most preferred). The server may or may not choose to make use of this hint.
/// Pixel data may always be sent in raw encoding even if not specified explicitly here.
///
/// In addition to genuine encodings, a client can request "pseudo-encodings" to declare to the server
/// that it supports certain extensions to the protocol. A server which does not support the extension
/// will simply ignore the pseudo-encoding. Note that this means the client must assume that the server
/// does not support the extension until it gets some extension-specific confirmation from the server.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#setencodings)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SetEncodings {
    pub encodings: Vec<EncodingId>,
}

impl ClientPdu for SetEncodings {}

impl_pdu_pod!(SetEncodings);

impl TypedPdu for SetEncodings {
    const HINT: &'static dyn PduHint = &ClientPduHint::SetEncodings;

    const MESSAGE_TYPE: u8 = 2;

    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* number of encodings */;

    fn find_body_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_body_fixed_part_size!(in: bytes);

        // 1..3 - skip 1 padding byte
        let number_of_encodings = usize::from(u16::from_be_bytes(bytes[1..3].try_into().unwrap()));

        Ok(Self::BODY_FIXED_PART_SIZE + number_of_encodings * EncodingId::S32_LENGTH)
    }
}

impl TypedPduEncode for SetEncodings {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);

        dst.write_u16(cast_length!(self.encodings.len(), "number-of-encodings")?);

        for encoding in self.encodings.iter() {
            dst.write_i32(i32::from(encoding));
        }

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPdu>::HINT
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE + self.encodings.len() * EncodingId::S32_LENGTH
    }
}

impl<'de> TypedPduDecode<'de> for SetEncodings {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        let number_of_encodings = usize::from(src.read_u16());

        ensure_size!(in: src, size: number_of_encodings * EncodingId::S32_LENGTH);

        let encodings = (0..number_of_encodings)
            .map(|_| EncodingId::from(src.read_i32()))
            .collect();

        Ok(Self { encodings })
    }
}

/// Notifies the server that the client is interested in the area of the framebuffer specified
/// by x-position, y-position, width and height. The server usually responds to a FramebufferUpdateRequest
/// by sending a FramebufferUpdate.
///
/// The server assumes that the client keeps a copy of all parts of the framebuffer in which it is interested.
/// This means that normally the server only needs to send incremental updates to the client.
///
/// However, if for some reason the client has lost the contents of a particular area which it needs, then
/// the client sends a FramebufferUpdateRequest with incremental set to zero (false). This requests that
/// the server send the entire contents of the specified area as soon as possible. The area will not be updated
/// using the CopyRect encoding.
///
/// If the client has not lost any contents of the area in which it is interested, then it sends
/// a FramebufferUpdateRequest with incremental set to non-zero (true).
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#framebufferupdaterequest)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct FramebufferUpdateRequest {
    pub incremental: bool,
    pub x_position: u16,
    pub y_position: u16,
    pub width: u16,
    pub height: u16,
}

impl ClientPdu for FramebufferUpdateRequest {}

impl_pdu_pod!(FramebufferUpdateRequest);

impl TypedPdu for FramebufferUpdateRequest {
    const HINT: &'static dyn PduHint = &ClientPduHint::FramebufferUpdateRequest;

    const MESSAGE_TYPE: u8 = 3;

    const BODY_FIXED_PART_SIZE: usize = 1 /* incremental */ + 2 /* x-position */ + 2 /* y-position */ + 2 /* width */ + 2 /* height */;

    fn find_body_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::BODY_FIXED_PART_SIZE)
    }
}

impl TypedPduEncode for FramebufferUpdateRequest {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(self.incremental as u8);
        dst.write_u16(self.x_position);
        dst.write_u16(self.y_position);
        dst.write_u16(self.width);
        dst.write_u16(self.height);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPdu>::HINT
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl<'de> TypedPduDecode<'de> for FramebufferUpdateRequest {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Ok(Self {
            incremental: src.read_u8() != 0,
            x_position: src.read_u16(),
            y_position: src.read_u16(),
            width: src.read_u16(),
            height: src.read_u16(),
        })
    }
}

/// A key press or release. Down-flag is non-zero (true) if the key is now pressed, zero (false) if it is now released.
/// The key itself is specified using the "keysym" values defined by the X Window System.
///
/// Auto repeating of keys when a key is held down should be handled on the client.
/// The rationale being that high latency on the network can make it seem like a key is being held for a very long time,
/// yet the problem is that the KeyEvent message releasing the button has been delayed.
///
/// The client should send only repeated "down" KeyEvent messages, no "up" messages, when a key is automatically repeated.
/// This allows the server to tell the difference between automatic repeat and actual repeated entry by the user.
///
/// For most ordinary keys, the "keysym" is the same as the corresponding ASCII value. For full details, see The Xlib Reference Manual,
/// published by O'Reilly & Associates, or see the header file <X11/keysymdef.h> from any X Window System installation.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#keyevent)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct KeyEvent {
    pub down_flag: bool,
    pub key: u32,
}

impl ClientPdu for KeyEvent {}

impl_pdu_pod!(KeyEvent);

impl TypedPdu for KeyEvent {
    const HINT: &'static dyn PduHint = &ClientPduHint::KeyEvent;
    const MESSAGE_TYPE: u8 = 4;
    const BODY_FIXED_PART_SIZE: usize = 1 /* down-flag */ + 2 /* padding */ + 4 /* key */;

    fn find_body_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::BODY_FIXED_PART_SIZE)
    }
}

impl TypedPduEncode for KeyEvent {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(u8::from(self.down_flag));
        Padding::<2>::write(dst);
        dst.write_u32(self.key);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPdu>::HINT
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl<'de> TypedPduDecode<'de> for KeyEvent {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let down_flag = src.read_u8() != 0;
        Padding::<2>::read(src);

        let key = src.read_u32();

        Ok(Self { down_flag, key })
    }
}

bitflags! {
    /// State of the mouse buttons as a bit mask.
    ///
    /// On a conventional mouse, buttons 1, 2 and 3 correspond to the left, middle and right buttons on the mouse.
    /// On a wheel mouse, each step of the wheel is represented by a press and release of a certain button.
    /// Button 4 means up, button 5 means down, button 6 means left and button 7 means right.
    ///
    /// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#pointerevent)
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct MouseButtonMask: u8 {
        const LEFT = 0b0000_0001;
        const MIDDLE = 0b0000_0010;
        const RIGHT = 0b0000_0100;
        const WHEEL_UP = 0b0000_1000;
        const WHEEL_DOWN = 0b0001_0000;
        const WHEEL_LEFT = 0b0010_0000;
        const WHEEL_RIGHT = 0b0100_0000;

        // NOTE: for some reason, ARD is not using the same buttons IDs as standard RFB protocol
        // FIXME(@CBenoit): may be better to put that elsewere (how we would separate properly is yet to be decided)
        const ARD_LEFT = 0b0000_0001;
        const ARD_MIDDLE = 0b0000_0100;
        const ARD_RIGHT = 0b0000_0010;

        const _ = !0;
    }
}

#[cfg(feature = "arbitrary")]
impl<'arbitrary> arbitrary::Arbitrary<'arbitrary> for MouseButtonMask {
    fn arbitrary(u: &mut arbitrary::Unstructured<'arbitrary>) -> arbitrary::Result<Self> {
        u.arbitrary().map(MouseButtonMask::from_bits_retain)
    }
}

/// Indicates either pointer movement or a pointer button press or release.
/// The pointer is now at (x-position, y-position), and the current state of buttons 1 to 8 are represented by bits 0 to 7 of button-mask respectively,
/// 0 meaning up, 1 meaning down (pressed).
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#pointerevent)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct PointerEvent {
    pub button_mask: MouseButtonMask,
    pub x_position: u16,
    pub y_position: u16,
}

impl ClientPdu for PointerEvent {}

impl_pdu_pod!(PointerEvent);

impl TypedPdu for PointerEvent {
    const HINT: &'static dyn PduHint = &ClientPduHint::PointerEvent;
    const MESSAGE_TYPE: u8 = 5;
    const BODY_FIXED_PART_SIZE: usize = 1 /* button-mask */ + 2 /* x-position */ + 2 /* y-position */;

    fn find_body_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::BODY_FIXED_PART_SIZE)
    }
}

impl TypedPduEncode for PointerEvent {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        dst.write_u8(self.button_mask.bits());
        dst.write_u16(self.x_position);
        dst.write_u16(self.y_position);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPdu>::HINT
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl<'de> TypedPduDecode<'de> for PointerEvent {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Ok(Self {
            button_mask: MouseButtonMask::from_bits_retain(src.read_u8()),
            x_position: src.read_u16(),
            y_position: src.read_u16(),
        })
    }
}

/// The client has new ISO 8859-1 (Latin-1) text in its cut buffer.
/// Ends of lines are represented by the linefeed / newline character (value 10) alone.
/// No carriage-return (value 13) is needed.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#clientcuttext)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ClientCutText<'a> {
    pub data: VncClipboardBody<'a>,
}

impl<'a> ClientCutText<'a> {
    pub fn new(text: VncStr<'a>) -> Self {
        Self {
            data: VncClipboardBody { text },
        }
    }

    pub fn text(&self) -> &VncStr {
        &self.data.text
    }
}

impl ClientPdu for ClientCutText<'_> {}

impl TypedPdu for ClientCutText<'_> {
    const HINT: &'static dyn PduHint = &ClientPduHint::ClientCutText;
    const MESSAGE_TYPE: u8 = 6;
    const BODY_FIXED_PART_SIZE: usize = VncClipboardBody::FIXED_PART_SIZE;

    fn find_body_length(bytes: &[u8]) -> Result<usize, Error> {
        VncClipboardBody::find_frame_length(bytes)
    }
}

impl TypedPduEncode for ClientCutText<'_> {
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

impl<'a, 'de: 'a> TypedPduDecode<'de> for ClientCutText<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(Self {
            data: VncClipboardBody::decode(src)?,
        })
    }
}

impl_pdu_borrowing!(ClientCutText, OwnedClientCutText);

impl IntoOwnedPdu for ClientCutText<'_> {
    type Owned = OwnedClientCutText;

    fn into_owned_pdu(self) -> Self::Owned {
        let VncClipboardBody { text } = self.data;

        ClientCutText::new(text.into_owned())
    }
}
