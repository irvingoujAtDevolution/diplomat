//! Pixel data in a specific encoding to send after a FramebufferUpdate message

use core::fmt;
use core::mem::size_of;

use crate::cursor::{ReadCursor, WriteCursor};
use crate::pixel_format::PixelFormat;
use crate::vec::VncSlice;
use crate::Error;

const RAW_ENCODING: &str = "raw";
const ZLIB_ENCODING: &str = "zlib";

/// This structure contains additional information that can be used
/// for reading encodings.
/// For example, Raw encoding needs bytes_per_pixel, width, and height
/// values in order to know raw data length.
pub struct Context<'a> {
    /// Negotiated [`PixelFormat`] structure
    pub pixel_format: &'a PixelFormat,
    /// Width of the associated rectangle
    pub width: u16,
    /// Height of the associated rectangle
    pub height: u16,
}

/// Supported encoding types
///
/// [Encodings](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#encodings)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

    pub fn write_data(&self, data: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            EncodingType::Raw => dst.write_slice(data),
            EncodingType::Zlib => {
                dst.write_u32(cast_length!(data.len(), "Zlib-encoding", "length")?);
                dst.write_slice(data);
            }
        };
        Ok(())
    }

    pub fn read(src: &mut ReadCursor) -> Result<Self, Error> {
        src.read_u32().try_into()
    }

    pub fn read_data<'r>(&self, context: &Context<'_>, src: &mut ReadCursor<'r>) -> Result<&'r [u8], Error> {
        match self {
            EncodingType::Raw => {
                let width = usize::from(context.width);
                let height = usize::from(context.height);
                let bytes_per_pixel = usize::from(context.pixel_format.bits_per_pixel.bytes_per_pixel());

                let size = width * height * bytes_per_pixel;
                ensure_size!(name: "Raw encoding data", in: src, size: size);

                Ok(src.read_slice(size))
            }
            EncodingType::Zlib => {
                ensure_size!(name: "Zlib encoding data length", in: src, size: 4);
                let len = cast_length!(u32::from_be_bytes(src.read_array::<4>()), "Zlib-encoding", "length")?;

                ensure_size!(name: "Zlib encoding data", in: src, size: len);
                Ok(src.read_slice(len))
            }
        }
    }

    pub fn find_data_length(&self, context: &Context<'_>, src: &mut ReadCursor<'_>) -> Result<usize, Error> {
        match self {
            EncodingType::Raw => {
                let width = usize::from(context.width);
                let height = usize::from(context.height);
                let bytes_per_pixel = usize::from(context.pixel_format.bits_per_pixel.bytes_per_pixel());

                let len = width * height * bytes_per_pixel;
                ensure_size!(name: "Raw-encoding-data", in: src, size: len);
                let _ = src.read_slice(len);

                Ok(len)
            }
            EncodingType::Zlib => {
                ensure_size!(name: "Zlib encoding data length", in: src, size: 4);

                let len = cast_length!(src.read_u32(), "Zlib-encoding", "length")?;
                ensure_size!(name: "Zlib-encoding-data", in: src, size: len);
                let _ = src.read_slice(len);

                Ok(4 + len)
            }
        }
    }
}

impl fmt::Display for EncodingType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncodingType::Raw => f.write_str(RAW_ENCODING),
            EncodingType::Zlib => f.write_str(ZLIB_ENCODING),
        }
    }
}

impl TryFrom<u32> for EncodingType {
    type Error = Error;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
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

impl TryFrom<&str> for EncodingType {
    type Error = Error;

