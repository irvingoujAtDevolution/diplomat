use std::collections::HashMap;

use ironvnc_compression::zlib;
use ironvnc_compression::zlib::CompressionConfig;
use ironvnc_core::{
    CheckedPixelFormat, Error, ErrorContext, ReadCursor, WriteBuf, WriteCursor, cast_length, ensure_size,
};
use ironvnc_graphics::{
    COLOR_DARK, COLOR_WHITE, Framebuffer, ImgRef, ImgRefMut, ImgVec, PixelsDecoder, PixelsEncoder, Region, scale_pixel,
    validate_region,
};
use rgb::RGB8;

use crate::graphics::{PixelScaleFn, PixelsScaleFn};

pub const ZLIB_HALFTONE_COLOR_PALETTE_BPP32: [RGB8; 2] = [COLOR_DARK, COLOR_WHITE];

const ZLIB_HALFTONE_PIXELS_PER_BYTE: usize = 8;

const FIRST_PIXEL_MASK: u8 = 0x80;
const SECOND_PIXEL_MASK: u8 = 0x40;
const THIRD_PIXEL_MASK: u8 = 0x20;
const FOURTH_PIXEL_MASK: u8 = 0x10;
const FIFTH_PIXEL_MASK: u8 = 0x08;
const SIXTH_PIXEL_MASK: u8 = 0x04;
const SEVENTH_PIXEL_MASK: u8 = 0x02;
const EIGHTH_PIXEL_MASK: u8 = 0x01;

pub struct ZlibHalftoneDecoder {
    display_pixel_format: CheckedPixelFormat,
    zlib_decompressor: zlib::Decompressor,
    pixels_scale_function: PixelsScaleFn,
}

impl ZlibHalftoneDecoder {
    pub fn new(display_pixel_format: CheckedPixelFormat) -> Self {
        let pixels_scale_function: PixelsScaleFn = if display_pixel_format != CheckedPixelFormat::RGB888LE {
            |mut pixels: ImgRefMut<'_, RGB8>, display_pixel_format| {
                for pixel in pixels.pixels_mut() {
                    *pixel = scale_pixel(*pixel, &CheckedPixelFormat::RGB888LE, &display_pixel_format);
                }
            }
        } else {
            |_, _| {}
        };

        Self {
            display_pixel_format,
            zlib_decompressor: zlib::Decompressor::new(zlib::DecompressionConfig::default().with_header()),
            pixels_scale_function,
        }
    }
}

impl Default for ZlibHalftoneDecoder {
    fn default() -> Self {
        Self::new(CheckedPixelFormat::RGB888LE)
    }
}

impl PixelsDecoder for ZlibHalftoneDecoder {
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        validate_region(&region, framebuffer)?;

        let mut decompressed_data = WriteBuf::new();
        self.zlib_decompressor.decompress(raw_data, &mut decompressed_data)?;
        let mut cursor = ReadCursor::new(decompressed_data.filled());

        let image_buffer_size = region
            .width
            .div_ceil(ZLIB_HALFTONE_PIXELS_PER_BYTE)
            .checked_mul(region.height)
            .ok_or(Error::FieldTooBig {
                name: "ZlibHalftoneDecoder",
                field: "image_buffer_size",
            })?;

        ensure_size!(name: "ZlibHalftoneDecoder", in: cursor, size: image_buffer_size);

        // The framebuffer stores packed native bytes, so decode into an owned RGB8 scratch and
        // hand it to fill_region_with_pixels, which converts to the native layout.
        let mut sub_image = ImgVec::new(
            vec![RGB8::default(); region.width * region.height],
            region.width,
            region.height,
        );
        let mut sub_image_pixels = sub_image.as_mut();

        for row in sub_image_pixels.rows_mut() {
            let mut row_iter = row.chunks_exact_mut(ZLIB_HALFTONE_PIXELS_PER_BYTE);
            for row_slice in &mut row_iter {
                let data = cursor.read_u8();

                row_slice[0] = ZLIB_HALFTONE_COLOR_PALETTE_BPP32[usize::from(data & FIRST_PIXEL_MASK != 0)];
                row_slice[1] = ZLIB_HALFTONE_COLOR_PALETTE_BPP32[usize::from(data & SECOND_PIXEL_MASK != 0)];
                row_slice[2] = ZLIB_HALFTONE_COLOR_PALETTE_BPP32[usize::from(data & THIRD_PIXEL_MASK != 0)];
                row_slice[3] = ZLIB_HALFTONE_COLOR_PALETTE_BPP32[usize::from(data & FOURTH_PIXEL_MASK != 0)];
                row_slice[4] = ZLIB_HALFTONE_COLOR_PALETTE_BPP32[usize::from(data & FIFTH_PIXEL_MASK != 0)];
                row_slice[5] = ZLIB_HALFTONE_COLOR_PALETTE_BPP32[usize::from(data & SIXTH_PIXEL_MASK != 0)];
                row_slice[6] = ZLIB_HALFTONE_COLOR_PALETTE_BPP32[usize::from(data & SEVENTH_PIXEL_MASK != 0)];
                row_slice[7] = ZLIB_HALFTONE_COLOR_PALETTE_BPP32[usize::from(data & EIGHTH_PIXEL_MASK != 0)];
            }

            if !region.width.is_multiple_of(ZLIB_HALFTONE_PIXELS_PER_BYTE) {
                let mut data = cursor.read_u8();
                let remainder = row_iter.into_remainder();

                for pixel in remainder.iter_mut() {
                    *pixel = ZLIB_HALFTONE_COLOR_PALETTE_BPP32[usize::from(data & 0x80 != 0)];
                    data <<= 1;
                }
            }
        }

