#![doc = include_str!("../README.md")]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

#[macro_use]
extern crate tracing;

cfg_if::cfg_if! {
   if #[cfg(feature = "internal")] {
        pub mod constants;
        pub mod derived_table;
        pub mod golomb_rice;
        pub mod misc;
        pub mod update_type;
        pub mod ycbcr;
        pub mod cache;
    } else {
        mod cache;
        mod constants;
        mod derived_table;
        mod golomb_rice;
        mod update_type;
        mod ycbcr;
        mod misc;
    }
}

use alloc::vec::Vec;
use alloc::{format, vec};
use core::cmp;
use core::fmt::Debug;

use bitreader::BitReader;
use constants::{MVS_CHROMINANCE_QUANTIZATION, MVS_LUMINANCE_QUANTIZATION};
use derived_table::DerivedTable;
use ironvnc_core::{cast_int, ensure_size, Decode, Error, ErrorContext, FindLength, ReadCursor};
use ironvnc_graphics::{Framebuffer, Img, ImgExt, ImgRef, PixelsDecoder, Region, COLOR_DARK, COLOR_WHITE, RGB8};
use wide::i16x8;

use crate::cache::MvsCache;
use crate::constants::MVS_JPEG_TRANSPOSE_ORDER;
use crate::golomb_rice::{expand_ac_rice_high, expand_ac_rice_low, expand_ac_special, expand_dc_rice};
use crate::misc::{i16x8_array_from_slice, MVS_TILE_SIZE};
use crate::update_type::{
    MvsPartialHeader, MvsPrimaryHeader, MvsQuantizationHeader, MvsUpdateType, PartialTileType, PrimaryTileType,
};
use crate::ycbcr::{ycc2_67bit_to_rgb, SimdConstants, YCbCr};

const MVS_PRIMARY_END_MARKER: u8 = 0x6D;
const MVS_PARTIAL_END_MARKER: u32 = 0x6D7673;

const MVS_HIGH_QUALITY_COUNT: u8 = 15;

macro_rules! check_bitreader {
    ($result:expr, $context:expr) => {{
        $result.map_err(|err| ironvnc_core::Error::Other {
            context: ironvnc_core::ErrorContext::new($context).with_reason(alloc::string::ToString::to_string(&err)),
        })?
    }};
    ($result:expr) => {{
        check_bitreader!($result, "BitReader failed")
    }};
}

pub(crate) use check_bitreader;

use crate::misc::{create_multiplier_table, Tile};

#[derive(Debug, Copy, Clone)]
struct PendingResizeCtx {
    width: usize,
    height: usize,
    is_global_screen: bool,
}

#[derive(Debug)]
pub struct MvsDecoder {
    cache: MvsCache,
    watch_for_cache_entries_shift: bool,
    next_cache_index_before_reset: usize,
    seq_id: usize,
    tiles: Vec<TileContext>,
    tiles_per_row: usize,
    luminance_quant: [i16x8; 8],
    chrominance_quant: [i16x8; 8],
    huff_derived_table: DerivedTable,
    simd_constants: SimdConstants,
    pending_resize: Option<PendingResizeCtx>,
}

impl MvsDecoder {
    pub fn new(width: usize, height: usize) -> Result<Self, Error> {
        if width == 0 || height == 0 {
            return Err(Error::Other {
                context: ErrorContext::new("invalid width or height")
                    .with_reason(format!("width: {width}, height: {height}")),
            });
        }

        let tiles_per_row = (width + 7) / MVS_TILE_SIZE;
        let tiles_per_col = (height + 7) / MVS_TILE_SIZE;

        let luminance_quant = i16x8_array_from_slice(&create_multiplier_table(&MVS_LUMINANCE_QUANTIZATION)[64..]);
        let chrominance_quant = i16x8_array_from_slice(&create_multiplier_table(&MVS_CHROMINANCE_QUANTIZATION)[64..]);

        Ok(MvsDecoder {
            cache: MvsCache::new(),
            watch_for_cache_entries_shift: false,
            next_cache_index_before_reset: 0,
            seq_id: 0,
            tiles: vec![TileContext::new(); tiles_per_row * tiles_per_col],
            tiles_per_row,
            luminance_quant,
            chrominance_quant,
            huff_derived_table: DerivedTable::new()?,
            simd_constants: SimdConstants::new(),
            pending_resize: None,
        })
    }

