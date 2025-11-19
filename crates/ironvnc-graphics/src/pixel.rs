use alloc::vec::Vec;
use core::ops::BitOrAssign;

use ironvnc_core::{BitsPerPixel, Error, PixelFormat, ReadCursor};
use rgb::RGB8;

use crate::{Framebuffer, Region};

pub type DecodePixelFn = fn(&PixelFormat, &PixelFormat, &mut ReadCursor<'_>) -> RGB8;

/// Encoding decoder trait
pub trait PixelsDecoder: Send + Sync {
    /// Decode input data and set the decoded pixels into the passed rectangle.
    ///
    /// Params:
    /// * `raw_data`: byte slice to the data to decode. `raw_data` is all encoded data for the given rectangle.
    /// * `rectangle`: destination rectangle for the pixels.
    /// * `framebuffer`: current framebuffer. Some encodings (like `RRE`) can require framebuffer data.
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error>;
}

/// Encoding encoder trait
pub trait PixelsEncoder: Send + Sync {
    /// Different encodings encode different information in the result byte vector.
    /// The `Data` associated type specifies what data it needs to encode.
    type Data<'d>;

    /// Takes the input data and encodes it in the result byte vector.
    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error>;
}

pub struct BE;
pub struct LE;

pub trait FromBytes<const N: usize, ByteOrder> {
    fn from_bytes(bytes: [u8; N]) -> Self;
}

impl FromBytes<4, BE> for u32 {
    fn from_bytes(bytes: [u8; 4]) -> u32 {
        u32::from_be_bytes(bytes)
    }
}

impl FromBytes<4, LE> for u32 {
    fn from_bytes(bytes: [u8; 4]) -> u32 {
        u32::from_le_bytes(bytes)
    }
}

impl FromBytes<2, BE> for u16 {
    fn from_bytes(bytes: [u8; 2]) -> u16 {
        u16::from_be_bytes(bytes)
    }
}

impl FromBytes<2, LE> for u16 {
    fn from_bytes(bytes: [u8; 2]) -> u16 {
        u16::from_le_bytes(bytes)
    }
}

impl<T> FromBytes<1, T> for u8 {
    fn from_bytes(bytes: [u8; 1]) -> Self {
        bytes[0]
    }
}

pub trait ToBytes<const N: usize, ByteOrder> {
    fn to_bytes(self) -> [u8; N];
}

impl ToBytes<4, BE> for u32 {
    fn to_bytes(self) -> [u8; 4] {
        self.to_be_bytes()
    }
}

impl ToBytes<4, LE> for u32 {
    fn to_bytes(self) -> [u8; 4] {
        self.to_le_bytes()
    }
}

impl ToBytes<2, BE> for u16 {
    fn to_bytes(self) -> [u8; 2] {
        self.to_be_bytes()
    }
}

impl ToBytes<2, LE> for u16 {
    fn to_bytes(self) -> [u8; 2] {
        self.to_le_bytes()
    }
}

impl<T> ToBytes<1, T> for u8 {
    fn to_bytes(self) -> [u8; 1] {
        [self]
    }
}

pub trait Primitive: From<u8> + BitOrAssign + Clone + Copy {
    fn truncate_to_u8(&self) -> u8;
    #[must_use]
    fn lshifted(self, rhs: u8) -> Self;
    #[must_use]
    fn rshifted(self, rhs: u8) -> Self;
}

impl Primitive for u8 {
    fn truncate_to_u8(&self) -> u8 {
        *self
    }

    fn lshifted(self, rhs: u8) -> Self {
        self.overflowing_shl(u32::from(rhs)).0
    }

    fn rshifted(self, rhs: u8) -> Self {
        self.overflowing_shr(u32::from(rhs)).0
    }
}

impl Primitive for u16 {
    #[expect(clippy::as_conversions, reason = "truncation is expected behavior of this function")]
    fn truncate_to_u8(&self) -> u8 {
        *self as u8
    }

    fn lshifted(self, rhs: u8) -> Self {
        self.overflowing_shl(u32::from(rhs)).0
    }

    fn rshifted(self, rhs: u8) -> Self {
        self.overflowing_shr(u32::from(rhs)).0
    }
}

impl Primitive for u32 {
    #[expect(clippy::as_conversions, reason = "truncation is expected behavior of this function")]
    fn truncate_to_u8(&self) -> u8 {
        *self as u8
    }

    fn lshifted(self, rhs: u8) -> Self {
        self.overflowing_shl(u32::from(rhs)).0
    }

    fn rshifted(self, rhs: u8) -> Self {
        self.overflowing_shr(u32::from(rhs)).0
    }
}

pub fn decode_pixel_from_reader<const N: usize, T, ByteOrder>(
    source_pixel_format: &PixelFormat,
    _: &PixelFormat,
    src: &mut ReadCursor<'_>,
) -> RGB8
where
    T: FromBytes<N, ByteOrder> + Primitive,
{
    decode_pixel_from_bytes::<N, T, ByteOrder>(source_pixel_format, src.read_array::<N>())
}

pub fn decode_pixel_from_reader_scaled<const N: usize, T, ByteOrder>(
    source_pixel_format: &PixelFormat,
    display_pixel_format: &PixelFormat,
    src: &mut ReadCursor<'_>,
) -> RGB8
where
    T: FromBytes<N, ByteOrder> + Primitive,
{
    decode_pixel_from_bytes_scaled::<N, T, ByteOrder>(source_pixel_format, display_pixel_format, src.read_array::<N>())
}

pub fn decode_pixel_from_bytes<const N: usize, T, ByteOrder>(source_pixel_format: &PixelFormat, bytes: [u8; N]) -> RGB8
where
    T: FromBytes<N, ByteOrder> + Primitive,
{
    let pixel_data = T::from_bytes(bytes);

    // We assume the shifted values are ending up on the 8 least significant bits.
    // Rationale: to our knowledge, no VNC server will ever advertise `red-max > 255 (0xFF)`, `green-max > 255 (0xFF)` or `blue-max > 255 (0xFF)`.
    // Since the compiler has no way to prove this, we exceptionally use truncating casts.

    let red_shifted = pixel_data.rshifted(source_pixel_format.red_shift);
    let red = red_shifted.truncate_to_u8() & source_pixel_format.red_max.truncate_to_u8();

    let green_shifted = pixel_data.rshifted(source_pixel_format.green_shift);
    let green = green_shifted.truncate_to_u8() & source_pixel_format.green_max.truncate_to_u8();

    let blue_shifted = pixel_data.rshifted(source_pixel_format.blue_shift);
    let blue = blue_shifted.truncate_to_u8() & source_pixel_format.blue_max.truncate_to_u8();

    RGB8::new(red, green, blue)
}

pub fn decode_pixel_from_bytes_scaled<const N: usize, T, ByteOrder>(
    source_pixel_format: &PixelFormat,
    display_pixel_format: &PixelFormat,
    bytes: [u8; N],
) -> RGB8
where
    T: FromBytes<N, ByteOrder> + Primitive,
{
    let pixel = decode_pixel_from_bytes::<N, T, ByteOrder>(source_pixel_format, bytes);

    // We need to scale values from `0..source_pixel_format.color_max` to `0..display_pixel_format.color_max`.
    scale_pixel(pixel, source_pixel_format, display_pixel_format)
}

pub fn scale_pixel(pixel: RGB8, source_pixel_format: &PixelFormat, display_pixel_format: &PixelFormat) -> RGB8 {
    // This mapping were taken from TigerVNC codebase. It scales the color from one bit depth to another
    // by multiplying the source value by the destination's maximum color value, adding a half-step offset
    // for rounding, and then dividing by the source format's maximum value.
    //
    // This code ensures proportional color mapping between different color representations.
    //
    // TigerVNC reference: https://github.com/TigerVNC/tigervnc/blob/24a89098ffa13b33bc5bb712530e1e19ee948823/tests/unit/conv.cxx#L79-L81
    let red = ((u16::from(pixel.r) * display_pixel_format.red_max + source_pixel_format.red_max / 2)
        / source_pixel_format.red_max)
        .truncate_to_u8();
    let green = ((u16::from(pixel.g) * display_pixel_format.green_max + source_pixel_format.green_max / 2)
        / source_pixel_format.green_max)
        .truncate_to_u8();
    let blue = ((u16::from(pixel.b) * display_pixel_format.blue_max + source_pixel_format.blue_max / 2)
        / source_pixel_format.blue_max)
        .truncate_to_u8();

    RGB8::new(red, green, blue)
}

fn decode_pixels_from_reader_fn<const N: usize, T, ByteOrder>(
    display_pixel_format: &PixelFormat,
    source_pixel_format: &PixelFormat,
) -> DecodePixelFn
where
    T: FromBytes<N, ByteOrder> + Primitive,
{
    // Scale the pixel only if color depth values differ.
    // It’s important to not compare the whole struct, as the other fields are irrelevant.
    if display_pixel_format.red_max != source_pixel_format.red_max
        || display_pixel_format.green_max != source_pixel_format.green_max
        || display_pixel_format.blue_max != source_pixel_format.blue_max
    {
        decode_pixel_from_reader_scaled::<N, T, ByteOrder>
    } else {
        decode_pixel_from_reader::<N, T, ByteOrder>
    }
}

pub fn get_decode_pixel_fn(
    source_pixel_format: &PixelFormat,
    display_pixel_format: &PixelFormat,
) -> Result<DecodePixelFn, Error> {
    match source_pixel_format.bits_per_pixel {
        BitsPerPixel::Bpp8 => Ok(decode_pixels_from_reader_fn::<1, u8, LE>(
            source_pixel_format,
            display_pixel_format,
        )),
        BitsPerPixel::Bpp16 => {
            if source_pixel_format.big_endian {
                Ok(decode_pixels_from_reader_fn::<2, u16, BE>(
                    source_pixel_format,
                    display_pixel_format,
                ))
            } else {
                Ok(decode_pixels_from_reader_fn::<2, u16, LE>(
                    source_pixel_format,
                    display_pixel_format,
                ))
            }
        }
        BitsPerPixel::Bpp32 => {
            if source_pixel_format.big_endian {
                Ok(decode_pixels_from_reader_fn::<4, u32, BE>(
                    source_pixel_format,
                    display_pixel_format,
                ))
            } else {
                Ok(decode_pixels_from_reader_fn::<4, u32, LE>(
                    source_pixel_format,
                    display_pixel_format,
                ))
            }
        }
    }
}
