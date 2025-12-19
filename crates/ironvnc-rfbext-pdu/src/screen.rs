//! Screen related pseudo-encodings types

use alloc::format;
use alloc::vec::Vec;
use core::fmt::{Display, Formatter};

use ironvnc_core::{
    BodyFindLength, ClientPdu, Decode, DecodeBody, Encode, EncodeBody, Encoding, EncodingId, Error, ErrorContext,
    FindLength, Hint, Padding, PixelFormat, ReadCursor, StaticHint, TypeTag, WriteCursor, cast_length, check_size,
    ensure_body_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_pod,
};

#[derive(Debug, Copy, Clone)]
pub enum ScreenHint {
    Screen,
    ExtendedDesktopSize,
    SetDesktopSize,
    DesktopSize,
}

impl Hint for ScreenHint {
    fn as_str(&self) -> &'static str {
        match self {
            ScreenHint::ExtendedDesktopSize => "ExtendedDesktopSize",
            ScreenHint::Screen => "Screen",
            ScreenHint::SetDesktopSize => "SetDesktopSize",
            ScreenHint::DesktopSize => "DesktopSize",
        }
    }
}

/// [ExtendedDesktopSize] notifies client the remote screen(s) layout has been change.
///
/// The server sends an ExtendedDesktopSize rectangle for every SetDesktopSize message received or
/// FramebufferUpdateRequest with incremental set to zero.
///
/// The pseudo-rectangle's x-position indicates the reason for the change:
/// * 0 - The screen layout was changed via non-RFB means on the server.
///   For example the server may have provided means for server-side
///   applications to manipulate the screen layout.
///   This code is also used when the client sends a non-incremental FrameBufferUpdateRequest
/// * 1 - The client receiving this message requested a change of the screen layout.
///   The change may or may not have happened depending on server policy or available resources.
///   The status code in the y-position field must be used to determine which.
/// * 2 - Another client requested a change of the screen layout and the server approved it.
///   A rectangle with this code is never sent if the server denied the request to learn the server's current state.
///
/// More reasons may be added in the future.
/// Clients should treat an unknown value as a server-side change (i.e. as if x-position was set to zero).
///
/// The pseudo-rectangle's y-position indicates the status code for a change requested by a client:
/// * 0 -    No error
/// * 1 -    Resize is administratively prohibited
/// * 2 -    Out of resources
/// * 3 -    Invalid screen layout
/// * 4 -    Request forwarded (might complete asynchronously)
///
/// This field shall be set to zero by the server and ignored by clients when not defined.
/// Other error codes may be added in the future and clients must treat them as an unknown failure.
///
/// The pseudo-rectangle's width and height indicates the new width and height of the framebuffer.
///
/// The encoding data contains a list of Screens which define the position and dimensions of heads within the framebuffer extents.
///
/// [ExtendedDesktopSize]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ExtendedDesktopSize {
    // INVARIANT: `screens.len()` <= u8::MAX`. The screen count comes as `u8` in PDU.
    pub screens: Vec<Screen>,
}

impl_pdu_pod!(ExtendedDesktopSize);

impl StaticHint for ExtendedDesktopSize {
    const HINT: &'static dyn Hint = &ScreenHint::ExtendedDesktopSize;
}

impl FindLength for ExtendedDesktopSize {
    const FIXED_PART_SIZE: usize = 1 /* number-of-screens */ + 3 /* padding */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut src = ReadCursor::new(bytes);
        check_size!(in: src, size: 1);
        let screens_count = usize::from(src.read_u8());

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "can't overflow as screens_count can't be more than u8::MAX"
        )]
        Ok(Some(Self::FIXED_PART_SIZE + screens_count * Screen::FIXED_PART_SIZE))
    }
}

impl<'de> Decode<'de> for ExtendedDesktopSize {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let screens_count = usize::from(src.read_u8());

        Padding::<3>::read(src);