    pub fn reset(&mut self, width: usize, height: usize) -> Result<(), Error> {
        if width == 0 || height == 0 {
            return Err(Error::Other {
                context: ErrorContext::new("invalid width or height")
                    .with_reason(format!("width: {width}, height: {height}")),
            });
        }

        let tiles_per_row = (width + 7) / MVS_TILE_SIZE;
        let tiles_per_col = (height + 7) / MVS_TILE_SIZE;

        self.tiles.clear();
        self.tiles.resize(tiles_per_row * tiles_per_col, TileContext::new());
        self.tiles_per_row = tiles_per_row;

        self.cache.set_next_cache_index(self.next_cache_index_before_reset);
        self.watch_for_cache_entries_shift = true;

        Ok(())
    }

    pub fn pending_resize(&mut self, width: usize, height: usize, is_global_screen: bool) -> Result<(), Error> {
        self.pending_resize = Some(PendingResizeCtx {
            width,
            height,
            is_global_screen,
        });
        debug!(?width, ?height, ?is_global_screen, "Expecting a resize");
        // We need
        // to remember the current cache index
        // as it's going to be the new start index after resetting the decoder.
        // Otherwise, we're going to end up with a lot of visual artifacts.
        self.next_cache_index_before_reset = self.cache.next_cache_index();

        Ok(())
    }

    pub fn is_active(&self) -> bool {
        self.seq_id != 0
    }

    #[cfg(feature = "internal")]
    pub fn luminance_quant(&self) -> [i16x8; 8] {
        self.luminance_quant
    }

    #[cfg(feature = "internal")]
    pub fn chrominance_quant(&self) -> [i16x8; 8] {
        self.chrominance_quant
    }

