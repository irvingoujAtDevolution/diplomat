use alloc::format;

use ironvnc_graphics::{Color, Framebuffer, Rectangle};
use ironvnc_pdu::cursor::ReadCursor;
use ironvnc_pdu::pixel_format::{BitsPerPixel, PixelFormat};
use ironvnc_pdu::{ensure_size, Error, ErrorContext};

use super::PixelsDecoder;

/// Raw encoding decoder
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#raw-encoding)
///
/// The data consists of width * height pixel values (where width and height are the width and height of the rectangle).
/// [How pixel data is decoded](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#serverinit).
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
    fn read_color(&self, pixel_data: &[u8], color: &mut Color) -> Result<(), Error> {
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

                color.red = u16::from(red_shifted) & self.pixel_format.red_max;

                let green_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.green_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp8 right shift for green failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.green_shift)),
                    })?;

                color.green = u16::from(green_shifted) & self.pixel_format.green_max;

                let blue_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.blue_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp8 right shift for blue failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.blue_shift)),
                    })?;
                color.blue = u16::from(blue_shifted) & self.pixel_format.blue_max;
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

                color.red = red_shifted & self.pixel_format.red_max;

                let green_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.green_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp16 right shift for green failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.green_shift)),
                    })?;

                color.green = green_shifted & self.pixel_format.green_max;

                let blue_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.blue_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp16 right shift for blue failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.blue_shift)),
                    })?;

                color.blue = blue_shifted & self.pixel_format.blue_max;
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

                let red = red_shifted & u32::from(self.pixel_format.red_max);

                let green_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.green_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp32 right shift for green failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.green_shift)),
                    })?;
                let green = green_shifted & u32::from(self.pixel_format.green_max);

                let blue_shifted = pixel
                    .checked_shr(u32::from(self.pixel_format.blue_shift))
                    .ok_or_else(|| Error::Other {
                        context: ErrorContext::new("Raw decoder Bpp32 right shift for blue failed")
                            .with_reason(format!("pixel: {pixel}, shift by {}", self.pixel_format.blue_shift)),
                    })?;
                let blue = blue_shifted & u32::from(self.pixel_format.blue_max);

                color.red = red.try_into().unwrap();
                color.green = green.try_into().unwrap();
                color.blue = blue.try_into().unwrap();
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
