extern crate alloc;

use alloc::vec::Vec;

use ironvnc_compression::zlib;
use ironvnc_core::{
    BitsPerPixel, CheckedPixelFormat, Error, ErrorContext, ReadCursor, StaticName, WriteBuf, ensure_size,
};
use ironvnc_graphics::{Framebuffer, Img, PixelsDecoder, RGB8, Region, validate_region};
use ironvnc_rfc6143_impl::raw::RawDecoder;

const ZRLE_TILE_SIZE: usize = 64;

/// ZRLE (Zlib Run-Length Encoding) decoder.
///
/// Uses its own persistent zlib stream (not shared with Zlib encoding).
///
/// [rfbproto ZRLE](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zrle-encoding)
#[derive(Debug)]
pub struct ZrleDecoder {
    raw_decoder: RawDecoder,
    source_pixel_format: CheckedPixelFormat,
    cpixel: CpixelLayout,
    zlib_decompressor: zlib::Decompressor,
    zlib_buf: Vec<u8>,
    /// Scratch buffer for one tile of RGB pixels (row-major).
    tile_pixels: Vec<RGB8>,
}

impl ZrleDecoder {
    pub fn new(pixel_format: CheckedPixelFormat) -> Self {
        let cpixel = CpixelLayout::from_pixel_format(pixel_format);
        Self {
            raw_decoder: RawDecoder::new(pixel_format),
            source_pixel_format: pixel_format,
            cpixel,
            zlib_decompressor: zlib::Decompressor::new(zlib::DecompressionConfig::default().with_header()),
            zlib_buf: Vec::with_capacity(4096),
            tile_pixels: Vec::with_capacity(ZRLE_TILE_SIZE * ZRLE_TILE_SIZE),
        }
    }

    fn decode_cpixel(&self, src: &mut ReadCursor<'_>) -> Result<RGB8, Error> {
        ensure_size!(in: src, size: self.cpixel.size);
        if self.cpixel.size == 3 {
            // Compact CPIXEL: the three least- or most-significant bytes of PIXEL.
            // Rebuild a full 32-bit wire PIXEL and reuse RawDecoder.
            let c = src.read_slice(3);
            let mut pixel_bytes = [0u8; 4];
            match (self.cpixel.least_significant, self.source_pixel_format.big_endian()) {
                // LS 3 bytes of the pixel value: pad is the MSB on the wire for BE, LSB for LE.
                (true, true) => {
                    pixel_bytes[1] = c[0];
                    pixel_bytes[2] = c[1];
                    pixel_bytes[3] = c[2];
                }
                (true, false) => {
                    pixel_bytes[0] = c[0];
                    pixel_bytes[1] = c[1];
                    pixel_bytes[2] = c[2];
                }
                // MS 3 bytes of the pixel value: pad is the LSB on the wire for BE, MSB for LE.
                (false, true) => {
                    pixel_bytes[0] = c[0];
                    pixel_bytes[1] = c[1];
                    pixel_bytes[2] = c[2];
                }
                (false, false) => {
                    pixel_bytes[1] = c[0];
                    pixel_bytes[2] = c[1];
                    pixel_bytes[3] = c[2];
                }
            }
            let mut cursor = ReadCursor::new(&pixel_bytes);
            Ok(self.raw_decoder.decode_pixel(&mut cursor))
        } else {
            Ok(self.raw_decoder.decode_pixel(src))
        }
    }

    fn read_rle_length(src: &mut ReadCursor<'_>) -> Result<usize, Error> {
        // length = sum(bytes) + 1, continue while byte == 255
        let mut length = 0usize;
        loop {
            ensure_size!(in: src, size: 1);
            let b = usize::from(src.read_u8());
            length = length.checked_add(b).ok_or_else(|| Error::Other {
                context: ErrorContext::new("ZRLE").with_reason("rle length overflow"),
            })?;
            if b != 255 {
                break;
            }
        }
        length.checked_add(1).ok_or_else(|| Error::Other {
            context: ErrorContext::new("ZRLE").with_reason("rle length overflow"),
        })
    }

    fn decode_raw_tile(
        &self,
        src: &mut ReadCursor<'_>,
        tile_width: usize,
        tile_height: usize,
        out: &mut [RGB8],
    ) -> Result<(), Error> {
        let n = tile_width.checked_mul(tile_height).ok_or_else(|| Error::Other {
            context: ErrorContext::new("ZRLE").with_reason("tile size overflow"),
        })?;
        for pixel in out.iter_mut().take(n) {
            *pixel = self.decode_cpixel(src)?;
        }
        Ok(())
    }