    fn decode_primary(
        &mut self,
        mut header: MvsPrimaryHeader,
        cursor: &mut ReadCursor,
        region: Region,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), Error> {
        self.seq_id += 1;

        let x_start = region.left;
        let y_start = region.top;

        let mut x_tile = x_start;
        let mut y_tile = y_start;

        let mut body_reader = BitReader::new(cursor.read_remaining());

        let mut last_coeffs = YCbCr::default();
        let mut fidelity_size = 0;

        let mut color0 = COLOR_DARK;
        let mut color1 = COLOR_WHITE;
        let mut color2 = RGB8::new(0xB5, 0xD5, 0xFE);

        while x_tile < x_start + region.width && y_tile < y_start + region.height {
            let (tp, mut count) = header.read_primary_tile_type()?;

            trace!(update_type = ?tp, tiles_count = count, "MVS primary tile");
            loop {
                let tile_id = ((y_tile / MVS_TILE_SIZE) * self.tiles_per_row) + (x_tile / MVS_TILE_SIZE);

                {
                    let tile_context = self.tiles.get_mut(tile_id).ok_or_else(|| Error::Other {
                        context: ErrorContext::new("MVS Primary decode failed")
                            .with_reason(format!("There is not tile context at {tile_id} index")),
                    })?;

                    tile_context.match_id = None;
                    tile_context.seq_id = self.seq_id;
                }

                let tile = Tile::new(tile_id, self.tiles_per_row).normalize_tile_region(region)?;
                match tp {
                    PrimaryTileType::White => {
                        draw_tile(
                            tile,
                            ImgRef::new(
                                &[COLOR_WHITE; MVS_TILE_SIZE * MVS_TILE_SIZE],
                                MVS_TILE_SIZE,
                                MVS_TILE_SIZE,
                            ),
                            framebuffer,
                        )?;
                    }
                    PrimaryTileType::LastMatch => {
                        if tile_id == 0 {
                            return Err(Error::Other {
                                context: ErrorContext::new("LastMatch with tile id equal to zero"),
                            });
                        }

                        let match_id = if x_tile == x_start {
                            tile_id - self.tiles_per_row + ((region.width + 7) / 8) - 1
                        } else {
                            tile_id - 1
                        };

                        let match_tile = Tile::new(match_id, self.tiles_per_row).normalize_tile_region(region)?;

                        copy_tile(tile, match_tile, framebuffer)?;
                        let tile = self.tiles.get_mut(tile_id).ok_or_else(|| Error::Other {
                            context: ErrorContext::new("MVS Primary LastMatch decode failed")
                                .with_reason(format!("There is not tile context at {tile_id} index")),
                        })?;
                        tile.match_id = Some(match_id);
                    }
                    PrimaryTileType::UpperMatch => {
                        let match_id = tile_id.checked_sub(self.tiles_per_row).ok_or_else(|| Error::Other {
                            context: ErrorContext::new("LastMatch: cannot calculate match id")
                                .with_reason(format!("tile_id: {tile_id}, tiles_per_row: {}", self.tiles_per_row)),
                        })?;

                        let match_tile = Tile::new(match_id, self.tiles_per_row).normalize_tile_region(region)?;

                        copy_tile(tile, match_tile, framebuffer)?;
                        let tile = self.tiles.get_mut(tile_id).ok_or_else(|| Error::Other {
                            context: ErrorContext::new("MVS primary UpperMatch decode failed")
                                .with_reason(format!("There is not tile context at {tile_id} index")),
                        })?;
                        tile.match_id = Some(match_id);
                    }
                    PrimaryTileType::BlackWhite => {
                        let tile = Tile::new(tile_id, self.tiles_per_row).normalize_tile_region(region)?;
                        self.insert_two_color(&mut body_reader, COLOR_WHITE, COLOR_DARK, tile, framebuffer)?;
                    }
                    PrimaryTileType::TwoColor => {
                        let read_ycbcr_values = |reader: &mut BitReader| -> Result<(usize, usize, usize), Error> {
                            let y = usize::from(check_bitreader!(reader.read_u8(8)));
                            let cb = usize::from(check_bitreader!(reader.read_u8(6)) << 2);
                            let cr = usize::from(check_bitreader!(reader.read_u8(6)) << 2);

                            Ok((y, cb, cr))
                        };

                        let two_colors = check_bitreader!(body_reader.read_bool());
                        let saved_colors = check_bitreader!(body_reader.read_bool());

                        if !two_colors {
                            if !saved_colors {
                                let (y, cb, cr) = read_ycbcr_values(&mut body_reader)?;
                                color0 = ycc2_67bit_to_rgb(y, cb, cr)?;
                            }

                            let pixels = [color0; MVS_TILE_SIZE * MVS_TILE_SIZE];
                            draw_tile(tile, ImgRef::new(&pixels, MVS_TILE_SIZE, MVS_TILE_SIZE), framebuffer)?;
                        } else {
                            if !saved_colors {
                                let (y, cb, cr) = read_ycbcr_values(&mut body_reader)?;
                                color1 = ycc2_67bit_to_rgb(y, cb, cr)?;

                                let (y, cb, cr) = read_ycbcr_values(&mut body_reader)?;
                                color2 = ycc2_67bit_to_rgb(y, cb, cr)?;
                            }

                            self.insert_two_color(&mut body_reader, color1, color2, tile, framebuffer)?;
                        }
                    }
                    PrimaryTileType::Dct => {
                        let tile_context = self
                            .tiles
                            .get_mut(tile_id)
                            .expect("An initialized tile should be present under any ID");

                        let use_last_coeffs = check_bitreader!(body_reader.read_u8(1)) != 0;
                        let coeffs = if !use_last_coeffs {
                            let use_saved = check_bitreader!(body_reader.read_u8(2));

                            fidelity_size = if (use_saved & 0x01) != 0 {
                                header.quality_low
                            } else {
                                header.quality_high
                            };

                            let mut coeffs = YCbCr::default();
                            if (use_saved & 0x02) != 0 {
                                coeffs.cb[0] = last_coeffs.cb[0];
                                coeffs.cr[0] = last_coeffs.cr[0];
                            } else {
                                let cb = expand_dc_rice(&mut body_reader)?;
                                coeffs.cb[0] = 2 * (last_coeffs.cb[0] / 2 - cb);

                                let cr = expand_dc_rice(&mut body_reader)?;
                                coeffs.cr[0] = 2 * (last_coeffs.cr[0] / 2 - cr);
                            }

                            let y = expand_dc_rice(&mut body_reader)?;
                            coeffs.y[0] = last_coeffs.y[0] - y;

                            dct_calculate_ac_coefficients(i16::from(fidelity_size), &mut body_reader, &mut coeffs.y)?;
                            last_coeffs = coeffs;

                            coeffs
                        } else {
                            last_coeffs
                        };

                        tile_context.fidelity_size = fidelity_size;

                        for (y, jpeg_index) in tile_context.y.iter_mut().zip(MVS_JPEG_TRANSPOSE_ORDER.into_iter()) {
                            *y = cast_int!(coeffs.y[jpeg_index], "MVS decode primary", "tile y save")?;
                        }

                        tile_context.cr = cast_int!(coeffs.cr[0], "MVS decode primary", "tile cr save")?;
                        tile_context.cb = cast_int!(coeffs.cb[0], "MVS decode primary", "tile cb save")?;

                        self.draw_dct_tile(tile, &coeffs, framebuffer)?;
                    }
                    PrimaryTileType::IndexCached => {
                        let cached_index =
                            check_bitreader!(body_reader.read_u16(16), "BitReader failed to read cache index");
                        let cached = self.cache.get(usize::from(cached_index))?;

                        draw_tile(tile, Img::new(cached, MVS_TILE_SIZE, MVS_TILE_SIZE), framebuffer)?;
                    }
                    PrimaryTileType::LastCached => {
                        let cached = self.cache.last_accessed()?;
                        draw_tile(tile, Img::new(cached, MVS_TILE_SIZE, MVS_TILE_SIZE), framebuffer)?;
                    }
                }

                x_tile += MVS_TILE_SIZE;
                if x_tile >= (x_start + region.width) {
                    y_tile += MVS_TILE_SIZE;

                    if y_tile < (y_start + region.height) {
                        x_tile = x_start;
                    }
                }

                if count == 0 {
                    break;
                }
                count -= 1;
            }
        }

        mvs_primary_decode_check_end_marker(&mut header.reader, &mut body_reader)
    }

