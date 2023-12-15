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
use ironvnc_core::{cast_int, ensure_size, Error, ErrorContext, PduDecode, ReadCursor, VncString};
use ironvnc_graphics::{Framebuffer, PixelsDecoder, Rectangle, COLOR_DARK, COLOR_WHITE, RGB8};

use crate::cache::{MvsCache, MvsCacheEntry};
use crate::constants::MVS_JPEG_TRANSPOSE_ORDER;
use crate::golomb_rice::{expand_ac_rice_high, expand_ac_rice_low, expand_ac_special, expand_dc_rice};
use crate::update_type::{
    MvsPartialHeader, MvsPrimaryHeader, MvsQuantizationHeader, MvsUpdateType, PartialTileType, PrimaryTileType,
};
use crate::ycbcr::{ycc2_67bit_to_rgb, YCbCr};

const MVS_TILE_SIZE: usize = 8;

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

use crate::misc::{
    create_multiplier_table, normalize_tile_height, normalize_tile_height_framebuffer, normalize_tile_width,
    normalize_tile_width_framebuffer,
};

#[derive(Debug)]
pub struct MvsDecoder {
    cache: MvsCache,
    seq_id: usize,
    tiles: Vec<TileContext>,
    tiles_per_row: usize,
    luminance_multipliers: Vec<u16>,
    chrominance_multipliers: Vec<u16>,
    huff_derived_table: DerivedTable,
}

impl MvsDecoder {
    pub fn new(width: usize, height: usize) -> Result<Self, Error> {
        if width == 0 || height == 0 {
            return Err(Error::Other {
                context: ErrorContext::new("invalid width or height")
                    .with_reason(format!("width: {width}, height: {height}")),
            });
        }

        let tiles_per_row: usize = (width + 7) / MVS_TILE_SIZE;
        let tiles_per_col: usize = (height + 7) / MVS_TILE_SIZE;

        Ok(MvsDecoder {
            cache: MvsCache::new(),
            seq_id: 0,
            tiles: vec![TileContext::new(); tiles_per_row * tiles_per_col],
            tiles_per_row,
            luminance_multipliers: create_multiplier_table(&MVS_LUMINANCE_QUANTIZATION),
            chrominance_multipliers: create_multiplier_table(&MVS_CHROMINANCE_QUANTIZATION),
            huff_derived_table: DerivedTable::new()?,
        })
    }

    pub fn luminance_multipliers(&self) -> &[u16] {
        &self.luminance_multipliers
    }

    pub fn chrominance_multipliers(&self) -> &[u16] {
        &self.chrominance_multipliers
    }

