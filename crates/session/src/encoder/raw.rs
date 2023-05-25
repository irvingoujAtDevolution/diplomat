use alloc::vec;
use alloc::vec::Vec;

use ironvnc_pdu::cast_length;
use ironvnc_pdu::cursor::WriteCursor;
use ironvnc_pdu::pixel_format::{BitsPerPixel, PixelFormat};

use super::PixelsEncoder;
use crate::framebuffer::Color;
use crate::Error;

/// Raw encoding encoder
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#raw-encoding)
///
/// The data consists of width * height pixel values (where width and height are the width and height of the rectangle).
/// [How pixel data is encoded](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#serverinit).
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
    fn write_color(&self, color: &Color) -> Result<Vec<u8>, Error> {
        match self.pixel_format.bits_per_pixel {
            BitsPerPixel::Bpp8 => {
                let red: u8 = cast_length!(color.red, "Color", "red")?;
                let mut pixel = red << usize::from(self.pixel_format.red_shift);

                let green: u8 = cast_length!(color.green, "Color", "green")?;
                let green: u8 = green << usize::from(self.pixel_format.green_shift);
                pixel |= green;

                let blue: u8 = cast_length!(color.blue, "Color", "blue")?;
                let blue = blue << usize::from(self.pixel_format.blue_shift);
                pixel |= blue;

                Ok(pixel.to_be_bytes().to_vec())
            }
            BitsPerPixel::Bpp16 => {
                let mut pixel = color.red << usize::from(self.pixel_format.red_shift);

                let green = color.green << usize::from(self.pixel_format.green_shift);
                pixel |= green;

                let blue = color.blue << usize::from(self.pixel_format.blue_shift);
                pixel |= blue;

                let encoded = if self.pixel_format.big_endian {
                    pixel.to_be_bytes().to_vec()
                } else {
                    pixel.to_le_bytes().to_vec()
                };

                Ok(encoded)
            }
            BitsPerPixel::Bpp32 => {
                let mut pixel = u32::from(color.red) << usize::from(self.pixel_format.red_shift);

                let green = u32::from(color.green) << usize::from(self.pixel_format.green_shift);
                pixel |= green;

                let blue = u32::from(color.blue) << usize::from(self.pixel_format.blue_shift);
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
    type Data<'d> = &'d [Color];

    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error> {
        let mut buf = vec![0; usize::from(self.pixel_format.bits_per_pixel.bytes_per_pixel()) * data.len()];

        let mut cursor = WriteCursor::new(&mut buf);

        for color in data {
            cursor.write_slice(self.write_color(color)?.as_slice());
        }

        Ok(buf)
    }
}