    fn insert_two_color(
        &mut self,
        reader: &mut BitReader,
        first: RGB8,
        second: RGB8,
        tile: Tile,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), Error> {
        let mut pixels = [RGB8::default(); MVS_TILE_SIZE * MVS_TILE_SIZE];
        let mut pixels_count = 0usize;
        let mut pixels_iter = pixels.iter_mut();

        let mut row_bit = 0x80;
        let row_mask = check_bitreader!(reader.read_u8(8));
        for row in 0..MVS_TILE_SIZE {
            let col_mask = if (row_bit & row_mask) == 0 {
                check_bitreader!(reader.read_u8(8))
            } else {
                0
            };

            if row < tile.height {
                let mut col_bit = 0x80;
                for _ in 0..tile.width {
                    let target_pixel = if (row_bit & row_mask) != 0 {
                        first
                    } else {
                        let out = if (col_bit & col_mask) != 0 { first } else { second };
                        col_bit >>= 1;
                        out
                    };

                    pixels_count += 1;
                    *pixels_iter.next().expect("pixels size is 8x8 and we can't exceed it") = target_pixel;
                }
            }

            row_bit >>= 1;
        }

        draw_tile(
            tile,
            Img::new(&pixels[..pixels_count], tile.width, tile.height),
            framebuffer,
        )
    }

    pub fn draw_dct_tile(&self, tile: Tile, coeffs: &YCbCr, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        let inverted_coeffs =
            coeffs.inverse_dct(&self.luminance_quant, &self.chrominance_quant, &self.simd_constants)?;

        let pixels = inverted_coeffs.into_rgb(&self.simd_constants)?;

        draw_tile(tile, pixels.as_ref(), framebuffer)
    }

