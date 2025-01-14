extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;
use core::ops::BitOrAssign;

use imgref::{ImgRef, ImgRefMut};
use ironvnc_core::{ensure_size, BitsPerPixel, Error, ErrorContext, PixelFormat, ReadCursor, WriteCursor};
use ironvnc_graphics::{validate_region, Framebuffer, PixelsDecoder, PixelsEncoder, Region};
use rgb::RGB8;

/// [Raw encoding] decoder
///
/// The data consists of width * height pixel values (where width and height are the width and height of the rectangle).
/// See [`PixelFormat`] to learn how pixels are represented in memory.
///
/// [Raw encoding]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#raw-encoding
#[derive(Debug, Clone)]
pub struct RawDecoder {
    // INVARIANT: the max values for `source_pixel_format` colors must be within the range of 1 to 255, inclusive.
    source_pixel_format: PixelFormat,
    // INVARIANT: the max values for `display_pixel_format` colors must be within the range of 1 to 255, inclusive.
    display_pixel_format: PixelFormat,
}

impl RawDecoder {
    /// Constructs a new [`RawDecoder`].
    pub fn new_with_display_pixel_format(
        source_pixel_format: PixelFormat,
        display_pixel_format: PixelFormat,
    ) -> Result<Self, Error> {
        if !source_pixel_format.is_well_defined() {
            return Err(Error::Other {
                context: ErrorContext::new("source pixel format max values must be in the range [1; 255]"),
            });
        }

        if !display_pixel_format.is_well_defined() {
            return Err(Error::Other {
                context: ErrorContext::new("display pixel format max values must be in the range [1; 255]"),
            });
        }

        Ok(Self {
            source_pixel_format,
            display_pixel_format,
        })
    }

    /// Constructs a new [`RawDecoder`] with [`PixelFormat::BPP32_COMMON`] as a display pixel format.
    pub fn new(source_pixel_format: PixelFormat) -> Result<Self, Error> {
        Self::new_with_display_pixel_format(source_pixel_format, PixelFormat::BPP32_COMMON)
    }
}

impl RawDecoder {
    pub fn source_pixel_format(&self) -> &PixelFormat {
        &self.source_pixel_format
    }

    // TODO: Move common pixel decode logic to ironvnc-graphics
    pub fn decode_pixel<const N: usize, T, ByteOrder>(&self, cursor: &mut ReadCursor) -> RGB8
    where
        T: FromBytes<N, ByteOrder> + Primitive,
    {
        decode_pixel_from_reader::<N, T, ByteOrder>(&self.source_pixel_format, cursor)
    }

    pub fn decode_pixel_scaled<const N: usize, T, ByteOrder>(&self, cursor: &mut ReadCursor) -> RGB8
    where
        T: FromBytes<N, ByteOrder> + Primitive,
    {
        decode_pixel_from_reader_scaled::<N, T, ByteOrder>(
            &self.source_pixel_format,
            &self.display_pixel_format,
            cursor,
        )
    }

    fn decode_pixels<const N: usize, T, ByteOrder>(&self, cursor: &mut ReadCursor, mut pixels: ImgRefMut<RGB8>)
    where
        T: FromBytes<N, ByteOrder> + Primitive,
    {
        let decode_pixel_fn: fn(&RawDecoder, &mut ReadCursor) -> RGB8 =
            if self.display_pixel_format != self.source_pixel_format {
                Self::decode_pixel_scaled::<N, T, ByteOrder>
            } else {
                Self::decode_pixel::<N, T, ByteOrder>
            };

        for pixel in pixels.pixels_mut() {
            *pixel = decode_pixel_fn(self, cursor);
        }
    }
}

impl PixelsDecoder for RawDecoder {
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        validate_region(&region, framebuffer)?;

        ensure_size!(name: "RawDecoder",
            in: raw_data, size:
                usize::from(self.source_pixel_format.bits_per_pixel.bytes_per_pixel())
                    * region.width
                    * region.height
        );

        let mut pixels = framebuffer.buffer_mut();
        let damaged = pixels.sub_image_mut(region.left, region.top, region.width, region.height);
        let mut cursor = ReadCursor::new(raw_data);

        match self.source_pixel_format.bits_per_pixel {
            BitsPerPixel::Bpp8 => {
                return Err(Error::Other {
                    context: ErrorContext::new("8 bits per pixel is unsupported")
                        .with_reason("color maps are not supported"),
                });
            }
            BitsPerPixel::Bpp16 => {
                if self.source_pixel_format.big_endian {
                    self.decode_pixels::<2, u16, BE>(&mut cursor, damaged);
                } else {
                    self.decode_pixels::<2, u16, LE>(&mut cursor, damaged);
                }
            }
            BitsPerPixel::Bpp32 => {
                if self.source_pixel_format.big_endian {
                    self.decode_pixels::<4, u32, BE>(&mut cursor, damaged);
                } else {
                    self.decode_pixels::<4, u32, LE>(&mut cursor, damaged);
                }
            }
        };

