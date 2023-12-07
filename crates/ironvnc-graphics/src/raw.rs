use alloc::vec::Vec;
use alloc::{format, vec};

use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::pixel_format::{BitsPerPixel, PixelFormat};
use ironvnc_pdu::{cast_int, ensure_size, Error, ErrorContext};
use rgb::RGB8;

use crate::{Framebuffer, PixelsDecoder, PixelsEncoder, Rectangle};

/// [Raw encoding] decoder
///
/// The data consists of width * height pixel values (where width and height are the width and height of the rectangle).
/// See [`PixelFormat`] to learn how pixels are representated in memory.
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
    fn read_color(&self, pixel_data: &[u8], color: &mut RGB8) -> Result<(), Error> {
        // FIXME: https://github.com/Devolutions/IronVNC/pull/212#discussion_r1417974976
        // Consider "pushing ifs up and fors down": https://matklad.github.io/2023/11/15/push-ifs-up-and-fors-down.html
        match self.pixel_format.bits_per_pixel {
            BitsPerPixel::Bpp8 => {
                ensure_size!(name: "pixel-data", in: pixel_data, size: 1);

                let pixel = pixel_data[0];

                let red_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.red_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp8 right shift for red failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.red_shift)),
                    })?;
                color.r = cast_int!(
                    u16::from(red_shifted) & self.pixel_format.red_max,
                    "RawDecoder Bpp8",
                    "red"
                )?;

                let green_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.green_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp8 right shift for green failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.green_shift)),
                    })?;
                color.g = cast_int!(
                    u16::from(green_shifted) & self.pixel_format.green_max,
                    "RawDecoder Bbp8",
                    "green"
                )?;

                let blue_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.blue_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp8 right shift for blue failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.blue_shift)),
                    })?;
                color.b = cast_int!(
                    u16::from(blue_shifted) & self.pixel_format.blue_max,
                    "RawDecoder Bpp8",
                    "blue"
                )?;
            }
            BitsPerPixel::Bpp16 => {
                ensure_size!(name: "pixel-data", in: pixel_data, size: 2);

                let pixel = if self.pixel_format.big_endian {
                    u16::from_be_bytes(pixel_data[0..2].try_into().unwrap())
                } else {
                    u16::from_le_bytes(pixel_data[0..2].try_into().unwrap())
                };

                let red_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.red_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp16 right shift for red failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.red_shift)),
                    })?;
                color.r = cast_int!(red_shifted & self.pixel_format.red_max, "RawDecoder Bpp16", "red")?;

                let green_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.green_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp16 right shift for green failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.green_shift)),
                    })?;
                color.g = cast_int!(green_shifted & self.pixel_format.green_max, "RawDecoder Bpp16", "green")?;

                let blue_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.blue_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp16 right shift for blue failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.blue_shift)),
                    })?;
                color.b = cast_int!(blue_shifted & self.pixel_format.blue_max, "RawDecoder Bpp16", "blue")?;
            }
            BitsPerPixel::Bpp32 => {
                ensure_size!(name: "pixel-data", in: pixel_data, size: 4);

                let pixel = if self.pixel_format.big_endian {
                    u32::from_be_bytes(pixel_data[0..4].try_into().unwrap())
                } else {
                    u32::from_le_bytes(pixel_data[0..4].try_into().unwrap())
                };

                let red_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.red_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp32 right shift for red failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.red_shift)),
                    })?;

                color.r = cast_int!(
                    red_shifted & u32::from(self.pixel_format.red_max),
                    "RawDecoder Bpp32",
                    "red"
                )?;

                let green_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.green_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp32 right shift for green failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.green_shift)),
                    })?;
                color.g = cast_int!(
                    green_shifted & u32::from(self.pixel_format.green_max),
                    "RawDecoder Bpp32",
                    "green"
                )?;

                let blue_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.blue_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp32 right shift for blue failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.blue_shift)),
                    })?;
                color.b = cast_int!(
                    blue_shifted & u32::from(self.pixel_format.blue_max),
                    "RawDecoder Bpp32",
                    "blue"
                )?;
            }
        };

        Ok(())
    }
}

impl PixelsDecoder for RawDecoder {
    fn decode(&mut self, raw_data: &[u8], _: &Framebuffer, rectangle: &mut Rectangle) -> Result<(), Error> {
        let number_of_pixels = usize::from(rectangle.width()) * usize::from(rectangle.height());
        let bytes_per_pixel = usize::from(self.pixel_format.bits_per_pixel.bytes_per_pixel());

        if raw_data.len() != number_of_pixels * bytes_per_pixel {
            return Err(Error::Other {
                context: ErrorContext::new("Invalid raw encoding data length").with_reason(format!(
                    "Expected {} bytes but got {}",
                    number_of_pixels * bytes_per_pixel,
                    raw_data.len()
                )),
            });
        }

        let pixels = rectangle.pixels_mut();
        let mut cursor = ReadCursor::new(raw_data);

        for pixel in pixels {
            self.read_color(cursor.read_slice(bytes_per_pixel), pixel)?;
        }

        Ok(())
    }
}

/// [Raw encoding] encoder
///
/// The data consists of width * height pixel values (where width and height are the width and height of the rectangle).
/// See [`PixelFormat`] to learn how pixels are representated in memory.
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
    fn write_color(&self, color: &RGB8) -> Result<Vec<u8>, Error> {
        // FIXME: https://github.com/Devolutions/IronVNC/pull/212#discussion_r1417974976
        match self.pixel_format.bits_per_pixel {
            BitsPerPixel::Bpp8 => {
                let mut pixel = color.r << usize::from(self.pixel_format.red_shift);

                let green: u8 = color.g << usize::from(self.pixel_format.green_shift);
                pixel |= green;

                let blue = color.b << usize::from(self.pixel_format.blue_shift);
                pixel |= blue;

                Ok(pixel.to_be_bytes().to_vec())
            }
            BitsPerPixel::Bpp16 => {
                let mut pixel = u16::from(color.r) << usize::from(self.pixel_format.red_shift);

                let green = u16::from(color.g) << usize::from(self.pixel_format.green_shift);
                pixel |= green;

                let blue = u16::from(color.b) << usize::from(self.pixel_format.blue_shift);
                pixel |= blue;

                let encoded = if self.pixel_format.big_endian {
                    pixel.to_be_bytes().to_vec()
                } else {
                    pixel.to_le_bytes().to_vec()
                };

                Ok(encoded)
            }
            BitsPerPixel::Bpp32 => {
                let mut pixel = u32::from(color.r) << usize::from(self.pixel_format.red_shift);

                let green = u32::from(color.g) << usize::from(self.pixel_format.green_shift);
                pixel |= green;

                let blue = u32::from(color.b) << usize::from(self.pixel_format.blue_shift);
                pixel |= blue;

                let encoded = if self.pixel_format.big_endian {
                    pixel.to_be_bytes().to_vec()
                } else {
                    pixel.to_le_bytes().to_vec()
                };

                Ok(encoded)
            }
        }
    }
}

impl PixelsEncoder for RawEncoder {
    type Data<'d> = &'d [RGB8];

    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error> {
        let mut buf = vec![0; usize::from(self.pixel_format.bits_per_pixel.bytes_per_pixel()) * data.len()];

        let mut cursor = WriteCursor::new(&mut buf);

        for color in data {
            cursor.write_slice(self.write_color(color)?.as_slice());
        }

        Ok(buf)
    }
}