    fn decode_partial(
        &mut self,
        header: MvsPartialHeader,
        cursor: &mut ReadCursor,
        region: Region,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), Error> {
        let MvsPartialHeader { cr_count, cb_count } = header;

        let mut body_reader = BitReader::new(cursor.read_remaining());

        let x_start = region.left;
        let y_start = region.top;

        let mut y_tile = y_start;
        let mut x_tile = x_start;

        while x_tile < x_start + region.width && y_tile < y_start + region.height {
            let tile_id = ((y_tile / MVS_TILE_SIZE) * self.tiles_per_row) + (x_tile / MVS_TILE_SIZE);
            let tile = Tile::new(tile_id, self.tiles_per_row).normalize_tile_region(region)?;

            let tp = PartialTileType::try_from(check_bitreader!(body_reader.read_u8(2)))?;
            trace!(?tp, "MVS partial tile type update");
            match tp {
                // This tile update does nothing
                PartialTileType::None => {}
                PartialTileType::Dct => {
                    let tile_context = self.tiles.get_mut(tile_id).ok_or_else(|| Error::Other {
                        context: ErrorContext::new("MVS partial DCT decode failed")
                            .with_reason(format!("There is not tile context at {tile_id} index")),
                    })?;

                    let y = mvs_partial_dct_calc_y_coeff(tile_context, &mut body_reader)?;
                    let mut cr = [0; 64];

                    cr[0] = mvs_partial_dct_read_new_coeff_one_bit(tile_context.cr, &mut body_reader)?;
                    self.huff_derived_table
                        .expand_huff(&mut body_reader, usize::from(cr_count), &mut cr)?;

                    let mut cb = [0; 64];
                    cb[0] = mvs_partial_dct_read_new_coeff_one_bit(tile_context.cb, &mut body_reader)?;
                    self.huff_derived_table
                        .expand_huff(&mut body_reader, usize::from(cb_count), &mut cb)?;

                    let inverted_coeffs = YCbCr::new(y, cb, cr).inverse_dct(
                        &self.luminance_quant,
                        &self.chrominance_quant,
                        &self.simd_constants,
                    )?;

                    let pixels = inverted_coeffs.into_rgb(&self.simd_constants)?;

                    draw_tile(tile, pixels.as_ref(), framebuffer)?;

                    self.cache.push(pixels.into_buf());
                }
                PartialTileType::Match => {
                    let tile_context = self.tiles.get(tile_id).ok_or_else(|| Error::Other {
                        context: ErrorContext::new("MVS partial match decode failed")
                            .with_reason(format!("There is not tile context at {tile_id} index")),
                    })?;

                    let match_id = tile_context.match_id.ok_or_else(|| Error::Other {
                        context: ErrorContext::new("MVS partial match decode failed")
                            .with_reason(format!("Match id is missed for tile at {tile_id} index")),
                    })?;

                    if match_id >= self.tiles.len() {
                        return Err(Error::Other {
                            context: ErrorContext::new("MVS partial match decode failed").with_reason(format!(
                                "Match id is larger than tiles count(match id: {match_id}, tiles count: {})",
                                self.tiles.len()
                            )),
                        });
                    }

                    let match_tile = self.tiles.get(match_id).ok_or_else(|| Error::Other {
                        context: ErrorContext::new("MVS partial Match decode failed")
                            .with_reason(format!("There is not tile context at {tile_id} index")),
                    })?;

                    if match_tile.seq_id == tile_context.seq_id {
                        let match_tile =
                            Tile::new(match_id, self.tiles_per_row).normalize_tile_framebuffer(framebuffer)?;
                        copy_tile(tile, match_tile, framebuffer)?
                    }
                }
                PartialTileType::Cached => {
                    let cached = if check_bitreader!(body_reader.read_bool()) {
                        self.cache.last_accessed()?
                    } else {
                        let index = usize::from(check_bitreader!(body_reader.read_u16(16)));

                        // After a remote screen resizes,
                        // sometimes it happens that the decoded index points to a cache entry
                        // that was inserted before the resize.
                        // It was practically checked that
                        // using the cache entry leads to visual artifacts.
                        // Instead,
                        // we need
                        // to move all cache entries
                        // that took place after the last resize
                        //  to start from the decoded index.
                        if self.watch_for_cache_entries_shift {
                            // We shouldn't shift the entries to the decoded index all the time,
                            // but only when the index is smaller,
                            // then the last used before a resize,
                            // because such an unusual index doesn't come after every resize,
                            // and it's a workaround and not a rule of thumb on how MVS decode should handle screen resizes.
                            if index < self.next_cache_index_before_reset {
                                self.cache
                                    .shift_cache_entries(index, self.next_cache_index_before_reset)?;
                                self.next_cache_index_before_reset = 0;
                            }

                            // If such a weird index happens,
                            // it comes from the first Cached update,
                            // so it's enough to check only the first Cache partial update after a resize
                            self.watch_for_cache_entries_shift = false;
                        }

                        self.cache.get(index)?
                    };

                    draw_tile(tile, Img::new(cached, MVS_TILE_SIZE, MVS_TILE_SIZE), framebuffer)?;
                }
            }

            x_tile += MVS_TILE_SIZE;
            if x_tile >= (x_start + region.width) {
                y_tile += MVS_TILE_SIZE;

                if y_tile < (y_start + region.height) {
                    x_tile = x_start;
                }
            }
        }

        mvs_partial_decode_check_end_marker(&mut body_reader)
    }

    pub fn decode_quantization(&mut self, raw_data: &[u8]) -> Result<(), Error> {
        let update_type = MvsUpdateType::decode(raw_data);
        let Ok(MvsUpdateType::Quantization(quantization)) = update_type else {
            return Err(Error::Other {
                context: ErrorContext::new("Expected quantization MVS update type, but got something else"),
            });
        };

        self.handle_quantization(quantization)
    }

