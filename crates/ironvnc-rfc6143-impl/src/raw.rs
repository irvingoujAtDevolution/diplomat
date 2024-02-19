extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;
use core::ops::BitOrAssign;

use imgref::{ImgRef, ImgRefMut};
use ironvnc_core::{ensure_size, BitsPerPixel, Error, ErrorContext, PixelFormat, ReadCursor, WriteCursor};
use ironvnc_graphics::{Framebuffer, PixelsDecoder, PixelsEncoder, Region};
use rgb::RGB8;

const MAX_REGION_WIDTH: usize = 18000;
const MAX_REGION_HEIGHT: usize = 18000;

/// [Raw encoding] decoder
///
/// The data consists of width * height pixel values (where width and height are the width and height of the rectangle).
/// See [`PixelFormat`] to learn how pixels are represented in memory.
///
/// [Raw encoding]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#raw-encoding
#[derive(Debug, Clone)]
pub struct RawDecoder {
    pixel_format: PixelFormat,
}

impl RawDecoder {
    pub fn new(pixel_format: PixelFormat) -> Self {
        Self { pixel_format }
    }
}

impl RawDecoder {
    fn decode_pixel<T>(&self, pixel_data: T) -> Result<RGB8, Error>
    where
        T: Primitive,
    {
        // We assume the shifted values are ending up on the 8 least significant bits.
        // Rationale: to our knowledge, no VNC server will ever advertise `red-max > 255 (0xFF)`, `green-max > 255 (0xFF)` or `blue-max > 255 (0xFF)`.
        // Since the compiler has no way to prove this, we exceptionally use truncating casts.

        let red_shifted = pixel_data.rshifted(self.pixel_format.red_shift);
        let red = red_shifted.truncate_to_u8() & self.pixel_format.red_max.truncate_to_u8();

        let green_shifted = pixel_data.rshifted(self.pixel_format.green_shift);
        let green = green_shifted.truncate_to_u8() & self.pixel_format.green_max.truncate_to_u8();

        let blue_shifted = pixel_data.rshifted(self.pixel_format.blue_shift);
        let blue = blue_shifted.truncate_to_u8() & self.pixel_format.blue_max.truncate_to_u8();

        Ok(RGB8::new(red, green, blue))
    }

    fn decode_pixels<const N: usize, T, ByteOrder>(
        &self,
        cursor: &mut ReadCursor,
        mut pixels: ImgRefMut<RGB8>,
    ) -> Result<(), Error>
    where
        T: FromBytes<N, ByteOrder> + Primitive,
    {
        for pixel in pixels.pixels_mut() {
            let pixel_data = T::from_bytes(cursor.read_array::<N>());
            *pixel = self.decode_pixel(pixel_data)?;
        }

        Ok(())
    }
}

impl PixelsDecoder for RawDecoder {
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        if region.width == 0 || region.height == 0 {
            return Err(Error::Other {
                context: ErrorContext::new("region is empty"),
            });
        }

        if region.width > MAX_REGION_WIDTH || region.height > MAX_REGION_HEIGHT {
            return Err(Error::Other {
                context: ErrorContext::new("region is too big"),
            });
        }

        if region.left > MAX_REGION_WIDTH || region.top > MAX_REGION_HEIGHT {
            return Err(Error::Other {
                context: ErrorContext::new("region offset is too big"),
            });
        }

        ensure_size!(name: "RawDecoder",
            in: raw_data, size:
                usize::from(self.pixel_format.bits_per_pixel.bytes_per_pixel())
                    * region.width
                    * region.height
        );

        if framebuffer.width() < region.left + region.width {
            return Err(Error::Other {
                context: ErrorContext::new("region exceeds framebuffer width").with_reason(alloc::format!(
                    "region right: {}, framebuffer width: {}",
                    region.left + region.width,
                    framebuffer.width()
                )),
            });
        }

        if framebuffer.height() < region.top + region.height {
            return Err(Error::Other {
                context: ErrorContext::new("region exceeds framebuffer height").with_reason(alloc::format!(
                    "region right: {}, framebuffer height: {}",
                    region.top + region.height,
                    framebuffer.width()
                )),
            });
        }

        let mut pixels = framebuffer.buffer_mut();
        let damaged = pixels.sub_image_mut(region.left, region.top, region.width, region.height);
        let mut cursor = ReadCursor::new(raw_data);

        match self.pixel_format.bits_per_pixel {
            BitsPerPixel::Bpp8 => {
                return Err(Error::Other {
                    context: ErrorContext::new("8 bits per pixel is unsupported")
                        .with_reason("color maps are not supported"),
                });
            }
            BitsPerPixel::Bpp16 => {
                if self.pixel_format.big_endian {
                    self.decode_pixels::<2, u16, BE>(&mut cursor, damaged)?;
                } else {
                    self.decode_pixels::<2, u16, LE>(&mut cursor, damaged)?;
                }
            }
            BitsPerPixel::Bpp32 => {
                if self.pixel_format.big_endian {
                    self.decode_pixels::<4, u32, BE>(&mut cursor, damaged)?;
                } else {
                    self.decode_pixels::<4, u32, LE>(&mut cursor, damaged)?;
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
    pixel_format: PixelFormat,
}

impl RawEncoder {
    pub fn new(pixel_format: PixelFormat) -> Self {
        Self { pixel_format }
    }
}

impl RawEncoder {
    fn encode_pixel<T>(&self, pixel: RGB8) -> T
    where
        T: Primitive,
    {
        let mut pixel_data: T = T::from(pixel.r).lshifted(self.pixel_format.red_shift);

        let green = T::from(pixel.g).lshifted(self.pixel_format.green_shift);
        pixel_data |= green;

        let blue = T::from(pixel.b).lshifted(self.pixel_format.blue_shift);
        pixel_data |= blue;

        pixel_data
    }

    fn write_pixels<const N: usize, T, ByteOrder>(&self, pixels: ImgRef<'_, RGB8>, cursor: &mut WriteCursor)
    where
        T: ToBytes<N, ByteOrder> + Primitive,
    {
        for pixel in pixels {
            let pixel_data: T = self.encode_pixel(*pixel);
            cursor.write_slice(&pixel_data.to_bytes());
        }
    }
}

impl PixelsEncoder for RawEncoder {
    type Data<'d> = ImgRef<'d, RGB8>;

    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error> {
        let mut buf = vec![0; usize::from(self.pixel_format.bits_per_pixel.bytes_per_pixel()) * data.buf().len()];

        let mut cursor = WriteCursor::new(&mut buf);

        match self.pixel_format.bits_per_pixel {
            BitsPerPixel::Bpp8 => {
                return Err(Error::Other {
                    context: ErrorContext::new("8 bits per pixel is not supported")
                        .with_reason("color maps are not supported"),
                });
            }
            BitsPerPixel::Bpp16 => {
                if self.pixel_format.big_endian {
                    self.write_pixels::<2, u16, BE>(data, &mut cursor);
                } else {
                    self.write_pixels::<2, u16, LE>(data, &mut cursor);
                }
            }
            BitsPerPixel::Bpp32 => {
                if self.pixel_format.big_endian {
                    self.write_pixels::<4, u32, BE>(data, &mut cursor);
                } else {
                    self.write_pixels::<4, u32, LE>(data, &mut cursor);
                }
            }
        }

        Ok(buf)
    }
}

struct BE;
struct LE;

trait FromBytes<const N: usize, ByteOrder> {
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

trait ToBytes<const N: usize, ByteOdered> {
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

trait Primitive: From<u8> + BitOrAssign + Clone + Copy {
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
