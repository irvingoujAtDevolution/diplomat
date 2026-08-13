extern crate alloc;

use alloc::vec::Vec;

use ironvnc_compression::zlib;
use ironvnc_core::{CheckedPixelFormat, Error, ErrorContext, ReadCursor, StaticName, WriteBuf, ensure_size};
use ironvnc_graphics::{
    BE, DecodePixelFn, Framebuffer, Img, LE, PixelsDecoder, RGB8, Region, decode_pixel_from_bytes,
    decode_pixel_from_bytes_scaled, get_decode_pixel_fn, validate_region,
};
use ironvnc_rfbext_pdu::encoding::{Zrle, ZrleSubencoding};
use tracing::debug;

/// ZRLE (Zlib Run-Length Encoding) decoder.
///
/// Uses its own persistent zlib stream (not shared with Zlib encoding).
///
/// [rfbproto ZRLE](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zrle-encoding)
#[derive(Debug)]
pub struct ZrleDecoder {
    pixel_from_bytes_fn: DecodePixelFn,
    bpp: u8,
    source_pixel_format: CheckedPixelFormat,
    display_pixel_format: CheckedPixelFormat,
    zlib_decompressor: zlib::Decompressor,
    zlib_buf: WriteBuf,
    /// Scratch buffer for one tile of RGB pixels (row-major).
    // TODO: It can be just an array, but the performance difference needs to be measured.
    tile_pixels: Vec<RGB8>,
}

impl ZrleDecoder {
    pub fn new_with_display_pixel_format(
        source_pixel_format: CheckedPixelFormat,
        display_pixel_format: CheckedPixelFormat,
    ) -> Self {
        let bpp = Zrle::bytes_per_pixel(&source_pixel_format);
        debug!("ZRLE decoder using {bpp} bytes per pixel");

        let pixel_from_bytes_fn = if bpp == 3 {
            // CPIXEL: 3-byte compressed pixel.
            // The padding byte position depends on whether the color bits occupy the least-significant
            // or most-significant 3 bytes of the original 32-bit pixel value.
            let is_ls3b = is_cpixel_least_significant(&source_pixel_format);
            match (
                source_pixel_format.is_color_depth_different(&display_pixel_format),
                is_ls3b,
                source_pixel_format.big_endian(),
            ) {
                // LS3B, BE: pad at MSB → [0, b0, b1, b2]
                (true, true, true) => |source_pixel_format: &CheckedPixelFormat,
                                       display_pixel_format: &CheckedPixelFormat,
                                       src: &mut ReadCursor<'_>|
                 -> RGB8 {
                    let bytes = src.read_slice(usize::from(Zrle::CPIXEL_SIZE));
                    decode_pixel_from_bytes_scaled::<4, u32, BE>(
                        source_pixel_format,
                        display_pixel_format,
                        [0, bytes[0], bytes[1], bytes[2]],
                    )
                },
                // LS3B, LE: pad at MSB → [b0, b1, b2, 0]
                (true, true, false) => |source_pixel_format: &CheckedPixelFormat,
                                        display_pixel_format: &CheckedPixelFormat,
                                        src: &mut ReadCursor<'_>|
                 -> RGB8 {
                    let bytes = src.read_slice(usize::from(Zrle::CPIXEL_SIZE));
                    decode_pixel_from_bytes_scaled::<4, u32, LE>(
                        source_pixel_format,
                        display_pixel_format,
                        [bytes[0], bytes[1], bytes[2], 0],
                    )
                },
                // MS3B, BE: pad at LSB → [b0, b1, b2, 0]
                (true, false, true) => |source_pixel_format: &CheckedPixelFormat,
                                        display_pixel_format: &CheckedPixelFormat,
                                        src: &mut ReadCursor<'_>|
                 -> RGB8 {
                    let bytes = src.read_slice(usize::from(Zrle::CPIXEL_SIZE));
                    decode_pixel_from_bytes_scaled::<4, u32, BE>(
                        source_pixel_format,
                        display_pixel_format,
                        [bytes[0], bytes[1], bytes[2], 0],
                    )
                },
                // MS3B, LE: pad at LSB → [0, b0, b1, b2]
                (true, false, false) => |source_pixel_format: &CheckedPixelFormat,
                                         display_pixel_format: &CheckedPixelFormat,
                                         src: &mut ReadCursor<'_>|
                 -> RGB8 {
                    let bytes = src.read_slice(usize::from(Zrle::CPIXEL_SIZE));
                    decode_pixel_from_bytes_scaled::<4, u32, LE>(
                        source_pixel_format,
                        display_pixel_format,
                        [0, bytes[0], bytes[1], bytes[2]],
                    )
                },
                // LS3B, BE (no scaling)
                (false, true, true) => |source_pixel_format: &CheckedPixelFormat,
                                        _: &CheckedPixelFormat,
                                        src: &mut ReadCursor<'_>|
                 -> RGB8 {
                    let bytes = src.read_slice(usize::from(Zrle::CPIXEL_SIZE));
                    decode_pixel_from_bytes::<4, u32, BE>(source_pixel_format, [0, bytes[0], bytes[1], bytes[2]])
                },
                // LS3B, LE (no scaling)
                (false, true, false) => |source_pixel_format: &CheckedPixelFormat,
                                         _: &CheckedPixelFormat,
                                         src: &mut ReadCursor<'_>|
                 -> RGB8 {
                    let bytes = src.read_slice(usize::from(Zrle::CPIXEL_SIZE));
                    decode_pixel_from_bytes::<4, u32, LE>(source_pixel_format, [bytes[0], bytes[1], bytes[2], 0])
                },
                // MS3B, BE (no scaling)
                (false, false, true) => |source_pixel_format: &CheckedPixelFormat,
                                         _: &CheckedPixelFormat,
                                         src: &mut ReadCursor<'_>|
                 -> RGB8 {
                    let bytes = src.read_slice(usize::from(Zrle::CPIXEL_SIZE));
                    decode_pixel_from_bytes::<4, u32, BE>(source_pixel_format, [bytes[0], bytes[1], bytes[2], 0])
                },
                // MS3B, LE (no scaling)
                (false, false, false) => |source_pixel_format: &CheckedPixelFormat,
                                          _: &CheckedPixelFormat,
                                          src: &mut ReadCursor<'_>|
                 -> RGB8 {
                    let bytes = src.read_slice(usize::from(Zrle::CPIXEL_SIZE));
                    decode_pixel_from_bytes::<4, u32, LE>(source_pixel_format, [0, bytes[0], bytes[1], bytes[2]])
                },
            }
        } else {
            get_decode_pixel_fn(&source_pixel_format, &display_pixel_format)
        };

        Self {
            bpp,
            pixel_from_bytes_fn,
            source_pixel_format,
            display_pixel_format,
            zlib_decompressor: zlib::Decompressor::new(zlib::DecompressionConfig::default().with_header()),
            zlib_buf: WriteBuf::from_vec(Vec::with_capacity(Zrle::TILE_SIZE * Zrle::TILE_SIZE)),
            tile_pixels: Vec::with_capacity(Zrle::TILE_SIZE * Zrle::TILE_SIZE),
        }
    }