    fn handle_quantization(&mut self, quantization: MvsQuantizationHeader) -> Result<(), Error> {
        self.luminance_quant =
            i16x8_array_from_slice(&create_multiplier_table(quantization.luminance_quantization)[64..]);
        self.chrominance_quant =
            i16x8_array_from_slice(&create_multiplier_table(quantization.chrominance_quantization)[64..]);

        Ok(())
    }
}

fn draw_tile(tile: Tile, pixels: ImgRef<RGB8>, framebuffer: &mut Framebuffer) -> Result<(), Error> {
    framebuffer.fill_region_with_pixels(
        pixels,
        Region {
            left: tile.left,
            top: tile.top,
            width: tile.width,
            height: tile.height,
        },
    );

    Ok(())
}

fn copy_tile(dst_tile: Tile, src_tile: Tile, framebuffer: &mut Framebuffer) -> Result<(), Error> {
    let row_max = cmp::min(src_tile.height, dst_tile.height);
    let col_max = cmp::min(src_tile.width, dst_tile.width);

    let copy_pixels = framebuffer.to_owned_sub_image(src_tile.left, src_tile.top, col_max, row_max);
    draw_tile(dst_tile, copy_pixels.as_ref(), framebuffer)
}

fn mvs_primary_decode_check_end_marker(
    header_reader: &mut BitReader,
    body_reader: &mut BitReader,
) -> Result<(), Error> {
    let header_eof = check_bitreader!(header_reader.read_u8(8));
    if header_eof != MVS_PRIMARY_END_MARKER {
        return Err(Error::Other {
            context: ErrorContext::new("MVS primary decode unexpected header end marker").with_reason(format!(
                "Expected: 0x{MVS_PRIMARY_END_MARKER:02X}, actual: 0x{:02X}",
                header_eof
            )),
        });
    }

    check_bitreader!(header_reader.align(1));

    let body_eof = check_bitreader!(body_reader.read_u8(8));
    if body_eof != MVS_PRIMARY_END_MARKER {
        return Err(Error::Other {
            context: ErrorContext::new("MVS primary decode unexpected body end marker").with_reason(format!(
                "Expected: 0x{MVS_PRIMARY_END_MARKER:02X}, actual: 0x{:02X}",
                body_eof
            )),
        });
    }

    check_bitreader!(body_reader.align(1));

    if body_reader.remaining() != 0 || header_reader.remaining() != 0 {
        return Err(Error::Other {
            context: ErrorContext::new("MVS unexpected trailing bits after primary decoding").with_reason(format!(
                "Header leftover bits count: {}, body leftover bits count: {}",
                header_reader.remaining(),
                body_reader.remaining()
            )),
        });
    }

    Ok(())
}

fn mvs_partial_decode_check_end_marker(body_reader: &mut BitReader) -> Result<(), Error> {
    while body_reader.remaining() >= 24 {
        let peeked = check_bitreader!(body_reader.peek_u32(24));
        if peeked == MVS_PARTIAL_END_MARKER {
            break;
        }

        check_bitreader!(body_reader.skip(8));
    }

    let end_marker = check_bitreader!(body_reader.read_u32(24));
    if end_marker != MVS_PARTIAL_END_MARKER {
        return Err(Error::Other {
            context: ErrorContext::new("MVS partial decode unexpected end marker").with_reason(format!(
                "Expected: 0x{MVS_PARTIAL_END_MARKER:06X}, actual: 0x{:06X}",
                end_marker
            )),
        });
    }

    check_bitreader!(body_reader.align(1));

    if body_reader.remaining() != 0 {
        return Err(Error::Other {
            context: ErrorContext::new("MVS unexpected trailing bits partial decoding")
                .with_reason(format!("Leftover bits count: {}", body_reader.remaining())),
        });
    }

    Ok(())
}

