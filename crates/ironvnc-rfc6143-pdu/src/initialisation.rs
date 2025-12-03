//! Initialisation messages

use alloc::boxed::Box;
use core::any::Any;
use core::fmt;
use core::fmt::Debug;

use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, PixelFormat, ReadCursor, StaticHint, StaticName as _, VncStr,
    WriteCursor, check_fixed_part_size, decode_string, encode_string, ensure_fixed_part_size, impl_pdu_borrowing,
    impl_pdu_pod, string_check_length,
};

pub trait ServerInit: Send + Sync + Debug {
    fn framebuffer_width(&self) -> u16;

    fn framebuffer_height(&self) -> u16;

    fn pixel_format(&self) -> PixelFormat;

    fn name(&self) -> &VncStr<'_>;

    fn boxed_clone(&self) -> Box<dyn ServerInit>;

    fn into_any_owned(self: Box<Self>) -> Box<dyn Any>;
}

pub trait ClientInit: Encode + Send + Sync + Debug {}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InitPduHint {
    ClientInit,
    ServerInit,
}

impl Debug for InitPduHint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "InitPduHint::{}", self.as_str())
    }
}

impl Hint for InitPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::ClientInit => "ClientInit",
            Self::ServerInit => "ServerInit",
        }
    }
}

/// [ClientInit](https://www.rfc-editor.org/rfc/rfc6143#section-7.3.1)
///
/// Shared-flag is non-zero (true) if the server should try to share the desktop by leaving other clients connected,
/// zero (false) if it should give exclusive access to this client by disconnecting all other clients.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Rfc6143ClientInit {
    pub shared_flag: bool,
}

impl_pdu_pod!(Rfc6143ClientInit);

impl StaticHint for Rfc6143ClientInit {
    const HINT: &'static dyn Hint = &InitPduHint::ClientInit;
}

impl FindLength for Rfc6143ClientInit {
    const FIXED_PART_SIZE: usize = 1 /* shared-flag */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for Rfc6143ClientInit {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(self.shared_flag.into());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> Decode<'de> for Rfc6143ClientInit {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            //= https://www.rfc-editor.org/rfc/rfc6143#section-7.3.1
            //= type=implication
            //# Shared-flag is non-zero (true) if the server should try to share the
            //# desktop by leaving other clients connected, and zero (false) if it
            //# should give exclusive access to this client by disconnecting all
            //# other clients.
            shared_flag: src.read_u8() != 0,
        })
    }
}

impl ClientInit for Rfc6143ClientInit {}

/// [ServerInit](https://www.rfc-editor.org/rfc/rfc6143#section-7.3.2)
///
/// Tells the client the width and height of the server's framebuffer, its pixel format
/// and the name associated with the desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Rfc6143ServerInit<'a> {
    pub framebuffer_width: u16,
    pub framebuffer_height: u16,
    pub pixel_format: PixelFormat,
    pub name: VncStr<'a>,
}

impl_pdu_borrowing!(Rfc6143ServerInit, Rfc6143OwnedServerInit);

impl IntoOwned for Rfc6143ServerInit<'_> {
    type Owned = Rfc6143OwnedServerInit;

    fn into_owned(self) -> Self::Owned {
        Rfc6143ServerInit {
            name: self.name.into_owned(),
            ..self
        }
    }
}

impl ServerInit for Rfc6143ServerInit<'_> {
    fn framebuffer_width(&self) -> u16 {
        self.framebuffer_width
    }

    fn framebuffer_height(&self) -> u16 {
        self.framebuffer_height
    }

    fn pixel_format(&self) -> PixelFormat {
        self.pixel_format
    }

    fn name(&self) -> &VncStr<'_> {
        &self.name
    }

    fn boxed_clone(&self) -> Box<dyn ServerInit> {
        Box::new(self.clone().into_owned())
    }

    fn into_any_owned(self: Box<Self>) -> Box<dyn Any> {
        Box::new(self.into_owned())
    }
}

impl StaticHint for Rfc6143ServerInit<'_> {
    const HINT: &'static dyn Hint = &InitPduHint::ServerInit;
}

impl FindLength for Rfc6143ServerInit<'_> {
    const FIXED_PART_SIZE: usize = 2 /* width */ + 2 /* height */ + PixelFormat::SIZE /* pixel-format */ + 4 /* name length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);
        let name_len = string_check_length!(in: bytes, offset: Self::FIXED_PART_SIZE - 4, field: "name");

        let frame_length = Self::FIXED_PART_SIZE.checked_add(name_len).ok_or(Error::FieldTooBig {
            name: Self::NAME,
            field: "frame_length",
        })?;
        Ok(Some(frame_length))
    }
}

impl Encode for Rfc6143ServerInit<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u16(self.framebuffer_width);
        dst.write_u16(self.framebuffer_height);

        self.pixel_format.write(dst);

        encode_string!(dst, self.name, "name");

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(self.name.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl<'de> Decode<'de> for Rfc6143ServerInit<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            framebuffer_width: src.read_u16(),
            framebuffer_height: src.read_u16(),
            pixel_format: PixelFormat::read(src)?,
            name: decode_string!(src, "name"),
        })
    }
}