        Ok(())
    }
}

/// [Raw encoding] encoder
///
/// The data consists of width * height pixel values (where width and height are the width and height of the rectangle).
/// See [`PixelFormat`] to learn how pixels are represented in memory.
///
/// [Raw encoding]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#raw-encoding
#[derive(Debug, Clone)]
pub struct RawEncoder {
    display_pixel_format: PixelFormat,
    destination_pixel_format: PixelFormat,
}

impl RawEncoder {
    /// Constructs a new [`RawEncoder`].
    pub fn new_with_display_pixel_format(
        display_pixel_format: PixelFormat,
        destination_pixel_format: PixelFormat,
    ) -> Self {
        Self {
            display_pixel_format,
            destination_pixel_format,
        }
    }

    /// Constructs a new [`RawEncoder`] with [`PixelFormat::BPP32_COMMON`] as a display pixel format.
    pub fn new(destination_pixel_format: PixelFormat) -> Self {
        Self::new_with_display_pixel_format(PixelFormat::BPP32_COMMON, destination_pixel_format)
    }
}

impl RawEncoder {
    fn encode_pixel<T>(&self, pixel: RGB8) -> T
    where
        T: Primitive,
    {
        let mut pixel_data: T = T::from(pixel.r).lshifted(self.destination_pixel_format.red_shift);

        let green = T::from(pixel.g).lshifted(self.destination_pixel_format.green_shift);
        pixel_data |= green;

        let blue = T::from(pixel.b).lshifted(self.destination_pixel_format.blue_shift);
        pixel_data |= blue;

        pixel_data
    }

    fn encode_pixel_scaled<T>(&self, pixel: RGB8) -> T
    where
        T: Primitive,
    {
        // We need to scale values from `0..display_pixel_format.color_max` to `0..destination_pixel_format.color_max`.
        let pixel = scale_pixel(pixel, &self.display_pixel_format, &self.destination_pixel_format);

        self.encode_pixel(pixel)
    }

    fn write_pixels<const N: usize, T, ByteOrder>(&self, pixels: ImgRef<'_, RGB8>, cursor: &mut WriteCursor)
    where
        T: ToBytes<N, ByteOrder> + Primitive,
    {
        let encode_pixel_fn: fn(&RawEncoder, RGB8) -> T = if self.display_pixel_format != self.destination_pixel_format
        {
            Self::encode_pixel_scaled::<T>
        } else {
            Self::encode_pixel::<T>
        };

        for pixel in pixels {
            let pixel_data: T = encode_pixel_fn(self, *pixel);
            cursor.write_slice(&pixel_data.to_bytes());
        }
    }
}

impl PixelsEncoder for RawEncoder {
    type Data<'d> = ImgRef<'d, RGB8>;

    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error> {
        let mut buf =
            vec![0; usize::from(self.destination_pixel_format.bits_per_pixel.bytes_per_pixel()) * data.buf().len()];

        let mut cursor = WriteCursor::new(&mut buf);

        match self.destination_pixel_format.bits_per_pixel {
            BitsPerPixel::Bpp8 => {
                return Err(Error::Other {
                    context: ErrorContext::new("8 bits per pixel is not supported")
                        .with_reason("color maps are not supported"),
                });
            }
            BitsPerPixel::Bpp16 => {
                if self.destination_pixel_format.big_endian {
                    self.write_pixels::<2, u16, BE>(data, &mut cursor);
                } else {
                    self.write_pixels::<2, u16, LE>(data, &mut cursor);
                }
            }
            BitsPerPixel::Bpp32 => {
                if self.destination_pixel_format.big_endian {
                    self.write_pixels::<4, u32, BE>(data, &mut cursor);
                } else {
                    self.write_pixels::<4, u32, LE>(data, &mut cursor);
                }
            }
        }

        Ok(buf)
    }
}

pub struct BE;
pub struct LE;

pub trait FromBytes<const N: usize, ByteOrder> {
    fn from_bytes(a: [u8; N]) -> Self;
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

pub trait Primitive: From<u8> + BitOrAssign + Clone + Copy {
    fn truncate_to_u8(&self) -> u8;
    fn lshifted(self, rhs: u8) -> Self;
    fn rshifted(self, rhs: u8) -> Self;
}

impl Primitive for u16 {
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
    src: &mut ReadCursor,
) -> RGB8
where
    T: FromBytes<N, ByteOrder> + Primitive,
{
    decode_pixel_from_bytes::<N, T, ByteOrder>(source_pixel_format, src.read_array::<N>())
}

pub fn decode_pixel_from_reader_scaled<const N: usize, T, ByteOrder>(
    source_pixel_format: &PixelFormat,
    display_pixel_format: &PixelFormat,
    src: &mut ReadCursor,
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

fn scale_pixel(pixel: RGB8, source_pixel_format: &PixelFormat, display_pixel_format: &PixelFormat) -> RGB8 {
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