fn dct_calculate_ac_coefficients(
    fidelity_size: i16,
    body_reader: &mut BitReader,
    coeffs: &mut [i16; 64],
) -> Result<(), Error> {
    let mut coeff_index = 1i16;

    /* AC high coefficients */
    let ac_factor_fn: fn(i16, i16) -> i16 = if fidelity_size >= 15 {
        |coeff_index, fidelity_size| -> i16 {
            if coeff_index < fidelity_size {
                2
            } else {
                8
            }
        }
    } else {
        |coeff_index, fidelity_size| -> i16 {
            if coeff_index < fidelity_size {
                8
            } else {
                16
            }
        }
    };

    while coeff_index < 6 {
        let ac_factor = ac_factor_fn(coeff_index, fidelity_size);

        if check_bitreader!(body_reader.read_bool()) {
            let ac = expand_ac_rice_high(body_reader)? * ac_factor;
            {
                let coeff_index: usize = cast_int!(coeff_index, "AC coefficients", "coeff index")?;
                coeffs[MVS_JPEG_TRANSPOSE_ORDER[coeff_index]] = ac;
            }
            coeff_index += 1;
        } else {
            let (ac_type, ac_value) = expand_ac_special(body_reader, ac_factor, coeff_index)?;

            if ac_type != 1 {
                {
                    let coeff_index: usize = cast_int!(coeff_index, "AC coefficients", "coeff index")?;
                    coeffs[MVS_JPEG_TRANSPOSE_ORDER[coeff_index]] = ac_value;
                }

                coeff_index += 1;
            } else if ac_value == 0 {
                coeff_index = 65;
            } else {
                coeff_index += ac_value;
            }
        }
    }

    /* AC low coefficients */

    while coeff_index < 64 {
        let ac_factor = ac_factor_fn(coeff_index, fidelity_size);

        if check_bitreader!(body_reader.read_bool()) {
            let ac = expand_ac_rice_low(body_reader)? * ac_factor;

            {
                let coeff_index: usize = cast_int!(coeff_index, "AC coefficients", "coeff index")?;
                coeffs[MVS_JPEG_TRANSPOSE_ORDER[coeff_index]] = ac;
            }
            coeff_index += 1;
        } else {
            let (ac_type, ac_value) = expand_ac_special(body_reader, ac_factor, coeff_index)?;

            if ac_type != 1 {
                {
                    let coeff_index: usize = cast_int!(coeff_index, "AC coefficients", "coeff index")?;
                    coeffs[MVS_JPEG_TRANSPOSE_ORDER[coeff_index]] = ac_value;
                }

                coeff_index += 1;
            } else if ac_value == 0 {
                coeff_index = 65;
            } else {
                coeff_index += ac_value;
            }
        }
    }

    Ok(())
}

fn mvs_partial_dct_calc_y_coeff(tile: &TileContext, reader: &mut BitReader) -> Result<[i16; 64], Error> {
    let mut y = [0i16; 64];

    y[0] = i16::from(tile.y[0]);

    let coeff_count = usize::from(check_bitreader!(reader.read_u8(6))) + 1;

    let fidelity_size = usize::from(tile.fidelity_size).min(coeff_count);

    let coeff_index = 1usize;
    let fidelity_index = 0usize;

    if tile.fidelity_size < MVS_HIGH_QUALITY_COUNT {
        for (jpeg_index, old_coeff) in MVS_JPEG_TRANSPOSE_ORDER
            .into_iter()
            .zip(tile.y.into_iter())
            .take(fidelity_size)
            .skip(coeff_index)
        {
            y[jpeg_index] = mvs_partial_dct_read_new_coeff(old_coeff, reader, 3)?;
        }

        for (jpeg_index, old_coeff) in MVS_JPEG_TRANSPOSE_ORDER
            .into_iter()
            .zip(tile.y.into_iter())
            .take(coeff_count)
            .skip(usize::from(tile.fidelity_size) + fidelity_index)
        {
            y[jpeg_index] = mvs_partial_dct_read_new_coeff(old_coeff, reader, 4)?;
        }
    } else {
        for (jpeg_index, old_coeff) in MVS_JPEG_TRANSPOSE_ORDER
            .into_iter()
            .zip(tile.y.into_iter())
            .take(fidelity_size)
            .skip(coeff_index)
        {
            y[jpeg_index] = mvs_partial_dct_read_new_coeff_one_bit(old_coeff, reader)?;
        }

        for (jpeg_index, old_coeff) in MVS_JPEG_TRANSPOSE_ORDER
            .into_iter()
            .zip(tile.y.into_iter())
            .take(coeff_count)
            .skip(usize::from(tile.fidelity_size) + fidelity_index)
        {
            y[jpeg_index] = mvs_partial_dct_read_new_coeff(old_coeff, reader, 3)?;
        }
    }

    Ok(y)
}

fn mvs_partial_dct_read_new_coeff(old_coeff: i8, reader: &mut BitReader, bits_count: u8) -> Result<i16, Error> {
    let new_coeff: i16 = if old_coeff != 0 {
        let bits = check_bitreader!(reader.read_u8(bits_count));

        if old_coeff.is_negative() {
            i16::from(old_coeff) - i16::from(bits)
        } else {
            i16::from(old_coeff) + i16::from(bits)
        }
    } else {
        expand_dc_rice(reader)?
    };

    Ok(new_coeff)
}

