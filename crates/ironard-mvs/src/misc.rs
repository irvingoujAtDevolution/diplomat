use alloc::format;
use alloc::vec::Vec;

use ironvnc_core::{Error, ErrorContext};
use ironvnc_graphics::{Framebuffer, Region};
use wide::i16x8;

#[cfg_attr(
    not(feature = "internal"),
    expect(
        unreachable_pub,
        reason = "allowed to trigger when compiling without `internal` feature enabled"
    )
)]
pub const MVS_TILE_SIZE: usize = 8;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Tile {
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
}

impl Tile {
    pub fn new(tile_id: usize, tiles_per_row: usize) -> Tile {
        Tile {
            left: (tile_id % tiles_per_row) * MVS_TILE_SIZE,
            top: (tile_id / tiles_per_row) * MVS_TILE_SIZE,
            width: MVS_TILE_SIZE,
            height: MVS_TILE_SIZE,
        }
    }

    /// # Errors
    ///
    /// Returns an error in case the [`Tile`]'s top-left corner lays outside
    /// the `[left..left + width]` x-range or the `[top..top + height]` y-range.
    pub fn normalize_tile(&self, left: usize, top: usize, width: usize, height: usize) -> Result<Tile, Error> {
        let left_max = left + width;
        if !(left..left_max).contains(&self.left) {
            return Err(Error::Other {
                context: ErrorContext::new("tile lays out of valid x position range").with_reason(format!(
                    "tile x position: {}, valid x range {left}..{left_max}",
                    self.left
                )),
            });
        }

        let top_max = top + height;
        if !(top..top_max).contains(&self.top) {
            return Err(Error::Other {
                context: ErrorContext::new("tile lays out of valid y position range")
                    .with_reason(format!("tile y position: {}, valid y range {top}..{top_max}", self.top)),
            });
        }

        let mut tile = *self;

        tile.width = Self::normalize_dimension(self.left, left, width);

        tile.height = Self::normalize_dimension(self.top, top, height);

        Ok(tile)
    }

    /// # Errors
    ///
    /// Returns an error in case the [`Tile`]'s top-left corner lays outside
    /// the `[region.left..region.left + region.width]` x-range
    /// or the `[region.top..region.top + region.height]` y-range.
    pub fn normalize_tile_region(&self, region: Region) -> Result<Tile, Error> {
        let tile = self.normalize_tile(region.left, region.top, region.width, region.height)?;
        Ok(tile)
    }

    /// # Errors
    ///
    /// Returns an error in case the [`Tile`]'s top-left corner lays outside
    /// the `[0..framebuffer.width()]` x-range or the `[0..framebuffer.height()]` y-range.
    pub fn normalize_tile_framebuffer(&self, framebuffer: &Framebuffer) -> Result<Tile, Error> {
        let tile = self.normalize_tile(0, 0, framebuffer.width(), framebuffer.height())?;

        Ok(tile)
    }

    fn normalize_dimension(position: usize, dimension_offset: usize, dimension_max_distance: usize) -> usize {
        if position + MVS_TILE_SIZE - dimension_offset > dimension_max_distance {
            dimension_max_distance - (position - dimension_offset)
        } else {
            MVS_TILE_SIZE
        }
    }
}

#[cfg_attr(
    not(feature = "internal"),
    expect(
        unreachable_pub,
        reason = "allowed to trigger when compiling without `internal` feature enabled"
    )
)]
pub fn create_multiplier_table(quantization: &[u8]) -> Vec<i16> {
    let mut table = quantization.iter().take(64).copied().map(i16::from).collect::<Vec<_>>();
    table.resize(64 * 2, 0);

    let mut k: usize = 0;
    for i in 0..8 {
        for j in 0..8 {
            table[64 + (j * 8) + i] = i16::from(quantization[k]) * 16;
            k += 1;
        }
    }

    table
}

#[cfg_attr(
    not(feature = "internal"),
    expect(
        unreachable_pub,
        reason = "allowed to trigger when compiling without `internal` feature enabled"
    )
)]
pub fn i16x8_array_from_slice(slice: &[i16]) -> [i16x8; 8] {
    let mut tmp = [i16x8::new([0; 8]); 8];
    for (item, array) in tmp.iter_mut().zip(slice.chunks(8)) {
        *item = i16x8::from_slice_unaligned(array);
    }

    tmp
}
