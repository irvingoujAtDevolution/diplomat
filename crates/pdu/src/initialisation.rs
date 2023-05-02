//! Initialisation messages

use core::fmt;

use crate::cursor::{ReadCursor, WriteCursor};
use crate::pixel_format::PixelFormat;
use crate::string::VncStr;
use crate::{Error, IntoOwnedPdu, Pdu, PduDecode, PduEncode, PduHint};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InitPduHint {
    ClientInit,
    ServerInit,
}

impl fmt::Debug for InitPduHint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "InitPduHint::{}", self.as_str())
    }
}

impl PduHint for InitPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::ClientInit => "ClientInit",
            Self::ServerInit => "ServerInit",
        }
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

/// [ClientInit](https://www.rfc-editor.org/rfc/rfc6143#section-7.3.1)
///
/// Shared-flag is non-zero (true) if the server should try to share the desktop by leaving other clients connected,
/// zero (false) if it should give exclusive access to this client by disconnecting all other clients.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ClientInit {
    pub shared_flag: bool,
}

impl_pdu_pod!(ClientInit);

impl Pdu for ClientInit {
    const HINT: &'static dyn PduHint = &InitPduHint::ClientInit;

    const FIXED_PART_SIZE: usize = 1 /* shared-flag */;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for ClientInit {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(self.shared_flag.into());

        Ok(())
    }

    fn hint(&self) -> &'static dyn crate::PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> PduDecode<'de> for ClientInit {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            //= https://www.rfc-editor.org/rfc/rfc6143.html#section-7.3.1
            //= type=implication
            //# Shared-flag is non-zero (true) if the server should try to share the
            //# desktop by leaving other clients connected, and zero (false) if it
            //# should give exclusive access to this client by disconnecting all
            //# other clients.
            shared_flag: src.read_u8() != 0,
        })
    }
}

/// [ServerInit](https://www.rfc-editor.org/rfc/rfc6143#section-7.3.2)
///
/// Tells the client the width and height of the server's framebuffer, its pixel format
/// and the name associated with the desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ServerInit<'a> {
    pub framebuffer_width: u16,
    pub framebuffer_height: u16,
    pub pixel_format: PixelFormat,
    pub name: VncStr<'a>,
}

impl_pdu_borrowing!(ServerInit, OwnedServerInit);

impl IntoOwnedPdu for ServerInit<'_> {
    type Owned = OwnedServerInit;

    fn into_owned_pdu(self) -> Self::Owned {
        ServerInit {
            name: self.name.into_owned(),
            ..self
        }
    }
}

impl Pdu for ServerInit<'_> {
    const HINT: &'static dyn PduHint = &InitPduHint::ServerInit;

    const FIXED_PART_SIZE: usize = 2 /* width */ + 2 /* height */ + PixelFormat::SIZE /* pixel-format */ + 4 /* name length */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);
        let name_len = string_expected_length!(in: bytes, offset: Self::FIXED_PART_SIZE - 4, field: "name");
        Ok(Self::FIXED_PART_SIZE + name_len)
    }
}

impl PduEncode for ServerInit<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u16(self.framebuffer_width);
        dst.write_u16(self.framebuffer_height);

        self.pixel_format.write(dst);

        encode_string!(dst, self.name, "name");

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.name.len()
    }
}

impl<'de> PduDecode<'de> for ServerInit<'de> {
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
