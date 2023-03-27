//! Initialisation messages

use bytes::{Buf, BufMut};

use crate::handshake::HandshakePduHint;
use crate::pixel_format::PixelFormat;
use crate::string::VncString;
use crate::{Error, PduDecode, PduEncode, PduHint};

/// [ClientInit](https://www.rfc-editor.org/rfc/rfc6143#section-7.3.1)
///
/// Shared-flag is non-zero (true) if the server should try to share the desktop by leaving other clients connected,
/// zero (false) if it should give exclusive access to this client by disconnecting all other clients.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ClientInit {
    pub shared_flag: bool,
}

impl PduEncode for ClientInit {
    fn encode(&self, dst: &mut bytes::BytesMut) -> Result<(), Error> {
        dst.put_u8(self.shared_flag as u8);

        Ok(())
    }

    fn hint(&self) -> &'static dyn crate::PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl PduDecode for ClientInit {
    const HINT: &'static dyn PduHint = &HandshakePduHint::ClientInit;

    const FIXED_PART_SIZE: usize = 1;

    fn decode(src: &mut bytes::Bytes) -> Result<Self, Error>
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
            shared_flag: src.get_u8() != 0,
        })
    }

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

/// [ServerInit](https://www.rfc-editor.org/rfc/rfc6143#section-7.3.2)
///
/// Tells the client the width and height of the server's framebuffer, its pixel format
/// and the name associated with the desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ServerInit {
    pub framebuffer_width: u16,
    pub framebuffer_height: u16,
    pub pixel_format: PixelFormat,
    pub name: VncString,
}

impl PduEncode for ServerInit {
    fn encode(&self, dst: &mut bytes::BytesMut) -> Result<(), Error> {
        dst.put_u16(self.framebuffer_width);
        dst.put_u16(self.framebuffer_height);

        self.pixel_format.write(dst);

        dst.put_u32(self.name.as_ref().len() as u32);
        dst.put_slice(self.name.as_ref());

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.name.len()
    }
}

impl PduDecode for ServerInit {
    const HINT: &'static dyn PduHint = &HandshakePduHint::ServerInit;

    const FIXED_PART_SIZE: usize = 2 /* width */ + 2 /* height */ + PixelFormat::SIZE /* pixel-format */ + 4 /* name length */;

    fn decode(src: &mut bytes::Bytes) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            framebuffer_width: src.get_u16(),
            framebuffer_height: src.get_u16(),
            pixel_format: PixelFormat::read(src)?,
            name: {
                let name_len = src.get_u32();
                ensure_size!(in: src, size: name_len as usize);
                let name_bytes = src.copy_to_bytes(name_len as usize);

                VncString::from(name_bytes.to_vec())
            },
        })
    }

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        let name_len = string_expected_length!(in: bytes, offset: Self::FIXED_PART_SIZE - 4, field: "name")?;

        Ok(Self::FIXED_PART_SIZE + name_len)
    }
}