        let mut screens = Vec::with_capacity(screens_count);
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "can't overflow as screens_count can't be more than u8::MAX"
        )]
        let size = Screen::FIXED_PART_SIZE * screens_count;
        ensure_size!(in: src, size: size);

        for _ in 0..screens_count {
            screens.push(Screen::decode_cursor(src)?);
        }

        Ok(Self { screens })
    }
}

impl Encode for ExtendedDesktopSize {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u8(cast_length!(
            self.screens.len(),
            "ExtendedDesktopSize",
            "screens count"
        )?);
        Padding::<3>::write(dst);

        for screen in self.screens.iter() {
            screen.encode_cursor(dst)?;
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "can't overflow as screens_count can't be more than u8::MAX"
        )]
        {
            Self::FIXED_PART_SIZE + self.screens.len() * Screen::FIXED_PART_SIZE
        }
    }
}

impl Encoding for ExtendedDesktopSize {
    const ID: EncodingId = EncodingId::EXTENDED_DESKTOP_SIZE;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        ExtendedDesktopSize::find_frame_length(bytes)
    }
}

#[derive(Debug, PartialEq)]
pub enum ExtendedDesktopStatus {
    NoError = 0,
    ResizeProhibited = 1,
    OutOfResources = 2,
    InvalidScreenLayout = 3,
    RequestForwarded = 4,
}

impl TryFrom<u16> for ExtendedDesktopStatus {
    type Error = Error;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ExtendedDesktopStatus::NoError),
            1 => Ok(ExtendedDesktopStatus::ResizeProhibited),
            2 => Ok(ExtendedDesktopStatus::OutOfResources),
            3 => Ok(ExtendedDesktopStatus::InvalidScreenLayout),
            4 => Ok(ExtendedDesktopStatus::RequestForwarded),
            _ => Err(Error::Other {
                context: ErrorContext::new("unknown ExtendedDesktop status code")
                    .with_reason(format!("{value} is unknown ExtendedDesktop status code")),
            }),
        }
    }
}

impl Display for ExtendedDesktopStatus {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        match self {
            ExtendedDesktopStatus::NoError => write!(f, "No error"),
            ExtendedDesktopStatus::ResizeProhibited => write!(f, "Resize is administratively prohibited"),
            ExtendedDesktopStatus::OutOfResources => write!(f, "Out of resources"),
            ExtendedDesktopStatus::InvalidScreenLayout => write!(f, "Invalid screen layout"),
            ExtendedDesktopStatus::RequestForwarded => write!(f, "Request forwarded (might complete asynchronously)"),
        }
    }
}

/// Requests a change of desktop size.
///
/// This message also enables clients to handle configuration of a multi head screen layout within the framebuffer extents
/// The width and height indicates the framebuffer size requested.
/// This structure is followed by number-of-screens number of SCREEN structures,
/// which is defined in [ExtendedDesktopSize Pseudo-encoding](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding).
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#setdesktopsize)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SetDesktopSize {
    pub width: u16,
    pub height: u16,
    pub screens: Vec<Screen>,
}

impl_pdu_pod!(SetDesktopSize);

impl ClientPdu for SetDesktopSize {}

impl StaticHint for SetDesktopSize {
    const HINT: &'static dyn Hint = &ScreenHint::SetDesktopSize;
}

impl TypeTag for SetDesktopSize {
    const MESSAGE_TYPE: u8 = 251;
}

impl BodyFindLength for SetDesktopSize {
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* width */ + 2 /* height */ + 1 /* number-of-screens */ + 1 /* padding */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut src = ReadCursor::new(bytes);
        check_size!(in: src, size: Self::BODY_FIXED_PART_SIZE - 1 /* we don't need the last padding */);

        Padding::<1>::read(&mut src);
        let _width = src.read_u16();
        let _height = src.read_u16();
        let screens_count = usize::from(src.read_u8());

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "can't overflow as screens_count can't be more than u8::MAX"
        )]
        let body_length = Self::BODY_FIXED_PART_SIZE + screens_count * Screen::FIXED_PART_SIZE;

        Ok(Some(body_length))
    }
}

