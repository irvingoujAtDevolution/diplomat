//! Pixel data in a specific encoding to send after a FramebufferUpdate message

use core::fmt::Debug;
use core::mem::size_of;

use alloc::fmt;

use crate::cursor::{ReadCursor, WriteCursor};
use crate::pixel_format::PixelFormat;
use crate::vec::VncSlice;
use crate::{Error, ErrorContext};

#[cfg(feature = "arbitrary")]
pub trait EncodingSetArbitrary {
    type EncodingSet: EncodingSet;
    fn arbitrary_with_context<'a>(
        context: Context<'_>,
        u: &mut arbitrary::Unstructured<'a>,
    ) -> arbitrary::Result<Encoding<'a, Self::EncodingSet>>;
}

pub trait EncodingSet {
    #[cfg(not(feature = "arbitrary"))]
    type Type: TryFrom<EncodingType, Error = Error> + Into<EncodingType> + Debug + Copy + PartialEq + Eq;
    #[cfg(feature = "arbitrary")]
    type Type: TryFrom<EncodingType, Error = Error>
        + Into<EncodingType>
        + Debug
        + Copy
        + PartialEq
        + Eq
        + arbitrary::Arbitrary<'static>;
    fn write_data(encoding_type: Self::Type, data: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error>;
    fn read_data<'r>(
        encoding_type: Self::Type,
        context: &Context<'_>,
        src: &mut ReadCursor<'r>,
    ) -> Result<&'r [u8], Error>;
    fn find_data_length(
        encoding_type: Self::Type,
        context: &Context<'_>,
        src: &mut ReadCursor<'_>,
    ) -> Result<usize, Error>;

    /// Returns the length of the tag associated to the encoding type.
    ///
    /// In this context, a tag is a fixed-size data structure containing
    /// supplementary data along the compressed payload.
    /// For instance, the [zlib encoding] has a `length` field, that we call the tag,
    /// which is used to find the length of the `zlibData` array, the payload.
    ///
    /// [zlib encoding]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#766zlib-encoding

    fn tag_length(encoding_type: Self::Type) -> usize;

    fn raw_encoding_type(encoding_type: Self::Type) -> EncodingType;

    #[cfg(feature = "arbitrary")]
    fn arbitrary_encoding_type(u: &mut arbitrary::Unstructured) -> arbitrary::Result<Self::Type>;
}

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

/// Encoding or pseudo-encoding type in which pixel data can be sent by the server.
///
/// [Encodings](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#encodings)
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[repr(transparent)]
pub struct EncodingType(i32);

impl EncodingType {
    pub const SIZE: usize = size_of::<u32>();

    // Image encodings
    pub const RAW: Self = Self(0);
    pub const ZLIB: Self = Self(6);
    pub const MVS: Self = Self(1011);

    // Pseudo encodings
    pub const DISPLAY_INFO_ID: Self = Self(1101);
    pub const DISPLAY_INFO_ID2: Self = Self(1105);

    pub fn write(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        let encoding_type = i32::from(*self);
        dst.write_i32(encoding_type);
        Ok(())
    }

    pub fn read(src: &mut ReadCursor) -> Result<Self, Error> {
        let encoding_type = src.read_i32();
        Ok(Self(encoding_type))
    }
}

impl From<i32> for EncodingType {
    fn from(value: i32) -> Self {
        Self(value)
    }
}

impl From<EncodingType> for i32 {
    fn from(value: EncodingType) -> Self {
        value.0
    }
}

// begin-no-coverage //
impl fmt::Debug for EncodingType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{{{:04}}}", self, self.0)
    }
}

impl fmt::Display for EncodingType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::RAW => write!(f, "RAW"),
            Self::ZLIB => write!(f, "ZLIB"),
            Self::MVS => write!(f, "MVS"),
            Self::DISPLAY_INFO_ID => write!(f, "DISPLAY_INFO_ID"),
            Self::DISPLAY_INFO_ID2 => write!(f, "DISPLAY_INFO_ID2"),
            Self(_) => write!(f, "OTHER"),
        }
    }
}
// end-no-coverage //

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Encoding<'a, E>
where
    E: EncodingSet,
{
    #[cfg_attr(feature = "arbitrary", arbitrary(with = E::arbitrary_encoding_type))]
    pub encoding_type: E::Type,
    pub encoding_data: VncSlice<'a>,
}

