use alloc::format;

use ironvnc_pdu::cursor::ReadCursor;
use ironvnc_pdu::ensure_size;
use ironvnc_pdu::pixel_format::{BitsPerPixel, PixelFormat};

use super::PixelsDecoder;
use crate::framebuffer::{Color, Framebuffer, Rectangle};
use crate::Error;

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

                color.red = u16::from(pixel >> self.pixel_format.red_shift) & self.pixel_format.red_max;
                color.blue = u16::from(pixel >> self.pixel_format.blue_shift) & self.pixel_format.blue_max;
                color.green = u16::from(pixel >> self.pixel_format.green_shift) & self.pixel_format.green_max;
            }
            BitsPerPixel::Bpp16 => {
                ensure_size!(name: "pixel-data", in: pixel_data, size: 2);

                let pixel = if self.pixel_format.big_endian {
                    u16::from_be_bytes(pixel_data[0..2].try_into().unwrap())
                } else {
                    u16::from_le_bytes(pixel_data[0..2].try_into().unwrap())
                };

                color.red = pixel >> self.pixel_format.red_shift & self.pixel_format.red_max;
                color.green = pixel >> self.pixel_format.green_shift & self.pixel_format.green_max;
                color.blue = pixel >> self.pixel_format.blue_shift & self.pixel_format.blue_max;
            }
            BitsPerPixel::Bpp32 => {
                ensure_size!(name: "pixel-data", in: pixel_data, size: 4);

                let pixel = if self.pixel_format.big_endian {
                    u32::from_be_bytes(pixel_data[0..4].try_into().unwrap())
                } else {
                    u32::from_le_bytes(pixel_data[0..4].try_into().unwrap())
                };

                let red = pixel >> self.pixel_format.red_shift & u32::from(self.pixel_format.red_max);
                let green = pixel >> self.pixel_format.green_shift & u32::from(self.pixel_format.green_max);
                let blue = pixel >> self.pixel_format.blue_shift & u32::from(self.pixel_format.blue_max);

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
            return Err(Error::new("Invalid raw encoding data length").with_reason(
                format!(
                    "Expected {} bytes but got {}",
                    number_of_pixels * bytes_per_pixel,
                    raw_data.len()
                )
                .into(),
            ));
        }

        let pixels = rectangle.pixels_mut();
        let mut cursor = ReadCursor::new(raw_data);

        for pixel in pixels {
            self.read_color(cursor.read_slice(bytes_per_pixel), pixel)?;
        }

        Ok(())
    }
}
