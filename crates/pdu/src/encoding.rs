//! Pixel data in a specific encoding to send after a FramebufferUpdate message

use core::mem::size_of;

use crate::cursor::{ReadCursor, WriteCursor};
use crate::Error;

/// Supported encoding types
///
/// [Encodings](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#encodings)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[repr(u32)]
pub enum EncodingType {
    Raw = 0,
    Zlib = 6,
}

impl EncodingType {
    pub const SIZE: usize = size_of::<EncodingType>();

    pub fn as_u32(&self) -> u32 {
        *self as u32
    }

    pub fn write(&self, dst: &mut WriteCursor<'_>) {
        dst.write_u32(self.as_u32());
    }

    pub fn read(src: &mut ReadCursor) -> Result<Self, Error> {
        match src.read_u32() {
            0 => Ok(Self::Raw),
            6 => Ok(Self::Zlib),
            _ => Err(Error::InvalidMessage {
                name: "EncodingType",
                field: "encoding-type",
                reason: "unsupported value",
            }),
        }
    }
}

/// Raw pixel data, the simplest encoding type.
///
/// In this case the data consists of width * height pixel values (where width and height are the width and height of the rectangle).
/// The values simply represent each pixel in left-to-right scanline order.
/// All RFB clients must be able to cope with pixel data in this raw encoding,
/// and RFB servers should only produce raw encoding unless the client specifically asks for some other encoding type.
// NOTE: I’m not sure this struct is useful at all. It might be good enough to simply write the bytes directly into the stream.
pub struct RawEncoding<'a> {
    pub pixels: &'a [u8],
}

// NOTE: more exotic encodings (those not found in RFC6143) should go into a separate crate