impl<'de> DecodeBody<'de> for SetDesktopSize {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        let width = src.read_u16();
        let height = src.read_u16();
        let screens_count = usize::from(src.read_u8());

        Padding::<1>::read(src);

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "can't overflow as screens_count can't be more than u8::MAX"
        )]
        let size = screens_count * Screen::FIXED_PART_SIZE;
        ensure_size!(in: src, size: size);

        let screens = core::iter::repeat_with(|| Screen::decode_cursor(src))
            .take(screens_count)
            .collect::<Result<Vec<Screen>, Error>>()?;

        Ok(Self { width, height, screens })
    }
}

impl EncodeBody for SetDesktopSize {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);

        dst.write_u16(self.width);
        dst.write_u16(self.height);

        let screens_count: u8 = cast_length!(self.screens.len(), "SetDesktopSize", "screens count")?;
        dst.write_u8(screens_count);

        Padding::<1>::write(dst);

        for screen in self.screens.iter() {
            screen.encode_cursor(dst)?;
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "can't overflow as screens_count can't be more than u8::MAX"
        )]
        {
            Self::BODY_FIXED_PART_SIZE + self.screens.len() * Screen::FIXED_PART_SIZE
        }
    }
}

/// Screen defines the position and dimensions of the framebuffer.
///
/// The id field must be preserved upon modification as it determines the difference between
/// a moved screen and a newly created one. The client should make every effort to preserve the fields
/// it does not wish to modify, including any unknown flags bits.
///
/// The flags field is currently unused. Clients and servers must ignore, but preserve, any bits
/// it does not understand. For new screens, those bits must be set to zero.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Screen {
    pub id: u32,
    pub x_pos: u16,
    pub y_pos: u16,
    pub width: u16,
    pub height: u16,
    pub flags: u32,
}

impl_pdu_pod!(Screen);

impl StaticHint for Screen {
    const HINT: &'static dyn Hint = &ScreenHint::Screen;
}

impl FindLength for Screen {
    const FIXED_PART_SIZE: usize = 4 /* id */ + 2 /* x-position */ + 2 /* y-position */  + 2 /* width */  + 2 /* height */ + 4 /* flags */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl<'de> Decode<'de> for Screen {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            id: src.read_u32(),
            x_pos: src.read_u16(),
            y_pos: src.read_u16(),
            width: src.read_u16(),
            height: src.read_u16(),
            flags: src.read_u32(),
        })
    }
}

impl Encode for Screen {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u32(self.id);
        dst.write_u16(self.x_pos);
        dst.write_u16(self.y_pos);
        dst.write_u16(self.width);
        dst.write_u16(self.height);
        dst.write_u32(self.flags);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

/// A client which requests the [DesktopSize] pseudo-encoding is declaring that it is capable of coping
/// with a change in the framebuffer width and/or height.
///
/// The server changes the desktop size by sending a pseudo-rectangle with the [DesktopSize] pseudo-encoding.
/// The pseudo-rectangle's x-position and y-position are ignored, and width and height indicate the new width and height of the framebuffer.
/// There is no further data associated with the pseudo-rectangle.
///
/// [DesktopSize]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#774desktopsize-pseudo-encoding
#[derive(Default, Debug, PartialEq, Clone, Copy)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct DesktopSize;

impl_pdu_pod!(DesktopSize);

impl StaticHint for DesktopSize {
    const HINT: &'static dyn Hint = &ScreenHint::DesktopSize;
}

impl FindLength for DesktopSize {
    const FIXED_PART_SIZE: usize = 0;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl<'de> Decode<'de> for DesktopSize {
    fn decode_cursor(_: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(Self)
    }
}

impl Encode for DesktopSize {
    fn encode_cursor(&self, _: &mut WriteCursor<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Encoding for DesktopSize {
    const ID: EncodingId = EncodingId::DESKTOP_SIZE;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(_: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        Ok(Some(0))
    }
}