    fn decode_solid_tile(
        &self,
        src: &mut ReadCursor<'_>,
        tile_width: usize,
        tile_height: usize,
        out: &mut [RGB8],
    ) -> Result<(), Error> {
        let color = self.decode_cpixel(src)?;
        let n = tile_width * tile_height;
        out[..n].fill(color);
        Ok(())
    }

    fn decode_palette_tile(
        &self,
        src: &mut ReadCursor<'_>,
        palette_size: usize,
        tile_width: usize,
        tile_height: usize,
        out: &mut [RGB8],
    ) -> Result<(), Error> {
        let mut palette = [RGB8 { r: 0, g: 0, b: 0 }; 16];
        for entry in palette.iter_mut().take(palette_size) {
            *entry = self.decode_cpixel(src)?;
        }

        let bits_per_index = bits_per_palette_index(palette_size);
        let mask = (1usize << bits_per_index) - 1;

        let mut encoded = 0usize;
        let mut out_idx = 0usize;

        for _y in 0..tile_height {
            // Each packed row starts on a fresh byte.
            let mut bits_remaining = 0usize;

            for _x in 0..tile_width {
                if bits_remaining < bits_per_index {
                    ensure_size!(in: src, size: 1);
                    encoded = usize::from(src.read_u8());
                    bits_remaining = 8;
                }

                bits_remaining -= bits_per_index;
                let index = (encoded >> bits_remaining) & mask;
                if index >= palette_size {
                    return Err(Error::Other {
                        context: ErrorContext::new("ZRLE")
                            .with_reason(format!("palette index {index} >= palette size {palette_size}")),
                    });
                }
                out[out_idx] = palette[index];
                out_idx += 1;
            }
        }

        Ok(())
    }

    fn decode_rle_tile(&self, src: &mut ReadCursor<'_>, tile_pixels: usize, out: &mut [RGB8]) -> Result<(), Error> {
        let mut idx = 0usize;
        while idx < tile_pixels {
            let color = self.decode_cpixel(src)?;
            let length = Self::read_rle_length(src)?;
            if idx.checked_add(length).is_none_or(|end| end > tile_pixels) {
                return Err(Error::Other {
                    context: ErrorContext::new("ZRLE").with_reason("plain RLE run exceeds tile size"),
                });
            }
            for _ in 0..length {
                out[idx] = color;
                idx += 1;
            }
        }
        Ok(())
    }

    fn decode_palette_rle_tile(
        &self,
        src: &mut ReadCursor<'_>,
        palette_size: usize,
        tile_pixels: usize,
        out: &mut [RGB8],
    ) -> Result<(), Error> {
        let mut palette = [RGB8 { r: 0, g: 0, b: 0 }; 127];
        for entry in palette.iter_mut().take(palette_size) {
            *entry = self.decode_cpixel(src)?;
        }

        let mut idx = 0usize;
        while idx < tile_pixels {
            ensure_size!(in: src, size: 1);
            let mut index = usize::from(src.read_u8());
            let length = if index >= 128 {
                index -= 128;
                Self::read_rle_length(src)?
            } else {
                1
            };

            if index >= palette_size {
                return Err(Error::Other {
                    context: ErrorContext::new("ZRLE")
                        .with_reason(format!("palette RLE index {index} >= palette size {palette_size}")),
                });
            }
            if idx.checked_add(length).is_none_or(|end| end > tile_pixels) {
                return Err(Error::Other {
                    context: ErrorContext::new("ZRLE").with_reason("palette RLE run exceeds tile size"),
                });
            }

            let color = palette[index];
            for _ in 0..length {
                out[idx] = color;
                idx += 1;
            }
        }
        Ok(())
    }
}

impl PixelsDecoder for ZrleDecoder {
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        validate_region(&region, framebuffer)?;

        // Decompress zlib payload (length tag already stripped by Encoding::unpack_payload).
        let mut zlib_buf = WriteBuf::from_vec(core::mem::take(&mut self.zlib_buf));
        if let Err(e) = self.zlib_decompressor.decompress(raw_data, &mut zlib_buf) {
            self.zlib_buf = zlib_buf.into_inner();
            return Err(e);
        }
        let decompressed = zlib_buf.filled().to_vec();
        self.zlib_buf = zlib_buf.into_inner();