    fn decode_primary(
        &mut self,
        mut header: MvsPrimaryHeader,
        cursor: &mut ReadCursor,
        framebuffer: &Framebuffer,
        rectangle: &mut Rectangle,
    ) -> Result<(), Error> {
        self.seq_id += 1;

        let x_start = usize::from(rectangle.x_position());
        let y_start = usize::from(rectangle.y_position());

        let mut x_tile = x_start;
        let mut y_tile = y_start;

        let mut body_reader = BitReader::new(cursor.read_remaining());

        let mut last_coeffs = YCbCr::default();
        let mut fidelity_size = 0;

        let mut color0 = COLOR_DARK;
        let mut color1 = COLOR_WHITE;
        let mut color2 = RGB8::new(0xB5, 0xD5, 0xFE);

        while x_tile < x_start + usize::from(rectangle.width()) && y_tile < y_start + usize::from(rectangle.height()) {
            let (tp, mut count) = header.read_primary_tile_type()?;

            trace!(update_type = ?tp, tiles_count = count, "MVS primary tile");
            loop {
                let tile_id = ((y_tile / MVS_TILE_SIZE) * self.tiles_per_row) + (x_tile / MVS_TILE_SIZE);

                {
                    let tile = self.tiles.get_mut(tile_id).ok_or(Error::Other {
                        context: ErrorContext::new("MVS Primary decode failed")
                            .with_reason(format!("There is not tile context at {tile_id} index")),
                    })?;

                    tile.match_id = None;
                    tile.seq_id = self.seq_id;
                }
                match tp {
                    PrimaryTileType::White => {
                        let whites = [COLOR_WHITE; MVS_TILE_SIZE * MVS_TILE_SIZE];
                        self.draw_tile(tile_id, &whites, rectangle, framebuffer)?;
                    }
                    PrimaryTileType::LastMatch => {
                        if tile_id == 0 {
                            return Err(Error::Other {
                                context: ErrorContext::new("LastMatch with tile id equal to zero"),
                            });
                        }

                        let match_id = if x_tile == x_start {
                            tile_id - self.tiles_per_row + usize::from((rectangle.width() + 7) / 8) - 1
                        } else {
                            tile_id - 1
                        };

                        self.copy_tile(tile_id, match_id, rectangle, framebuffer)?;
                        let tile = self.tiles.get_mut(tile_id).ok_or(Error::Other {
                            context: ErrorContext::new("MVS Primary LastMatch decode failed")
                                .with_reason(format!("There is not tile context at {tile_id} index")),
                        })?;
                        tile.match_id = Some(match_id);
                    }
                    PrimaryTileType::UpperMatch => {
                        let match_id = tile_id.checked_sub(self.tiles_per_row).ok_or(Error::Other {
                            context: ErrorContext::new("LastMatch: cannot calculate match id")
                                .with_reason(format!("tile_id: {tile_id}, tiles_per_row: {}", self.tiles_per_row)),
                        })?;
                        self.copy_tile(tile_id, match_id, rectangle, framebuffer)?;
                        let tile = self.tiles.get_mut(tile_id).ok_or(Error::Other {
                            context: ErrorContext::new("MVS partial UpperMatch decode failed")
                                .with_reason(format!("There is not tile context at {tile_id} index")),
                        })?;
                        tile.match_id = Some(match_id);
                    }
                    PrimaryTileType::BlackWhite => {
                        self.insert_two_color(
                            &mut body_reader,
                            COLOR_WHITE,
                            COLOR_DARK,
                            tile_id,
                            rectangle,
                            framebuffer,
                        )?;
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
                            self.draw_tile(
                                tile_id,
                                &[color0; MVS_TILE_SIZE * MVS_TILE_SIZE],
                                rectangle,
                                framebuffer,
                            )?;
                        } else {
                            if !saved_colors {
                                let (y, cb, cr) = read_ycbcr_values(&mut body_reader)?;
                                color1 = ycc2_67bit_to_rgb(y, cb, cr)?;

                                let (y, cb, cr) = read_ycbcr_values(&mut body_reader)?;
                                color2 = ycc2_67bit_to_rgb(y, cb, cr)?;
                            }

                            self.insert_two_color(&mut body_reader, color1, color2, tile_id, rectangle, framebuffer)?;
                        }
                    }
                    PrimaryTileType::Dct => {
                        let tile = self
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

                            dct_calculate_ac_coefficients(fidelity_size, &mut body_reader, &mut coeffs.y)?;
                            last_coeffs = coeffs;

                            coeffs
                        } else {
                            last_coeffs
                        };

                        tile.fidelity_size = fidelity_size;

                        for (y, jpeg_index) in tile.y.iter_mut().zip(MVS_JPEG_TRANSPOSE_ORDER.into_iter()) {
                            *y = cast_int!(coeffs.y[jpeg_index], "MVS decode primary", "tile y save")?;
                        }

                        tile.cr = cast_int!(coeffs.cr[0], "MVS decode primary", "tile cr save")?;
                        tile.cb = cast_int!(coeffs.cb[0], "MVS decode primary", "tile cb save")?;

                        self.draw_dct_tile(tile_id, &coeffs, rectangle, framebuffer)?;
                    }
                    PrimaryTileType::IndexCached => {
                        let cached_index =
                            check_bitreader!(body_reader.read_u16(16), "BitReader failed to read cache index");
                        let cached = self.cache.get(usize::from(cached_index))?;
                        self.draw_dct_tile(tile_id, &cached, rectangle, framebuffer)?
                    }
                    PrimaryTileType::LastCached => {
                        let cached = self.cache.last_accessed()?;
                        self.draw_dct_tile(tile_id, &cached, rectangle, framebuffer)?;
                    }
                }

                x_tile += MVS_TILE_SIZE;
                if x_tile >= (x_start + usize::from(rectangle.width())) {
                    y_tile += MVS_TILE_SIZE;

                    if y_tile < (y_start + usize::from(rectangle.height())) {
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
        tile_id: usize,
        rectangle: &mut Rectangle,
        framebuffer: &Framebuffer,
    ) -> Result<(), Error> {
        let y_tile = (tile_id / self.tiles_per_row) * MVS_TILE_SIZE;
        let x_tile = (tile_id % self.tiles_per_row) * MVS_TILE_SIZE;

        let row_max = normalize_tile_height(y_tile, rectangle);
        let col_max = normalize_tile_width(x_tile, rectangle);

        let mut pixels = Vec::with_capacity(row_max * col_max);
        let mut row_bit = 0x80;
        let row_mask = check_bitreader!(reader.read_u8(8));
        for row in 0..MVS_TILE_SIZE {
            let col_mask = if (row_bit & row_mask) == 0 {
                check_bitreader!(reader.read_u8(8))
            } else {
                0
            };

            if row < row_max {
                let mut col_bit = 0x80;
                for _ in 0..col_max {
                    let target_pixel = if (row_bit & row_mask) != 0 {
                        first
                    } else {
                        let out = if (col_bit & col_mask) != 0 { first } else { second };
                        col_bit >>= 1;
                        out
                    };

                    pixels.push(target_pixel);
                }
            }

            row_bit >>= 1;
        }

        self.draw_tile(tile_id, &pixels, rectangle, framebuffer)
    }

    fn copy_tile(
        &self,
        dst_tile_id: usize,
        src_tile_id: usize,
        rectangle: &mut Rectangle,
        framebuffer: &Framebuffer,
    ) -> Result<(), Error> {
        let src_y_tile = (src_tile_id / self.tiles_per_row) * MVS_TILE_SIZE;
        let src_x_tile = (src_tile_id % self.tiles_per_row) * MVS_TILE_SIZE;

        let row_max = {
            let src_row_max = normalize_tile_height(src_y_tile, rectangle);

            let dst_y_tile = (dst_tile_id / self.tiles_per_row) * MVS_TILE_SIZE;
            let dst_row_max = normalize_tile_height(dst_y_tile, rectangle);

            cmp::min(src_row_max, dst_row_max)
        };

        let col_max = {
            let src_col_max = normalize_tile_width(src_x_tile, rectangle);

            let dst_x_tile = (dst_tile_id % self.tiles_per_row) * MVS_TILE_SIZE;
            let dst_col_max = normalize_tile_width(dst_x_tile, rectangle);

            cmp::min(src_col_max, dst_col_max)
        };

        let mut copy_pixels = Vec::with_capacity(row_max * col_max);
        // TODO: Rewrite this logic into more functional way
        for row in 0..row_max {
            let y_offset = ((src_y_tile + row).saturating_sub(usize::from(rectangle.y_position())))
                * usize::from(rectangle.width());

            for col in 0..col_max {
                let x_offset = (src_x_tile + col).saturating_sub(usize::from(rectangle.x_position()));
                let index = y_offset + x_offset;
                let pixel = rectangle
                    .pixels()
                    .get(index)
                    .ok_or(
                        Error::Other{context: ErrorContext::new("Failed to get a pixel for copying a tile").with_reason(
                            format!(
                                "There is no pixels at {index} index(pixels count: {}, y_offset: {y_offset}, x_offset: {x_offset}, tile_id: {src_tile_id})",
                                rectangle.pixels().len()
                            )
                        ) }
                    )?;

                copy_pixels.push(*pixel);
            }
        }

        self.draw_tile(dst_tile_id, &copy_pixels, rectangle, framebuffer)
    }

    pub fn draw_dct_tile(
        &self,
        tile_id: usize,
        coeffs: &YCbCr,
        rectangle: &mut Rectangle,
        framebuffer: &Framebuffer,
    ) -> Result<(), Error> {
        let inverted_coeffs = coeffs.inverse_dct(&self.luminance_multipliers, &self.chrominance_multipliers)?;

        let pixels = inverted_coeffs.into_rgb()?;
        self.draw_tile(tile_id, &pixels, rectangle, framebuffer)
    }

    pub fn draw_tile(
        &self,
        tile_id: usize,
        pixels: &[RGB8],
        rectangle: &mut Rectangle,
        framebuffer: &Framebuffer,
    ) -> Result<(), Error> {
        let y_tile = (tile_id / self.tiles_per_row) * MVS_TILE_SIZE;
        let x_tile = (tile_id % self.tiles_per_row) * MVS_TILE_SIZE;

        let row_max = normalize_tile_height(y_tile, rectangle);
        let col_max = normalize_tile_width(x_tile, rectangle);

        // TODO: Rewrite this logic into more functional way
        let mut pixels = pixels.iter();
        for row in 0..row_max {
            let y_offset =
                ((y_tile + row).saturating_sub(usize::from(rectangle.y_position()))) * usize::from(rectangle.width());

            for col in 0..col_max {
                let x_offset = (x_tile + col).saturating_sub(usize::from(rectangle.x_position()));
                let index = y_offset + x_offset;

                // If incoming pixels count are less than current tile size (e.g we're copying a tile where source tile is unaligned),
                // we need to keep the leftover pixels as is(reuse the same pixels in the Framebuffer)
                // so we won't have black pixels at the place.
                let next_pixel = if let Some(next_pixel) = pixels.next() {
                    *next_pixel
                } else {
                    let offset = (y_tile + row) * usize::from(rectangle.width()) + x_tile + col;
                    *framebuffer.buffer().get(offset).unwrap()
                };

                let pixel = rectangle.pixels_mut().get_mut(index).ok_or(Error::Other {
                    context: ErrorContext::new("Failed fill a pixel to set a new one")
                        .with_reason(VncString::from(format!("There is no pixels at {index} index"))),
                })?;

                *pixel = next_pixel;
            }
        }

        Ok(())
    }

    fn decode_partial(
        &mut self,
        header: MvsPartialHeader,
        cursor: &mut ReadCursor,
        framebuffer: &Framebuffer,
        rectangle: &mut Rectangle,
    ) -> Result<(), Error> {
        let MvsPartialHeader { cr_count, cb_count } = header;

        let mut body_reader = BitReader::new(cursor.read_remaining());

        let x_start = usize::from(rectangle.x_position());
        let y_start = usize::from(rectangle.y_position());

        let mut y_tile = y_start;
        let mut x_tile = x_start;

        framebuffer.copy_region_into(rectangle)?;
        while x_tile < x_start + usize::from(rectangle.width()) && y_tile < y_start + usize::from(rectangle.height()) {
            let tile_id = ((y_tile / MVS_TILE_SIZE) * self.tiles_per_row) + (x_tile / MVS_TILE_SIZE);

            let tp = PartialTileType::try_from(check_bitreader!(body_reader.read_u8(2)))?;
            trace!(?tp, "MVS partial tile type update");
            match tp {
                // This tile update does nothing
                PartialTileType::None => {}
                PartialTileType::Dct => {
                    let tile = self.tiles.get_mut(tile_id).ok_or(Error::Other {
                        context: ErrorContext::new("MVS partial DCT decode failed")
                            .with_reason(format!("There is not tile context at {tile_id} index")),
                    })?;

                    let mut coeffs = YCbCr::default();
                    let mut cache_entry = MvsCacheEntry::default();

                    /* Y coefficients */
                    coeffs.y = mvs_partial_dct_calc_y_coeff(tile, &mut body_reader)?;

                    for (cache_coeff, jpeg_index) in cache_entry.y.iter_mut().zip(MVS_JPEG_TRANSPOSE_ORDER.into_iter())
                    {
                        *cache_coeff = cast_int!(coeffs.y[jpeg_index], "MVS partial decode DCT", "cache coeff")?;
                    }

                    /* Cr coefficients */
                    coeffs.cr[0] = mvs_partial_dct_read_new_coeff_one_bit(tile.cr, &mut body_reader)?;
                    self.huff_derived_table
                        .expand_huff(&mut body_reader, usize::from(cr_count), &mut coeffs.cr)?;

                    // We iterate over first 15 `cb` values of `cache_entry` values as it's in FreeVNC(see https://github.com/Devolutions/freevnc/blob/250d80173f3b7d01fa6c2ceb3f819983e8ef6741/libfreevnc/mvs.c#L2459)
                    for (cache_coeff, jpeg_index) in cache_entry
                        .cr
                        .iter_mut()
                        .take(15)
                        .zip(MVS_JPEG_TRANSPOSE_ORDER.into_iter())
                    {
                        *cache_coeff = cast_int!(coeffs.cr[jpeg_index], "MVS partial decode DCT", "cache coeff")?;
                    }

                    /* Cb coefficients */
                    coeffs.cb[0] = mvs_partial_dct_read_new_coeff_one_bit(tile.cb, &mut body_reader)?;
                    self.huff_derived_table
                        .expand_huff(&mut body_reader, usize::from(cb_count), &mut coeffs.cb)?;

                    // We iterate over first 20 `cb` values of `cache_entry` as it's in FreeVNC(see https://github.com/Devolutions/freevnc/blob/250d80173f3b7d01fa6c2ceb3f819983e8ef6741/libfreevnc/mvs.c#L2498)
                    for (cache_coeff, jpeg_index) in cache_entry
                        .cb
                        .iter_mut()
                        .take(20)
                        .zip(MVS_JPEG_TRANSPOSE_ORDER.into_iter())
                    {
                        *cache_coeff = cast_int!(coeffs.cb[jpeg_index], "MVS partial decode DCT", "cache coeff")?;
                    }

                    self.draw_dct_tile(tile_id, &coeffs, rectangle, framebuffer)?;
                    self.cache.push(cache_entry);
                }
                PartialTileType::Match => {
                    let tile = self.tiles.get(tile_id).ok_or(Error::Other {
                        context: ErrorContext::new("MVS partial match decode failed")
                            .with_reason(format!("There is not tile context at {tile_id} index")),
                    })?;

                    let match_id = tile.match_id.ok_or(Error::Other {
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

                    let match_tile = self.tiles.get(match_id).ok_or(Error::Other {
                        context: ErrorContext::new("MVS partial Match decode failed")
                            .with_reason(format!("There is not tile context at {tile_id} index")),
                    })?;

                    if match_tile.seq_id == tile.seq_id {
                        let match_y = (match_id / self.tiles_per_row) * MVS_TILE_SIZE;
                        let match_x = (match_id % self.tiles_per_row) * MVS_TILE_SIZE;

                        let rectangle_width = usize::from(rectangle.width());
                        let rectangle_height = usize::from(rectangle.height());

                        // copy directly if matched tile is within the Rectangle otherwise copy from Framebuffer
                        if (match_y >= y_start && match_y < y_start + rectangle_height)
                            && (match_x >= x_start && match_x < x_start + rectangle_width)
                        {
                            self.copy_tile(tile_id, match_id, rectangle, framebuffer)?
                        } else {
                            let mut match_tile = Rectangle::init(
                                cast_int!(match_x, "MVS Primary decode", "x_tile")?,
                                cast_int!(match_y, "MVS Primary decode", "y_tile")?,
                                cast_int!(
                                    normalize_tile_width_framebuffer(match_x, framebuffer),
                                    "MVS Primary decode",
                                    "Rectangle width"
                                )?,
                                cast_int!(
                                    normalize_tile_height_framebuffer(match_y, framebuffer),
                                    "MVS Primary decode",
                                    "Rectangle height"
                                )?,
                                COLOR_DARK,
                            );
                            framebuffer.copy_region_into(&mut match_tile).unwrap();

                            self.draw_tile(tile_id, match_tile.pixels(), rectangle, framebuffer)?
                        }
                    }
                }
                PartialTileType::Cached => {
                    let cached = if check_bitreader!(body_reader.read_bool()) {
                        self.cache.last_accessed()?
                    } else {
                        self.cache
                            .get(usize::from(check_bitreader!(body_reader.read_u16(16))))?
                    };

                    self.draw_dct_tile(tile_id, &cached, rectangle, framebuffer)?
                }
            }

            x_tile += MVS_TILE_SIZE;
            if x_tile >= (x_start + usize::from(rectangle.width())) {
                y_tile += MVS_TILE_SIZE;

                if y_tile < (y_start + usize::from(rectangle.height())) {
                    x_tile = x_start;
                }
            }
        }

        mvs_partial_decode_check_end_marker(&mut body_reader)
    }

    fn decode_quantization(&mut self, quantization: MvsQuantizationHeader) -> Result<(), Error> {
        self.luminance_multipliers = create_multiplier_table(quantization.luminance_quantization);
        self.chrominance_multipliers = create_multiplier_table(quantization.chrominance_quantization);

        Ok(())
    }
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
    fidelity_size: u8,
    body_reader: &mut BitReader,
    coeffs: &mut [i16; 64],
) -> Result<(), Error> {
    let mut coeff_index = 1usize;

    /* AC high coefficients */

    while coeff_index < 6 {
        let ac_factor = if fidelity_size >= 15 {
            if coeff_index < usize::from(fidelity_size) {
                2i16
            } else {
                8i16
            }
        } else if coeff_index < usize::from(fidelity_size) {
            8i16
        } else {
            16i16
        };

        if check_bitreader!(body_reader.read_bool()) {
            let ac = expand_ac_rice_high(body_reader)? * ac_factor;

            coeffs[MVS_JPEG_TRANSPOSE_ORDER[coeff_index]] = ac;
            coeff_index += 1;
        } else {
            let (ac_type, ac_value) = {
                let ac_factor: u32 = cast_int!(ac_factor, "AC coefficients", "ac factor")?;
                let coeff_index: u32 = cast_int!(ac_factor, "AC coefficients", "coeff index")?;
                expand_ac_special(body_reader, ac_factor, coeff_index)?
            };
            if ac_type != 1 {
                coeffs[MVS_JPEG_TRANSPOSE_ORDER[coeff_index]] = ac_value;

                coeff_index += 1;
            } else if ac_value == 0 {
                coeff_index = 65;
            } else {
                let ac_value: usize = cast_int!(ac_value, "AC coefficients", "ac value")?;
                coeff_index += ac_value;
            }
        }
    }

    /* AC low coefficients */

    while coeff_index < 64 {
        let ac_factor = if fidelity_size >= 15 {
            if coeff_index < usize::from(fidelity_size) {
                2i16
            } else {
                8i16
            }
        } else if coeff_index < usize::from(fidelity_size) {
            8i16
        } else {
            16i16
        };

        if check_bitreader!(body_reader.read_bool()) {
            let ac = expand_ac_rice_low(body_reader).unwrap() * ac_factor;

            coeffs[MVS_JPEG_TRANSPOSE_ORDER[coeff_index]] = ac;
            coeff_index += 1;
        } else {
            let (ac_type, ac_value) = {
                let ac_factor: u32 = cast_int!(ac_factor, "AC coefficients", "ac factor")?;
                let coeff_index: u32 = cast_int!(ac_factor, "AC coefficients", "coeff index")?;
                expand_ac_special(body_reader, ac_factor, coeff_index)?
            };

            if ac_type != 1 {
                coeffs[MVS_JPEG_TRANSPOSE_ORDER[coeff_index]] = ac_value;

                coeff_index += 1;
            } else if ac_value == 0 {
                coeff_index = 65;
            } else {
                let ac_value: usize = cast_int!(ac_value, "AC coefficients", "ac value")?;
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
    fn decode(&mut self, raw_data: &[u8], framebuffer: &Framebuffer, rectangle: &mut Rectangle) -> Result<(), Error> {
        if framebuffer.width()
            < rectangle
                .width()
                .checked_add(rectangle.x_position())
                .unwrap_or(u16::MAX)
            || framebuffer.height()
                < rectangle
                    .height()
                    .checked_add(rectangle.y_position())
                    .unwrap_or(u16::MAX)
        {
            return Err(Error::Other {
                context: ErrorContext::new("invalid Rectangle")
                    .with_reason("specified Rectangle doesn't reference a part of Framebuffer"),
            });
        }

        let mut cursor = ReadCursor::new(raw_data);
        ensure_size!(name: "raw data", in: cursor, size: 1);

        let update_type = MvsUpdateType::decode_cursor(&mut cursor)?;
        trace!(?update_type, "MVS received update type");
        match update_type {
            MvsUpdateType::Primary(header) => self.decode_primary(header, &mut cursor, framebuffer, rectangle)?,
            MvsUpdateType::Partial(header) => self.decode_partial(header, &mut cursor, framebuffer, rectangle)?,
            MvsUpdateType::Quantization(quantization) => self.decode_quantization(quantization)?,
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