    pub fn new(source_pixel_format: CheckedPixelFormat) -> Self {
        Self::new_with_display_pixel_format(source_pixel_format, CheckedPixelFormat::RGB888LE)
    }

    fn read_rle_length(src: &mut ReadCursor<'_>) -> Result<usize, Error> {
        // The length is represented as one or more bytes.
        // The length is calculated as one more than the sum of all the bytes representing the length.
        // Any byte value other than 255 indicates the final byte.
        //
        // Reference: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zrle-encoding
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
        // Raw pixel data. width * height pixel values follow (where width and height are the width and height of the tile).
        //
        // Reference: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zrle-encoding
        let n = tile_width.checked_mul(tile_height).ok_or_else(|| Error::Other {
            context: ErrorContext::new("ZRLE").with_reason("tile size overflow"),
        })?;
        ensure_size!(in: src, size: usize::from(self.bpp) * n);
        for pixel in out.iter_mut().take(n) {
            *pixel = (self.pixel_from_bytes_fn)(&self.source_pixel_format, &self.display_pixel_format, src);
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
        // A solid tile consisting of a single colour.
        //
        // Reference: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zrle-encoding
        ensure_size!(in: src, size: usize::from(self.bpp));
        let color = (self.pixel_from_bytes_fn)(&self.source_pixel_format, &self.display_pixel_format, src);
        let n = tile_width * tile_height;
        out[..n].fill(color);
        Ok(())
    }

    fn decode_palette_tile(
        &self,
        src: &mut ReadCursor<'_>,
        palette_size: u8,
        tile_width: usize,
        tile_height: usize,
        out: &mut [RGB8],
    ) -> Result<(), Error> {
        // Packed palette types. Followed by the palette, consisting of paletteSize (=*subencoding*)
        // pixel values. Then the packed pixels follow, each pixel represented as a bit field yielding
        // an index into the palette (0 meaning the first palette entry). For paletteSize 2,
        // a 1-bit field is used, for paletteSize 3 or 4 a 2-bit field is used and for paletteSize
        // from 5 to 16 a 4-bit field is used. For tiles not a multiple of 8, 4 or 2 pixels wide
        // (as appropriate), padding bits are used to align each row to an exact number of bytes.
        //
        // Reference: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zrle-encoding
        let mut palette = [RGB8::default(); 16];
        ensure_size!(in: src, size: usize::from(self.bpp) * usize::from(palette_size));
        for entry in palette.iter_mut().take(usize::from(palette_size)) {
            *entry = (self.pixel_from_bytes_fn)(&self.source_pixel_format, &self.display_pixel_format, src);
        }

        let bits_per_index = usize::from(bits_per_palette_index(palette_size));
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
                if index >= usize::from(palette_size) {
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
        // Plain RLE. Consists of a number of runs, repeated until the tile is done.
        // Runs may continue from the end of one row to the beginning of the next.
        // Each run is a represented by a single pixel value followed by the length of the run.
        //
        // Reference: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zrle-encoding
        let mut idx = 0usize;
        while idx < tile_pixels {
            ensure_size!(in: src, size: usize::from(self.bpp));
            let color = (self.pixel_from_bytes_fn)(&self.source_pixel_format, &self.display_pixel_format, src);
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
        palette_size: u8,
        tile_pixels: usize,
        out: &mut [RGB8],
    ) -> Result<(), Error> {
        // Palette RLE. Followed by the palette, consisting of paletteSize = (subencoding - 128)
        // pixel value. Consists of a number of runs, repeated until the tile is done.
        // A run of length one is represented simply by a palette index.
        // A run of length more than one is represented by a palette index with the top bit set,
        // followed by the length of the run as for plain RLE.
        //
        // Reference: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zrle-encoding
        let mut palette = [RGB8::default(); 127];
        ensure_size!(in: src, size: usize::from(self.bpp) * usize::from(palette_size));
        for entry in palette.iter_mut().take(usize::from(palette_size)) {
            *entry = (self.pixel_from_bytes_fn)(&self.source_pixel_format, &self.display_pixel_format, src);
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

            if index >= usize::from(palette_size) {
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
        self.zlib_buf.clear();
        self.zlib_decompressor.decompress(raw_data, &mut self.zlib_buf)?;
        let mut src = ReadCursor::new(self.zlib_buf.filled());

        // Take the scratch buffer out so tile helpers can borrow `self` immutably
        // while mutating the pixel scratch independently.
        let mut tile_pixels = core::mem::take(&mut self.tile_pixels);
        tile_pixels.clear();

        let mut y = region.top;
        let mut x = region.left;
        let max_y = region.top + region.height;
        let max_x = region.left + region.width;

        let decode_result = (|| -> Result<(), Error> {
            while x < max_x && y < max_y {
                // The zlibData when uncompressed represents tiles of 64x64 pixels in left-to-right,
                // top-to-bottom order, similar to hextile. If the width of the rectangle is not an
                // exact multiple of 64 then the width of the last tile in each row is smaller, and
                // if the height of the rectangle is not an exact multiple of 64 then the height of
                // each tile in the final row is smaller.
                //
                // Reference: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zrle-encoding
                let tile_height = usize::min(Zrle::TILE_SIZE, max_y - y);
                let tile_width = usize::min(Zrle::TILE_SIZE, max_x - x);

                let tile_pixel_count = tile_width * tile_height;

                tile_pixels.resize(tile_pixel_count, RGB8::default());

                // Each tile begins with a subencoding type byte. The top bit of this byte is set
                // if the tile has been run-length encoded, clear otherwise. The bottom seven bits
                // indicate the size of the palette used: zero means no palette, one means that the
                // tile is of a single colour, 2 to 127 indicate a palette of that size.
                //
                // Reference: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zrle-encoding
                ensure_size!(in: src, size: 1);
                let subencoding = ZrleSubencoding::try_from(src.read_u8())?;

                match subencoding {
                    ZrleSubencoding::Raw => {
                        self.decode_raw_tile(&mut src, tile_width, tile_height, &mut tile_pixels)?
                    }
                    ZrleSubencoding::Solid => {
                        self.decode_solid_tile(&mut src, tile_width, tile_height, &mut tile_pixels)?
                    }
                    ZrleSubencoding::Packed(palette_size) => {
                        self.decode_palette_tile(&mut src, palette_size, tile_width, tile_height, &mut tile_pixels)?
                    }
                    ZrleSubencoding::Plain => self.decode_rle_tile(&mut src, tile_pixel_count, &mut tile_pixels)?,
                    ZrleSubencoding::Palette(palette_size) => {
                        self.decode_palette_rle_tile(&mut src, palette_size, tile_pixel_count, &mut tile_pixels)?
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
                if x >= max_x {
                    y += tile_height;

                    if y < max_y {
                        x = region.left;
                    }
                }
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

fn bits_per_palette_index(palette_size: u8) -> u8 {
    if palette_size <= 2 {
        1
    } else if palette_size <= 4 {
        2
    } else {
        4
    }
}

/// Returns `true` when the 3-byte CPIXEL carries the least-significant 3 bytes of the
/// 32-bit pixel value. Returns `false` when it carries the most-significant 3 bytes.
///
/// When both packings are possible, LS3B is preferred (matching TigerVNC convention).
///
/// # Panics
///
/// Must only be called when [`Zrle::bytes_per_pixel`] returns 3.
fn is_cpixel_least_significant(pixel_format: &CheckedPixelFormat) -> bool {
    let max_pixel = (u32::from(pixel_format.red_max()) << pixel_format.red_shift())
        | (u32::from(pixel_format.green_max()) << pixel_format.green_shift())
        | (u32::from(pixel_format.blue_max()) << pixel_format.blue_shift());

    // Prefer LS when both fit (TigerVNC convention).
    max_pixel < (1 << 24)
}
