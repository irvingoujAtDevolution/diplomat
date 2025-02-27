extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;

use imgref::{ImgRef, ImgRefMut};
use ironvnc_core::{BitsPerPixel, Error, ErrorContext, PixelFormat, ReadCursor, WriteCursor, ensure_size};
use ironvnc_graphics::{
    BE, DecodePixelFn, Framebuffer, LE, PixelsDecoder, PixelsEncoder, Primitive, Region, ToBytes, get_decode_pixel_fn,
    scale_pixel, validate_region,
};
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
    decode_pixel_fn: DecodePixelFn,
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

        let decode_pixel_fn = get_decode_pixel_fn(&source_pixel_format, &display_pixel_format)?;

        Ok(Self {
            source_pixel_format,
            display_pixel_format,
            decode_pixel_fn,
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

    pub fn decode_pixel(&self, src: &mut ReadCursor) -> RGB8 {
        (self.decode_pixel_fn)(&self.source_pixel_format, &self.display_pixel_format, src)
    }

    fn decode_pixels(&self, cursor: &mut ReadCursor, mut pixels: ImgRefMut<RGB8>) {
        pixels.pixels_mut().for_each(|pixel| *pixel = self.decode_pixel(cursor));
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

        self.decode_pixels(&mut cursor, damaged);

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
