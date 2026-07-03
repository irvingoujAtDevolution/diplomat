use std::collections::HashMap;

use ironvnc_compression::zlib;
use ironvnc_compression::zlib::{CompressionConfig, DecompressionConfig};
use ironvnc_core::{
    CheckedPixelFormat, Error, ErrorContext, ReadCursor, WriteBuf, WriteCursor, cast_length, ensure_size,
};
use ironvnc_graphics::{
    COLOR_DARK, COLOR_GRAY1, COLOR_GRAY2, COLOR_GRAY3, COLOR_GRAY4, COLOR_GRAY5, COLOR_GRAY6, COLOR_GRAY7, COLOR_GRAY8,
    COLOR_GRAY9, COLOR_GRAY10, COLOR_GRAY11, COLOR_GRAY12, COLOR_GRAY13, COLOR_GRAY14, COLOR_WHITE, Framebuffer,
    ImgRef, ImgRefMut, ImgVec, PixelsDecoder, PixelsEncoder, Region, scale_pixel, validate_region,
};
use rgb::RGB8;

use crate::graphics::PixelsScaleFn;

pub const ZLIB_16GRAY_COLOR_PALETTE_BPP32: [RGB8; 16] = [
    COLOR_DARK,
    COLOR_GRAY1,
    COLOR_GRAY2,
    COLOR_GRAY3,
    COLOR_GRAY4,
    COLOR_GRAY5,
    COLOR_GRAY6,
    COLOR_GRAY7,
    COLOR_GRAY8,
    COLOR_GRAY9,
    COLOR_GRAY10,
    COLOR_GRAY11,
    COLOR_GRAY12,
    COLOR_GRAY13,
    COLOR_GRAY14,
    COLOR_WHITE,
];

const BITS_PER_BYTE: usize = 8;
const ZLIB_16GRAY_PIXELS_PER_BYTE: usize = 2;
const BITS_PER_PIXEL: usize = BITS_PER_BYTE / ZLIB_16GRAY_PIXELS_PER_BYTE;

const FIRST_PIXEL_SHIFT: usize = 4;
const SECOND_PIXEL_MASK: u8 = 0xF;

pub struct Zlib16GrayDecoder {
    display_pixel_format: CheckedPixelFormat,
    zlib_decompressor: zlib::Decompressor,
    pixels_scale_function: PixelsScaleFn,
}

impl Zlib16GrayDecoder {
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
            zlib_decompressor: zlib::Decompressor::new(DecompressionConfig::default().with_header()),
            pixels_scale_function,
        }
    }
}

impl Default for Zlib16GrayDecoder {
    fn default() -> Self {
        Self::new(CheckedPixelFormat::RGB888LE)
    }
}

impl PixelsDecoder for Zlib16GrayDecoder {
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        validate_region(&region, framebuffer)?;

        let mut decompressed_data = WriteBuf::new();
        self.zlib_decompressor.decompress(raw_data, &mut decompressed_data)?;
        let mut cursor = ReadCursor::new(decompressed_data.filled());

        let image_buffer_size = region
            .width
            .div_ceil(ZLIB_16GRAY_PIXELS_PER_BYTE)
            .checked_mul(region.height)
            .ok_or(Error::FieldTooBig {
                name: "Zlib16GrayDecoder",
                field: "image_buffer_size",
            })?;

        ensure_size!(name: "Zlib16GrayDecoder", in: cursor, size: image_buffer_size);

        // The framebuffer stores packed native bytes, so decode into an owned RGB8 scratch and
        // hand it to fill_region_with_pixels, which converts to the native layout.
        let mut sub_image = ImgVec::new(
            vec![RGB8::default(); region.width * region.height],
            region.width,
            region.height,
        );
        let mut sub_image_pixels = sub_image.as_mut();

        for row in sub_image_pixels.rows_mut() {
            let mut row_iter = row.chunks_exact_mut(ZLIB_16GRAY_PIXELS_PER_BYTE);
            for row_slice in &mut row_iter {
                let data = cursor.read_u8();

                row_slice[0] = ZLIB_16GRAY_COLOR_PALETTE_BPP32[usize::from(data >> FIRST_PIXEL_SHIFT)];
                row_slice[1] = ZLIB_16GRAY_COLOR_PALETTE_BPP32[usize::from(data & SECOND_PIXEL_MASK)];
            }

            if !region.width.is_multiple_of(ZLIB_16GRAY_PIXELS_PER_BYTE) {
                let data = cursor.read_u8();
                let remainder = row_iter.into_remainder();

                // Remainder will always contain one element.
                remainder[0] = ZLIB_16GRAY_COLOR_PALETTE_BPP32[usize::from(data >> FIRST_PIXEL_SHIFT)];
            }
        }

        (self.pixels_scale_function)(sub_image_pixels, self.display_pixel_format);

        framebuffer.fill_region_with_pixels(sub_image.as_ref(), region);

        Ok(())
    }
}

pub struct Zlib16GrayEncoder {
    zlib_compressor: zlib::Compressor,
}

impl Default for Zlib16GrayEncoder {
    fn default() -> Self {
        Self {
            zlib_compressor: zlib::Compressor::new(CompressionConfig::default().with_header()),
        }
    }
}

impl PixelsEncoder for Zlib16GrayEncoder {
    type Data<'d> = ImgRef<'d, RGB8>;

    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error> {
        if data.buf().is_empty() {
            return Ok(Vec::new());
        }

        let image_buffer_size = data
            .width()
            .div_ceil(ZLIB_16GRAY_PIXELS_PER_BYTE)
            .checked_mul(data.height())
            .ok_or(Error::FieldTooBig {
                name: "ZlibHalftoneEncoder",
                field: "image_buffer_size",
            })?;

        let mut buf = vec![0; image_buffer_size];
        let mut cursor = WriteCursor::new(&mut buf);

        let color_palette_hash_map: HashMap<RGB8, u8> = ZLIB_16GRAY_COLOR_PALETTE_BPP32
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
            for row_slice in row.chunks(ZLIB_16GRAY_PIXELS_PER_BYTE) {
                let mut pixels: u8 = 0;
                let mut shift = BITS_PER_BYTE;

                for pixel in row_slice {
                    let color_idx = color_palette_hash_map.get(pixel).ok_or_else(|| Error::Other {
                        context: ErrorContext::new("unknown pixel value")
                            .with_reason(format!("unknown pixel value {pixel}")),
                    })?;

                    #[expect(
                        clippy::arithmetic_side_effects,
                        reason = "the initial value of the `shift` is `BITS_PER_BYTE` (8).\
                     Each loop iteration decreases it by `BITS_PER_PIXEL` (4). In total there are `ZLIB_16GRAY_PIXELS_PER_BYTE` (2) iterations.\
                     Thus, the value of `shift` can't underflow."
                    )]
                    {
                        shift -= BITS_PER_PIXEL;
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