pub type OwnedEncoding<E> = Encoding<'static, E>;

impl<'a, E> Encoding<'a, E>
where
    E: EncodingSet,
{
    pub fn write(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        let encoding_type: EncodingType = <E as EncodingSet>::raw_encoding_type(self.encoding_type);
        encoding_type.write(dst)?;
        <E as EncodingSet>::write_data(self.encoding_type, &self.encoding_data, dst)?;

        Ok(())
    }

    pub fn data_length(&self) -> usize {
        self.encoding_data.len() + <E as EncodingSet>::tag_length(self.encoding_type)
    }

    pub fn read<'c>(context: &Context<'c>, src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        let encoding_type: EncodingType = EncodingType::read(src)?;
        let encoding_type = E::Type::try_from(encoding_type)?;

        let encoding_data = <E as EncodingSet>::read_data(encoding_type, context, src)?;

        Ok(Self {
            encoding_type,
            encoding_data: encoding_data.into(),
        })
    }

    pub fn find_data_length(context: &Context<'_>, src: &mut ReadCursor<'_>) -> Result<usize, Error> {
        let encoding_type = EncodingType::read(src)?;
        let encoding_type = <E as EncodingSet>::Type::try_from(encoding_type)?;
        <E as EncodingSet>::find_data_length(encoding_type, context, src)
    }

    pub fn into_owned(self) -> OwnedEncoding<E> {
        Encoding {
            encoding_type: self.encoding_type,
            encoding_data: self.encoding_data.into_owned(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum EncodingTypeRfc6143 {
    Raw,
    Zlib,
}

impl TryFrom<EncodingType> for EncodingTypeRfc6143 {
    type Error = Error;

    fn try_from(value: EncodingType) -> Result<Self, Self::Error> {
        match value {
            EncodingType::RAW => Ok(EncodingTypeRfc6143::Raw),
            EncodingType::ZLIB => Ok(EncodingTypeRfc6143::Zlib),
            _ => Err(Error::Other {
                context: ErrorContext::new("encoding type is not supported by RFC6143"),
            }),
        }
    }
}

impl From<EncodingTypeRfc6143> for EncodingType {
    fn from(value: EncodingTypeRfc6143) -> EncodingType {
        match value {
            EncodingTypeRfc6143::Raw => EncodingType::RAW,
            EncodingTypeRfc6143::Zlib => EncodingType::ZLIB,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct EncodingSetRfc6143;

impl EncodingSet for EncodingSetRfc6143 {
    type Type = EncodingTypeRfc6143;

    fn write_data(encoding_type: EncodingTypeRfc6143, data: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match encoding_type {
            EncodingTypeRfc6143::Raw => dst.write_slice(data),
            EncodingTypeRfc6143::Zlib => {
                dst.write_u32(cast_length!(data.len(), "Zlib-encoding", "length")?);
                dst.write_slice(data);
            }
        };

        Ok(())
    }

    fn read_data<'r>(
        encoding_type: EncodingTypeRfc6143,
        context: &Context<'_>,
        src: &mut ReadCursor<'r>,
    ) -> Result<&'r [u8], Error> {
        match encoding_type {
            EncodingTypeRfc6143::Raw => {
                let width = usize::from(context.width);
                let height = usize::from(context.height);
                let bytes_per_pixel = usize::from(context.pixel_format.bits_per_pixel.bytes_per_pixel());

                let size = width * height * bytes_per_pixel;
                ensure_size!(name: "Raw encoding data", in: src, size: size);

                Ok(src.read_slice(size))
            }
            EncodingTypeRfc6143::Zlib => {
                ensure_size!(name: "Zlib encoding data length", in: src, size: 4);
                let len = cast_length!(src.read_u32(), "Zlib-encoding", "length")?;

                ensure_size!(name: "Zlib encoding data", in: src, size: len);
                Ok(src.read_slice(len))
            }
        }
    }

    fn find_data_length(
        encoding_type: EncodingTypeRfc6143,
        context: &Context<'_>,
        src: &mut ReadCursor<'_>,
    ) -> Result<usize, Error> {
        match encoding_type {
            EncodingTypeRfc6143::Raw => {
                let width = usize::from(context.width);
                let height = usize::from(context.height);
                let bytes_per_pixel = usize::from(context.pixel_format.bits_per_pixel.bytes_per_pixel());

                let len = width * height * bytes_per_pixel;
                ensure_size!(name: "Raw-encoding-data", in: src, size: len);
                let _ = src.read_slice(len);

                Ok(len)
            }
            EncodingTypeRfc6143::Zlib => {
                ensure_size!(name: "Zlib encoding data length", in: src, size: 4);

                let len = cast_length!(src.read_u32(), "Zlib-encoding", "length")?;
                ensure_size!(name: "Zlib-encoding-data", in: src, size: len);
                let _ = src.read_slice(len);

                Ok(4 + len)
            }
        }
    }

    fn tag_length(encoding_type: Self::Type) -> usize {
        match encoding_type {
            EncodingTypeRfc6143::Raw => 0,
            EncodingTypeRfc6143::Zlib => 4,
        }
    }

    fn raw_encoding_type(encoding_type: Self::Type) -> EncodingType {
        match encoding_type {
            EncodingTypeRfc6143::Raw => EncodingType::RAW,
            EncodingTypeRfc6143::Zlib => EncodingType::ZLIB,
        }
    }

    #[cfg(feature = "arbitrary")]
    fn arbitrary_encoding_type(u: &mut arbitrary::Unstructured) -> arbitrary::Result<Self::Type> {
        u.arbitrary()
    }
}

#[cfg(feature = "arbitrary")]
impl EncodingSetArbitrary for EncodingSetRfc6143 {
    type EncodingSet = EncodingSetRfc6143;

    fn arbitrary_with_context<'a>(
        context: Context<'_>,
        u: &mut arbitrary::Unstructured<'a>,
    ) -> arbitrary::Result<Encoding<'a, Self::EncodingSet>> {
        use arbitrary::Arbitrary;

        let encoding_type = EncodingTypeRfc6143::arbitrary(u)?;

        let encoding_data = match encoding_type {
            EncodingTypeRfc6143::Raw => {
                let width = usize::from(context.width);
                let height = usize::from(context.height);
                let bytes_per_pixel = usize::from(context.pixel_format.bits_per_pixel.bytes_per_pixel());

                let size = width * height * bytes_per_pixel;

                VncSlice::from_slice(u.bytes(size)?)
            }
            EncodingTypeRfc6143::Zlib => {
                let size = u.choose_index(cast_length!(u32::MAX, "Zlib-encoding", "length").unwrap())?;
                VncSlice::from_slice(u.bytes(size)?)
            }
        };

        Ok(Encoding {
            encoding_type,
            encoding_data,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Rectangle<'a, E>
where
    E: EncodingSet,
{
    pub x_position: u16,
    pub y_position: u16,
    pub width: u16,
    pub height: u16,
    pub encoding: Encoding<'a, E>,
}

#[cfg(feature = "arbitrary")]
impl<'a, E> Rectangle<'a, E>
where
    E: EncodingSet + EncodingSetArbitrary<EncodingSet = E>,
{
    pub fn arbitrary_with_context(
        pixel_format: &PixelFormat,
        u: &mut arbitrary::Unstructured<'a>,
    ) -> arbitrary::Result<Self> {
        let x_position = cast_length!(u.choose_index(usize::from(u16::MAX))?, "Rectangle", "x-position").unwrap();
        let y_position = cast_length!(u.choose_index(usize::from(u16::MAX))?, "Rectangle", "y-position").unwrap();
        let width = cast_length!(u.choose_index(usize::from(u16::MAX))?, "Rectangle", "width").unwrap();
        let height = cast_length!(u.choose_index(usize::from(u16::MAX))?, "Rectangle", "height").unwrap();

        let encoding = E::arbitrary_with_context(
            Context {
                pixel_format,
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

pub type OwnedRectangle<E> = Rectangle<'static, E>;

impl<'a, E> Rectangle<'a, E>
where
    E: EncodingSet,
{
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
            + Encoding::<E>::find_data_length(
                &Context {
                    pixel_format,
                    width,
                    height,
                },
                src,
            )?)
    }

    pub fn into_owned(self) -> OwnedRectangle<E> {
        Rectangle {
            encoding: self.encoding.into_owned(),
            ..self
        }
    }
}

// NOTE: more exotic encodings (those not found in RFC6143) should go into a separate crate