        (self.pixels_scale_function)(sub_image_pixels, self.display_pixel_format);

        framebuffer.fill_region_with_pixels(sub_image.as_ref(), region);

        Ok(())
    }
}

pub struct ZlibHalftoneEncoder {
    display_pixel_format: CheckedPixelFormat,
    zlib_compressor: zlib::Compressor,
    pixel_scale_function: PixelScaleFn,
}

impl ZlibHalftoneEncoder {
    pub fn new(display_pixel_format: CheckedPixelFormat) -> Self {
        let pixel_scale_function = if display_pixel_format != CheckedPixelFormat::RGB888LE {
            |pixel, display_pixel_format| scale_pixel(pixel, &display_pixel_format, &CheckedPixelFormat::RGB888LE)
        } else {
            |pixel, _| pixel
        };

        Self {
            display_pixel_format,
            zlib_compressor: zlib::Compressor::new(CompressionConfig::default().with_header()),
            pixel_scale_function,
        }
    }
}

impl Default for ZlibHalftoneEncoder {
    fn default() -> Self {
        Self::new(CheckedPixelFormat::RGB888LE)
    }
}

impl PixelsEncoder for ZlibHalftoneEncoder {
    type Data<'d> = ImgRef<'d, RGB8>;

    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error> {
        if data.buf().is_empty() {
            return Ok(Vec::new());
        }

        let image_buffer_size = data
            .width()
            .div_ceil(ZLIB_HALFTONE_PIXELS_PER_BYTE)
            .checked_mul(data.height())
            .ok_or(Error::FieldTooBig {
                name: "ZlibHalftoneEncoder",
                field: "image_buffer_size",
            })?;

        let mut buf = vec![0; image_buffer_size];
        let mut cursor = WriteCursor::new(&mut buf);

        let color_palette_hash_map: HashMap<RGB8, u8> = ZLIB_HALFTONE_COLOR_PALETTE_BPP32
            .iter()
            .enumerate()
            .map(|(idx, &color)| {
                Ok((
                    color,
                    cast_length!(idx, "color index in palette", "ZlibHalftoneEncoder")?,
                ))
            })
            .collect::<Result<HashMap<_, _>, Error>>()?;

        for row in data.rows() {
            for row_slice in row.chunks(ZLIB_HALFTONE_PIXELS_PER_BYTE) {
                let mut pixels: u8 = 0;
                let mut shift = ZLIB_HALFTONE_PIXELS_PER_BYTE;

                for pixel in row_slice {
                    let mut pixel = *pixel;

                    pixel = (self.pixel_scale_function)(pixel, self.display_pixel_format);

                    let color_idx = color_palette_hash_map.get(&pixel).ok_or_else(|| Error::Other {
                        context: ErrorContext::new("unknown pixel value")
                            .with_reason(format!("unknown pixel value {pixel}")),
                    })?;

                    #[expect(
                        clippy::arithmetic_side_effects,
                        reason = "the initial value of the `shift` is `ZLIB_HALFTONE_PIXELS_PER_BYTE` (8).\
                     Each loop iteration decreases it by 1. In total there are `ZLIB_HALFTONE_PIXELS_PER_BYTE` (8) iterations.\
                     Thus, the value of `shift` can't underflow."
                    )]
                    {
                        shift -= 1;
                    }

                    pixels |= color_idx << shift;
                }

                cursor.write_u8(pixels);
            }
        }

        let mut compressed = WriteBuf::from_vec(Vec::with_capacity(buf.len()));

        self.zlib_compressor.compress(&buf, &mut compressed)?;

        let compressed_size = compressed.filled().len();
        let mut compressed = compressed.into_inner();
        compressed.truncate(compressed_size);

        Ok(compressed)
    }
}