fn mvs_partial_dct_read_new_coeff_one_bit(old_coeff: i8, reader: &mut BitReader) -> Result<i16, Error> {
    let bit = check_bitreader!(reader.read_bool());

    let new_coeff = if old_coeff != 0 {
        if old_coeff.is_negative() {
            i16::from(old_coeff) - i16::from(bit)
        } else {
            i16::from(old_coeff) + i16::from(bit)
        }
    } else if bit {
        if check_bitreader!(reader.read_bool()) {
            -1
        } else {
            1
        }
    } else {
        0
    };

    Ok(new_coeff)
}

impl PixelsDecoder for MvsDecoder {
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        let check_if_region_is_valid = |framebuffer: &mut Framebuffer, region: Region| -> Result<(), Error> {
            if framebuffer.width() < region.width.saturating_add(region.left)
                || framebuffer.height() < region.height.saturating_add(region.top)
            {
                Err(Error::Other {
                    context: ErrorContext::new("invalid Region")
                        .with_reason("specified Region doesn't reference a part of Framebuffer"),
                })
            } else {
                Ok(())
            }
        };

        let expected = MvsUpdateType::find_frame_length(raw_data)?.ok_or(Error::NotEnoughBytes {
            name: "MvsUpdateType",
            received: raw_data.len(),
            expected: 0,
        })?;

        ensure_size!(name: "MvsUpdateType", in: raw_data, size: expected);

        let mut cursor = ReadCursor::new(raw_data);
        let update_type = MvsUpdateType::decode_cursor(&mut cursor)?;
        trace!(?update_type, "MVS received update type");

        match update_type {
            MvsUpdateType::Primary(header) => {
                // After a resize on the server,
                // the ARD server sends a primary message
                // with a full screen repaint.
                // It's the most reliable way to detect a resize
                // because even after receiving DisplayInfo2 with the new desktop resolution,
                //  there still can be a few in-flight updates
                // that we need to process before resetting the decoder.
                if let Some(resize_ctx) = self.pending_resize {
                    let is_whole_new_screen_repainted = region.width == resize_ctx.width
                        && region.height == resize_ctx.height
                        && region.top == 0
                        && region.left == 0;

                    // Say, we have updates from a screen with 1920x1080 resolution.
                    // We switch to global screen
                    // which consists of two screens both 1920x1080.
                    // The server doesn't send one 3840x1080 update with width=3840 and height=1080 with both screen pixels,
                    // instead it sends updates for each screen separately.

                    // So after switching to global screen, ARD server sends two primary updates (in case of two screens), for example:
                    // * width=1920 height=1080 x_position=0 y_position=0
                    // * width=1920 height=1080 x_position=1920 y_position=0
                    // Knowing the screen was changed to the global screen,
                    // and we get a full update of the part of the global screen should be a good hint that we need to do a reset.
                    let part_of_global_screen_repainted = resize_ctx.is_global_screen
                        && region.width <= resize_ctx.width
                        && region.height <= resize_ctx.height
                        && region.top == 0
                        && region.left == 0;

                    if is_whole_new_screen_repainted || part_of_global_screen_repainted {
                        self.pending_resize = None;
                        self.reset(resize_ctx.width, resize_ctx.height)?;
                        framebuffer.reset_with_color(resize_ctx.width, resize_ctx.height, COLOR_DARK);
                        debug!("MVS codec reset");
                    }
                }

                check_if_region_is_valid(framebuffer, region)?;

                self.decode_primary(header, &mut cursor, region, framebuffer)?;
            }
            MvsUpdateType::Partial(header) => {
                check_if_region_is_valid(framebuffer, region)?;

                self.decode_partial(header, &mut cursor, region, framebuffer)?;
            }
            MvsUpdateType::Quantization(quantization) => self.handle_quantization(quantization)?,
        }

        Ok(())
    }
}

#[derive(Debug, Clone)]
struct TileContext {
    fidelity_size: u8,
    y: [i8; 64],
    cb: i8,
    cr: i8,
    match_id: Option<usize>,
    seq_id: usize,
}

impl TileContext {
    fn new() -> Self {
        Self {
            fidelity_size: 0,
            y: [0i8; 64],
            cb: 0,
            cr: 0,
            match_id: None,
            seq_id: 0,
        }
    }
}
