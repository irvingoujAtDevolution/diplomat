#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

#[macro_use]
extern crate tracing;

mod cache;
mod constants;
mod derived_table;
mod golomb_rice;
mod update_type;
mod ycbcr;

use alloc::vec::Vec;
use alloc::{format, vec};
use core::cmp;
use core::fmt::Debug;

use bitreader::BitReader;
use constants::{MVS_CHROMINANCE_QUANTIZATION, MVS_LUMINANCE_QUANTIZATION};
use derived_table::DerivedTable;
use ironvnc_graphics::{Color, Framebuffer, PixelsDecoder, Rectangle};
use ironvnc_pdu::cursor::ReadCursor;
use ironvnc_pdu::string::VncString;
use ironvnc_pdu::{cast_int, ensure_size, Error, ErrorContext, PduDecode};

use crate::cache::{MvsCache, MvsCacheEntry};
use crate::constants::MVS_JPEG_TRANSPOSE_ORDER;
use crate::golomb_rice::{expand_ac_rice_high, expand_ac_rice_low, expand_ac_special, expand_dc_rice};
use crate::update_type::{
    MvsPartialHeader, MvsPrimaryHeader, MvsQuantizationHeader, MvsUpdateType, PartialTileType, PrimaryTileType,
};
use crate::ycbcr::ycc2_67bit_to_rgb;

#[rustfmt::skip]
pub use crate::ycbcr::YCbCr;

const MVS_TILE_SIZE: usize = 8;

const MVS_PRIMARY_END_MARKER: u8 = 0x6D;
const MVS_PARTIAL_END_MARKER: u32 = 0x6D7673;

const MVS_HIGH_QUALITY_COUNT: u8 = 15;

macro_rules! check_bitreader {
    ($result:expr, $context:expr) => {{
        $result.map_err(|err| ironvnc_pdu::Error::Other {
            context: ironvnc_pdu::ErrorContext::new($context).with_reason(alloc::string::ToString::to_string(&err)),
        })?
    }};
    ($result:expr) => {{
        check_bitreader!($result, "BitReader failed")
    }};
}

pub(crate) use check_bitreader;

#[derive(Debug)]
pub struct MvsDecoder {
    cache: MvsCache,
    seq_iq: usize,
    tiles: Vec<TileContext>,
    tiles_per_row: usize,
    luminance_multipliers: Vec<u16>,
    chrominance_multipliers: Vec<u16>,
    huff_derived_table: DerivedTable,
    coeffs: YCbCr,
}

impl MvsDecoder {
    pub fn new(width: usize, height: usize) -> Result<Self, Error> {
        if width == 0 || height == 0 {
            return Err(Error::Other {
                context: ErrorContext::new("Invalid width or height")
                    .with_reason(format!("width: {width}, height: {height}")),
            });
        }

        let tiles_per_row: usize = (width + 7) / MVS_TILE_SIZE;
        let tiles_per_col: usize = (height + 7) / MVS_TILE_SIZE;

        Ok(MvsDecoder {
            cache: MvsCache::new(),
            seq_iq: 0,
            tiles: vec![TileContext::new(); tiles_per_row * tiles_per_col],
            tiles_per_row,
            luminance_multipliers: create_multiplier_table(&MVS_LUMINANCE_QUANTIZATION),
            chrominance_multipliers: create_multiplier_table(&MVS_CHROMINANCE_QUANTIZATION),
            huff_derived_table: DerivedTable::new()?,
            coeffs: YCbCr::default(),
        })
    }