    fn try_from(encoding_type: &str) -> Result<Self, Self::Error> {
        match encoding_type {
            RAW_ENCODING => Ok(EncodingType::Raw),
            ZLIB_ENCODING => Ok(EncodingType::Zlib),
            _ => Err(Error::InvalidMessage {
                name: "EncodingType",
                field: "encoding-type",
                reason: "unsupported value",
            }),
        }
    }
}

impl From<EncodingType> for &str {
    fn from(encoding_type: EncodingType) -> Self {
        match encoding_type {
            EncodingType::Raw => RAW_ENCODING,
            EncodingType::Zlib => ZLIB_ENCODING,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Encoding<'a> {
    pub encoding_type: EncodingType,
    pub encoding_data: VncSlice<'a>,
}

#[cfg(feature = "arbitrary")]
impl<'a> Encoding<'a> {
    pub fn arbitrary_with_context(
        context: Context<'_>,
        u: &mut arbitrary::Unstructured<'a>,
    ) -> arbitrary::Result<Self> {
        use arbitrary::Arbitrary;

        let encoding_type = EncodingType::arbitrary(u)?;

        let encoding_data = match encoding_type {
            EncodingType::Raw => {
                let width = usize::from(context.width);
                let height = usize::from(context.height);
                let bytes_per_pixel = usize::from(context.pixel_format.bits_per_pixel.bytes_per_pixel());

                let size = width * height * bytes_per_pixel;

                VncSlice::from_slice(u.bytes(size)?)
            }
            EncodingType::Zlib => {
                let size = u.choose_index(cast_length!(u32::MAX, "Zlib-encoding", "length").unwrap())?;
                VncSlice::from_slice(u.bytes(size)?)
            }
        };

        Ok(Self {
            encoding_type,
            encoding_data,
        })
    }
}

pub type OwnedEncoding = Encoding<'static>;

impl<'a> Encoding<'a> {
    pub fn write(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.encoding_type.write(dst);
        self.encoding_type.write_data(&self.encoding_data, dst)?;

        Ok(())
    }

    pub fn data_length(&self) -> usize {
        match self.encoding_type {
            EncodingType::Raw => self.encoding_data.len(),
            EncodingType::Zlib => self.encoding_data.len() + 4,
        }
    }

    pub fn read<'c>(context: &Context<'c>, src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        let encoding_type = EncodingType::read(src)?;
        let encoding_data = encoding_type.read_data(context, src)?;

        Ok(Self {
            encoding_type,
            encoding_data: encoding_data.into(),
        })
    }

    pub fn find_data_length(context: &Context<'_>, src: &mut ReadCursor<'_>) -> Result<usize, Error> {
        let encoding_type = EncodingType::read(src)?;

        encoding_type.find_data_length(context, src)
    }

    pub fn into_owned(self) -> OwnedEncoding {
        Encoding {
            encoding_type: self.encoding_type,
            encoding_data: self.encoding_data.into_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Rectangle<'a> {
    pub x_position: u16,
    pub y_position: u16,
    pub width: u16,
    pub height: u16,
    pub encoding: Encoding<'a>,
}

#[cfg(feature = "arbitrary")]
impl<'a> Rectangle<'a> {
    pub fn arbitrary_with_context(
        pixel_format: &PixelFormat,
        u: &mut arbitrary::Unstructured<'a>,
    ) -> arbitrary::Result<Self> {
        let x_position = cast_length!(u.choose_index(usize::from(u16::MAX))?, "Rectangle", "x-position").unwrap();
        let y_position = cast_length!(u.choose_index(usize::from(u16::MAX))?, "Rectangle", "y-position").unwrap();
        let width = cast_length!(u.choose_index(usize::from(u16::MAX))?, "Rectangle", "width").unwrap();
        let height = cast_length!(u.choose_index(usize::from(u16::MAX))?, "Rectangle", "height").unwrap();

        let encoding = Encoding::arbitrary_with_context(
            Context {
                pixel_format: &pixel_format,
                width,
                height,
            },
            u,
        )?;

        Ok(Self {
            x_position,
            y_position,
            width,
            height,
            encoding,
        })
    }
}

pub type OwnedRectangle = Rectangle<'static>;

impl<'a> Rectangle<'a> {
    pub const FIXED_PART_SIZE: usize =
        2 /* x position */ + 2 /* y position */ + 2 /* width */ + 2 /* height */ + EncodingType::SIZE;

    pub fn write(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u16(self.x_position);
        dst.write_u16(self.y_position);
        dst.write_u16(self.width);
        dst.write_u16(self.height);
        self.encoding.write(dst)
    }

    pub fn length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.encoding.data_length()
    }

    pub fn read(pixel_format: &PixelFormat, src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        ensure_size!(name: "Rectangle", in: src, size: Self::FIXED_PART_SIZE);

        let x_position = src.read_u16();
        let y_position = src.read_u16();
        let width = src.read_u16();
        let height = src.read_u16();

        Ok(Self {
            x_position,
            y_position,
            width,
            height,
            encoding: Encoding::read(
                &Context {
                    pixel_format,
                    width,
                    height,
                },
                src,
            )?,
        })
    }

    pub fn find_length(pixel_format: &PixelFormat, src: &mut ReadCursor<'a>) -> Result<usize, Error> {
        ensure_size!(name: "Rectangle", in: src, size: Self::FIXED_PART_SIZE);

        let _x_position = src.read_u16();
        let _y_position = src.read_u16();
        let width = src.read_u16();
        let height = src.read_u16();

        Ok(Self::FIXED_PART_SIZE
            + Encoding::find_data_length(
                &Context {
                    pixel_format,
                    width,
                    height,
                },
                src,
            )?)
    }

    pub fn into_owned(self) -> OwnedRectangle {
        Rectangle {
            encoding: self.encoding.into_owned(),
            ..self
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