        let mut src = ReadCursor::new(&decompressed);

        // Take the scratch buffer out so tile helpers can borrow `self` immutably
        // while mutating the pixel scratch independently.
        let mut tile_pixels = core::mem::take(&mut self.tile_pixels);

        let mut y = region.top;
        let max_y = region.top + region.height;
        let max_x = region.left + region.width;

        let decode_result = (|| -> Result<(), Error> {
            while y < max_y {
                let tile_height = usize::min(ZRLE_TILE_SIZE, max_y - y);
                let mut x = region.left;

                while x < max_x {
                    let tile_width = usize::min(ZRLE_TILE_SIZE, max_x - x);
                    let tile_pixel_count = tile_width * tile_height;

                    tile_pixels.clear();
                    tile_pixels.resize(tile_pixel_count, RGB8 { r: 0, g: 0, b: 0 });

                    ensure_size!(in: src, size: 1);
                    let subencoding = src.read_u8();

                    match subencoding {
                        0 => self.decode_raw_tile(&mut src, tile_width, tile_height, &mut tile_pixels)?,
                        1 => self.decode_solid_tile(&mut src, tile_width, tile_height, &mut tile_pixels)?,
                        2..=16 => self.decode_palette_tile(
                            &mut src,
                            usize::from(subencoding),
                            tile_width,
                            tile_height,
                            &mut tile_pixels,
                        )?,
                        128 => self.decode_rle_tile(&mut src, tile_pixel_count, &mut tile_pixels)?,
                        130..=255 => self.decode_palette_rle_tile(
                            &mut src,
                            usize::from(subencoding) - 128,
                            tile_pixel_count,
                            &mut tile_pixels,
                        )?,
                        other => {
                            return Err(Error::Other {
                                context: ErrorContext::new("ZRLE").with_reason(format!("invalid subencoding {other}")),
                            });
                        }
                    }

                    let tile = Region {
                        left: x,
                        top: y,
                        width: tile_width,
                        height: tile_height,
                    };
                    framebuffer.fill_region_with_pixels(Img::new(&tile_pixels, tile_width, tile_height), tile);

                    x += tile_width;
                }

                y += tile_height;
            }

            Ok(())
        })();

        self.tile_pixels = tile_pixels;
        decode_result
    }
}

impl StaticName for ZrleDecoder {
    const NAME: &'static str = "ZrleDecoder";
}

/// Wire size and significance of ZRLE CPIXEL for a pixel format.
///
/// Per rfbproto / RFC 6143: CPIXEL equals PIXEL, except when bpp is 32, depth ≤ 24, and all
/// colour bits fit in either the least-significant or most-significant 3 bytes of the 32-bit
/// PIXEL value. In that case CPIXEL is those 3 bytes (TigerVNC prefers LS when both fit).
#[derive(Debug, Clone, Copy)]
struct CpixelLayout {
    size: usize,
    /// When `size == 3`, whether CPIXEL carries the least-significant 3 bytes of PIXEL.
    least_significant: bool,
}

impl CpixelLayout {
    fn from_pixel_format(pf: CheckedPixelFormat) -> Self {
        let full = Self {
            size: usize::from(pf.bytes_per_pixel()),
            least_significant: true,
        };

        if pf.bits_per_pixel() != BitsPerPixel::Bpp32 || pf.depth() > 24 {
            return full;
        }

        let max_pixel = (u32::from(pf.red_max()) << pf.red_shift())
            | (u32::from(pf.green_max()) << pf.green_shift())
            | (u32::from(pf.blue_max()) << pf.blue_shift());
        let fits_ls_3_bytes = max_pixel < (1 << 24);
        let fits_ms_3_bytes = (max_pixel & 0xff) == 0;

        if !fits_ls_3_bytes && !fits_ms_3_bytes {
            return full;
        }

        // Prefer least-significant packing when both fit (matches TigerVNC).
        Self {
            size: 3,
            least_significant: fits_ls_3_bytes,
        }
    }
}

fn bits_per_palette_index(palette_size: usize) -> usize {
    if palette_size <= 2 {
        1
    } else if palette_size <= 4 {
        2
    } else {
        4
    }
}