    fn decode_primary(
        &mut self,
        mut header: MvsPrimaryHeader,
        cursor: &mut ReadCursor,
        framebuffer: &Framebuffer,
        rectangle: &mut Rectangle,
    ) -> Result<(), Error> {
        self.seq_iq += 1;

        let x_start = usize::from(rectangle.x_position());
        let y_start = usize::from(rectangle.y_position());

        let mut x_tile = x_start;
        let mut y_tile = y_start;

        let mut body_reader = BitReader::new(cursor.read_remaining());

        let mut last_coeffs = YCbCr::default();
        let mut fidelity_size = 0;

        let mut color0 = Color::DARK;
        let mut color1 = Color::WHITE;
        let mut color2 = Color {
            red: 0xB5,
            green: 0xD5,
            blue: 0xFE,
        };

        while x_tile < x_start + usize::from(rectangle.width()) && y_tile < y_start + usize::from(rectangle.height()) {
            let (tp, mut count) = header.read_primary_tile_type()?;

            trace!(update_type = ?tp, tiles_count = count, "MVS primary tile");
            loop {
                let tile_id = ((y_tile / MVS_TILE_SIZE) * self.tiles_per_row) + (x_tile / MVS_TILE_SIZE);

                {
                    let tile = self.tiles.get_mut(tile_id).ok_or(Error::Other {
                        context: ErrorContext::new("MVS partial decode failed")
                            .with_reason(format!("There is not tile context at {tile_id} index")),
                    })?;

                    tile.seq_id = self.seq_iq;
                }
                match tp {
                    PrimaryTileType::White => {
                        let whites = [Color::WHITE; MVS_TILE_SIZE * MVS_TILE_SIZE];
                        self.draw_tile(tile_id, &whites, rectangle, framebuffer)?;
                    }
                    PrimaryTileType::LastMatch => {
                        if tile_id == 0 {
                            return Err(Error::Other {
                                context: ErrorContext::new("LastMatch with tile id equal to zero"),
                            });
                        }

                        let match_id = if x_tile == x_start {
                            tile_id.saturating_sub(self.tiles_per_row) + usize::from(rectangle.width() / 8) - 1
                        } else {
                            tile_id - 1
                        };

                        self.copy_tile(tile_id, match_id, rectangle, framebuffer)?;
                        let tile = self.tiles.get_mut(tile_id).ok_or(Error::Other {
                            context: ErrorContext::new("MVS partial LastMatch decode failed")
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
                            Color::WHITE,
                            Color::DARK,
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
                                &vec![color0; MVS_TILE_SIZE * MVS_TILE_SIZE],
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
                        if !use_last_coeffs {
                            let use_saved = check_bitreader!(body_reader.read_u8(2));

                            fidelity_size = if (use_saved & 0x01) != 0 {
                                header.quality_low
                            } else {
                                header.quality_high
                            };

                            self.coeffs = YCbCr::default();
                            if (use_saved & 0x02) != 0 {
                                self.coeffs.cb[0] = last_coeffs.cb[0];
                                self.coeffs.cr[0] = last_coeffs.cr[0];
                            } else {
                                let cb = expand_dc_rice(&mut body_reader)?;
                                self.coeffs.cb[0] = 2 * (last_coeffs.cb[0] / 2 - cb);

                                let cr = expand_dc_rice(&mut body_reader)?;
                                self.coeffs.cr[0] = 2 * (last_coeffs.cr[0] / 2 - cr);
                            }

                            let y = expand_dc_rice(&mut body_reader)?;
                            self.coeffs.y[0] = last_coeffs.y[0] - y;

                            dct_calculate_ac_coefficients(fidelity_size, &mut body_reader, &mut self.coeffs.y)?;
                            last_coeffs = self.coeffs;
                        } else {
                            self.coeffs = last_coeffs;
                        }

                        tile.fidelity_size = fidelity_size;

                        for (i, y) in tile.y.iter_mut().enumerate() {
                            *y = cast_int!(
                                self.coeffs.y[MVS_JPEG_TRANSPOSE_ORDER[i]],
                                "MVS decode primary",
                                "tile y save"
                            )?;
                        }

                        tile.cr = cast_int!(self.coeffs.cr[0], "MVS decode primary", "tile cr save")?;
                        tile.cb = cast_int!(self.coeffs.cb[0], "MVS decode primary", "tile cb save")?;

                        self.draw_dct_tile(tile_id, &self.coeffs, rectangle, framebuffer)?;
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
        first: Color,
        second: Color,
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
        pixels: &[Color],
        rectangle: &mut Rectangle,
        framebuffer: &Framebuffer,
    ) -> Result<(), Error> {
        let y_tile = (tile_id / self.tiles_per_row) * MVS_TILE_SIZE;
        let x_tile = (tile_id % self.tiles_per_row) * MVS_TILE_SIZE;

        let row_max = normalize_tile_height(y_tile, rectangle);
        let col_max = normalize_tile_width(x_tile, rectangle);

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

        while x_tile < x_start + usize::from(rectangle.width()) && y_tile < y_start + usize::from(rectangle.height()) {
            let tile_id = ((y_tile / MVS_TILE_SIZE) * self.tiles_per_row) + (x_tile / MVS_TILE_SIZE);

            let tp = PartialTileType::try_from(check_bitreader!(body_reader.read_u8(2)))?;
            trace!(?tp, "MVS partial tile type update");
            match tp {
                PartialTileType::None => {
                    // This tile update does nothing, but we need paint the current tile with its current pixels
                    // as otherwise we will a dark square at the its place
                    let width = normalize_tile_width(x_tile, rectangle);
                    let height = normalize_tile_height(y_tile, rectangle);

                    let mut rect = Rectangle::init(
                        cast_int!(x_tile, "MVS Primary decode", "x_tile")?,
                        cast_int!(y_tile, "MVS Primary decode", "y_tile")?,
                        cast_int!(width, "MVS Primary decode", "Rectangle width")?,
                        cast_int!(height, "MVS Primary decode", "Rectangle height")?,
                        Color::DARK,
                    );
                    framebuffer.get_rectangle(&mut rect)?;
                    self.draw_tile(tile_id, rect.pixels(), rectangle, framebuffer)?;
                }
                PartialTileType::Dct => {
                    let tile = self.tiles.get_mut(tile_id).ok_or(Error::Other {
                        context: ErrorContext::new("MVS partial DCT decode failed")
                            .with_reason(format!("There is not tile context at {tile_id} index")),
                    })?;

                    let mut coeffs = YCbCr::default();
                    let mut cache_entry = MvsCacheEntry::default();

                    /* Y coefficients */
                    coeffs.y = mvs_partial_dct_calc_y_coeff(tile, &mut body_reader)?;

                    for (jpeg_index, cache_coeff) in MVS_JPEG_TRANSPOSE_ORDER.iter().zip(cache_entry.y.iter_mut()) {
                        *cache_coeff = cast_int!(coeffs.y[*jpeg_index], "MVS partial decode DCT", "cache coeff")?;
                    }

                    /* Cr coefficients */
                    coeffs.cr[0] = mvs_partial_dct_read_new_coeff_one_bit(tile.cr, &mut body_reader)?;
                    self.huff_derived_table
                        .expand_huff(&mut body_reader, usize::from(cr_count), &mut coeffs.cr)?;

                    for (jpeg_index, cache_coeff) in MVS_JPEG_TRANSPOSE_ORDER.iter().zip(cache_entry.cr.iter_mut()) {
                        *cache_coeff = cast_int!(coeffs.cr[*jpeg_index], "MVS partial decode DCT", "cache coeff")?;
                    }

                    /* Cb coefficients */
                    coeffs.cb[0] = mvs_partial_dct_read_new_coeff_one_bit(tile.cb, &mut body_reader)?;
                    self.huff_derived_table
                        .expand_huff(&mut body_reader, usize::from(cb_count), &mut coeffs.cb)?;

                    for (jpeg_index, cache_coeff) in MVS_JPEG_TRANSPOSE_ORDER.iter().zip(cache_entry.cb.iter_mut()) {
                        *cache_coeff = cast_int!(coeffs.cb[*jpeg_index], "MVS partial decode DCT", "cache coeff")?;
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
                        self.copy_tile(tile_id, match_id, rectangle, framebuffer)?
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
            .iter()
            .zip(tile.y.iter())
            .take(fidelity_size)
            .skip(coeff_index)
        {
            y[*jpeg_index] = mvs_partial_dct_read_new_coeff(*old_coeff, reader, 3)?;
        }

        for (jpeg_index, old_coeff) in MVS_JPEG_TRANSPOSE_ORDER
            .iter()
            .zip(tile.y.iter())
            .take(coeff_count)
            .skip(usize::from(tile.fidelity_size) + fidelity_index)
        {
            y[*jpeg_index] = mvs_partial_dct_read_new_coeff(*old_coeff, reader, 4)?;
        }
    } else {
        for (jpeg_index, old_coeff) in MVS_JPEG_TRANSPOSE_ORDER
            .iter()
            .zip(tile.y.iter())
            .take(fidelity_size)
            .skip(coeff_index)
        {
            y[*jpeg_index] = mvs_partial_dct_read_new_coeff_one_bit(*old_coeff, reader)?;
        }

        for (jpeg_index, old_coeff) in MVS_JPEG_TRANSPOSE_ORDER
            .iter()
            .zip(tile.y.iter())
            .take(coeff_count)
            .skip(usize::from(tile.fidelity_size) + fidelity_index)
        {
            y[*jpeg_index] = mvs_partial_dct_read_new_coeff(*old_coeff, reader, 3)?;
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

fn create_multiplier_table(quantization: &[u8]) -> Vec<u16> {
    let mut table = quantization
        .iter()
        .take(64)
        .copied()
        .map(u16::from)
        .collect::<Vec<u16>>();
    table.resize(64 * 2, 0);

    let mut k: usize = 0;
    for i in 0..8 {
        for j in 0..8 {
            table[64 + (j * 8) + i] = u16::from(quantization[k]) * 16;
            k += 1;
        }
    }

    table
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

fn normalize_tile_width(x: usize, rectangle: &Rectangle) -> usize {
    let width = usize::from(rectangle.width());
    if x + MVS_TILE_SIZE - usize::from(rectangle.x_position()) > width {
        width.saturating_sub(x)
    } else {
        MVS_TILE_SIZE
    }
}

fn normalize_tile_height(y: usize, rectangle: &Rectangle) -> usize {
    let height = usize::from(rectangle.height());
    if y + MVS_TILE_SIZE - usize::from(rectangle.y_position()) > height {
        height.saturating_sub(y)
    } else {
        MVS_TILE_SIZE
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    extern crate std;

    use super::*;

    const LUMINANCE_QUANTIZATION: [u8; 64] = [
        0x08, 0x05, 0x05, 0x07, 0x0c, 0x0b, 0x0c, 0x10, 0x05, 0x06, 0x05, 0x05, 0x0d, 0x09, 0x09, 0x0b, 0x06, 0x06,
        0x07, 0x0c, 0x0a, 0x0a, 0x0b, 0x0e, 0x06, 0x08, 0x07, 0x0a, 0x0b, 0x0c, 0x11, 0x11, 0x08, 0x0b, 0x09, 0x0c,
        0x0f, 0x10, 0x11, 0x16, 0x0c, 0x0a, 0x08, 0x0d, 0x11, 0x14, 0x16, 0x1b, 0x0f, 0x11, 0x0e, 0x0f, 0x11, 0x16,
        0x1b, 0x20, 0x11, 0x0f, 0x10, 0x13, 0x16, 0x1b, 0x20, 0x25,
    ];

    const CHROMINANCE_QUANTIZATION: [u8; 64] = [
        0x08, 0x05, 0x05, 0x07, 0x0c, 0x0b, 0x0c, 0x10, 0x05, 0x06, 0x05, 0x05, 0x0d, 0x09, 0x09, 0x0b, 0x06, 0x06,
        0x07, 0x0c, 0x0a, 0x0a, 0x0b, 0x0e, 0x06, 0x08, 0x07, 0x0a, 0x0b, 0x0c, 0x11, 0x11, 0x08, 0x0b, 0x09, 0x0c,
        0x0f, 0x10, 0x11, 0x16, 0x0c, 0x0a, 0x08, 0x0d, 0x11, 0x14, 0x16, 0x1b, 0x0f, 0x11, 0x0e, 0x0f, 0x11, 0x16,
        0x1b, 0x20, 0x11, 0x0f, 0x10, 0x13, 0x16, 0x1b, 0x20, 0x25,
    ];

    #[test]
    fn test_luminance_multiplier() {
        let expected_luminance_multiplier = vec![
            16, 11, 11, 14, 24, 22, 24, 33, 11, 12, 11, 11, 26, 18, 19, 23, 13, 13, 14, 24, 20, 21, 22, 28, 13, 17, 14,
            21, 23, 25, 34, 34, 17, 22, 18, 25, 31, 32, 34, 44, 24, 20, 17, 27, 35, 40, 44, 54, 30, 35, 28, 30, 34, 44,
            54, 64, 35, 30, 33, 38, 45, 55, 65, 75, 256, 176, 208, 208, 272, 384, 480, 560, 176, 192, 208, 272, 352,
            320, 560, 480, 176, 176, 224, 224, 288, 272, 448, 528, 224, 176, 384, 336, 400, 432, 480, 608, 384, 416,
            320, 368, 496, 560, 544, 720, 352, 288, 336, 400, 512, 640, 704, 880, 384, 304, 352, 544, 544, 704, 864,
            1040, 528, 368, 448, 544, 704, 864, 1024, 1200,
        ];
        let luminance_multiplier = create_multiplier_table(&MVS_LUMINANCE_QUANTIZATION);

        assert_eq!(expected_luminance_multiplier, luminance_multiplier);
    }

    #[test]
    fn test_chrominance_multiplier() {
        let expected_chrominance_multiplier = vec![
            19, 19, 24, 47, 76, 99, 99, 99, 19, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99,
            99, 99, 99, 99, 99, 76, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
            99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 304, 304, 384, 752, 1216, 1584, 1584, 1584, 304, 336, 416, 1056,
            1584, 1584, 1584, 1584, 384, 416, 896, 1584, 1584, 1584, 1584, 1584, 752, 1056, 1584, 1584, 1584, 1584,
            1584, 1584, 1216, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584,
            1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584, 1584,
        ];
        let chrominance_multiplier = create_multiplier_table(&MVS_CHROMINANCE_QUANTIZATION);

        assert_eq!(expected_chrominance_multiplier, chrominance_multiplier);
    }

    #[test]
    fn mvs_primary_white_decode() {
        let mvs_message_white = [0x00, 0x0F, 0x19, 0x00, 0x00, 0x0B, 0x0F, 0xDD, 0x9D, 0x36, 0x80, 0x6D];

        let framebuffer = Framebuffer::init(800, 600, Color::DARK);
        let mut rectangle = Rectangle::init(0, 0, 800, 600, Color::DARK);

        let mut decoder = MvsDecoder::new(800, 600).expect("MvsDecoder::new shouldn't fail");
        decoder
            .decode(&mvs_message_white, &framebuffer, &mut rectangle)
            .unwrap();

        assert!(rectangle.pixels().iter().all(|pixel| pixel == &Color::WHITE));
    }

    #[test]
    fn mvs_primary_black_white_decode() {
        // chessboard pattern
        let mvs_message_black_white = [
            0x00, 0x0F, 0x19, 0x00, 0x00, 0x0B, 0x31, 0xFD, 0xD1, 0xD3, 0x68, 0x00, 0xF0, 0xF0, 0xF0, 0xF0, 0x0F, 0x0F,
            0x0F, 0x0F, 0x6D,
        ];

        let framebuffer = Framebuffer::init(800, 600, Color::DARK);
        let mut rectangle = Rectangle::init(0, 0, 800, 600, Color::DARK);

        let mut decoder = MvsDecoder::new(800, 600).expect("MvsDecoder::new shouldn't fail");
        decoder
            .decode(&mvs_message_black_white, &framebuffer, &mut rectangle)
            .unwrap();

        let line_size = 400;
        for (i, pair) in rectangle.pixels().chunks(8).enumerate() {
            let (first, second) = if (i / line_size) % 2 == 0 {
                (Color::WHITE, Color::DARK)
            } else {
                (Color::DARK, Color::WHITE)
            };

            assert!(pair[0..4].iter().all(|color| color == &first) && pair[4..].iter().all(|color| color == &second))
        }
    }

    #[test]
    fn mvs_primary_aqua_blue_decode() {
        let mvs_message_aqua_blue = [
            0x00, 0x0F, 0x19, 0x00, 0x00, 0x0B, 0x41, 0xFD, 0xD1, 0xD3, 0x68, 0x1C, 0xAB, 0x61, 0xB4,
        ];

        let framebuffer = Framebuffer::init(800, 600, Color::DARK);
        let mut rectangle = Rectangle::init(0, 0, 800, 600, Color::DARK);

        let mut decoder = MvsDecoder::new(800, 600).expect("MvsDecoder::new shouldn't fail");
        decoder
            .decode(&mvs_message_aqua_blue, &framebuffer, &mut rectangle)
            .unwrap();
        let expected = Color {
            red: 0x45,
            green: 0x7A,
            blue: 0xC0,
        };

        assert!(rectangle.pixels().iter().all(|color| color == &expected));
    }

    #[test]
    fn mvs_two_color_black_decode() {
        let mvs_message_black = [
            0x00, 0x0F, 0x19, 0x00, 0x00, 0x0B, 0x41, 0xFD, 0xD1, 0xD3, 0x68, 0x00, 0x60, 0x81, 0xB4,
        ];

        let framebuffer = Framebuffer::init(800, 600, Color::DARK);
        let mut rectangle = Rectangle::init(0, 0, 800, 600, Color::DARK);

        let mut decoder = MvsDecoder::new(800, 600).expect("MvsDecoder::new shouldn't fail");
        decoder
            .decode(&mvs_message_black, &framebuffer, &mut rectangle)
            .unwrap();

        let expected = Color {
            red: 0x01,
            green: 0x01,
            blue: 0x01,
        };

        assert!(rectangle.pixels().iter().all(|color| color == &expected));
    }

    #[test]
    fn ycc2_67bit_to_rgb_convert() {
        let ycbcr = 0x0065A86B;
        let y = usize::try_from((ycbcr >> 16) & 0xFF).unwrap();
        let cb = usize::try_from((ycbcr >> 8) & 0xFF).unwrap();
        let cr = usize::try_from(ycbcr & 0xFF).unwrap();

        let expected_color = Color {
            red: 0x48,
            green: 0x66,
            blue: 0xAC,
        };

        assert_eq!(ycc2_67bit_to_rgb(y, cb, cr).unwrap(), expected_color);
    }

    #[test]
    fn mvs_primary_dct_decode() {
        let yellow_blue_diamonds_pattern: [u8; 25] = [
            0x00, 0x0F, 0x19, 0x00, 0x00, 0x0B, 0x51, 0xFD, 0xD1, 0xD3, 0x68, 0x1E, 0xC5, 0xFF, 0x1E, 0xBA, 0xFC, 0x0F,
            0xE8, 0xAC, 0xB0, 0xC0, 0x0D, 0x49, 0xB4,
        ];

        let framebuffer = Framebuffer::init(800, 600, Color::DARK);
        let mut rectangle = Rectangle::init(0, 0, 800, 600, Color::DARK);

        let mut decoder = MvsDecoder::new(800, 600).expect("MvsDecoder::new shouldn't fail");

        let quantization: [u8; 129] = [
            0x02, 0x08, 0x05, 0x05, 0x07, 0x0C, 0x0B, 0x0C, 0x10, 0x05, 0x06, 0x05, 0x05, 0x0D, 0x09, 0x09, 0x0B, 0x06,
            0x06, 0x07, 0x0C, 0x0A, 0x0A, 0x0B, 0x0E, 0x06, 0x08, 0x07, 0x0A, 0x0B, 0x0C, 0x11, 0x11, 0x08, 0x0B, 0x09,
            0x0C, 0x0F, 0x10, 0x11, 0x16, 0x0C, 0x0A, 0x08, 0x0D, 0x11, 0x14, 0x16, 0x1B, 0x0F, 0x11, 0x0E, 0x0F, 0x11,
            0x16, 0x1B, 0x20, 0x11, 0x0F, 0x10, 0x13, 0x16, 0x1B, 0x20, 0x25, 0x09, 0x09, 0x0C, 0x17, 0x26, 0x31, 0x31,
            0x31, 0x09, 0x0A, 0x0D, 0x21, 0x31, 0x31, 0x31, 0x31, 0x0C, 0x0D, 0x1C, 0x31, 0x31, 0x31, 0x31, 0x31, 0x17,
            0x21, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x26, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31,
            0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31,
            0x31, 0x31, 0x31,
        ];

        decoder.decode(&quantization, &framebuffer, &mut rectangle).unwrap();

        decoder
            .decode(&yellow_blue_diamonds_pattern, &framebuffer, &mut rectangle)
            .unwrap();

        let expected_mvs_yellow_blue_decoded = include_bytes!("../test_assets/mvs_test_yellow_blue.bin");

        let expected = expected_mvs_yellow_blue_decoded
            .chunks(4)
            .take(8)
            .map(|bytes| Color::from_xrgb(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])))
            .collect::<Vec<Color>>();

        let actual = rectangle.pixels().iter().take(8).cloned().collect::<Vec<Color>>();
        assert_eq!(&expected, &actual)
    }

    #[test]
    fn mvs_quantization_decode() {
        let mut quantization_message = vec![0x02];
        quantization_message.extend_from_slice(&LUMINANCE_QUANTIZATION);
        quantization_message.extend_from_slice(&CHROMINANCE_QUANTIZATION);

        let framebuffer = Framebuffer::init(800, 600, Color::DARK);
        let mut rectangle = Rectangle::init(0, 0, 800, 600, Color::DARK);

        let mut decoder = MvsDecoder::new(800, 600).expect("MvsDecoder::new shouldn't fail");

        let expected_chrominance_multipliers = create_multiplier_table(&CHROMINANCE_QUANTIZATION);
        let expected_luminance_multipliers = create_multiplier_table(&LUMINANCE_QUANTIZATION);

        decoder
            .decode(&quantization_message, &framebuffer, &mut rectangle)
            .unwrap();

        assert_eq!(decoder.luminance_multipliers, expected_luminance_multipliers);
        assert_eq!(decoder.chrominance_multipliers, expected_chrominance_multipliers);
    }
}
