use alloc::vec::Vec;

use ironvnc_graphics::{Framebuffer, Rectangle};

use crate::MVS_TILE_SIZE;

pub fn normalize_tile_position(position: usize, distance: usize, offset: usize) -> usize {
    if position + MVS_TILE_SIZE - offset > distance {
        distance.saturating_sub(position - offset)
    } else {
        MVS_TILE_SIZE
    }
}

pub fn normalize_tile_width(x: usize, rectangle: &Rectangle) -> usize {
    normalize_tile_position(x, usize::from(rectangle.width()), usize::from(rectangle.x_position()))
}

pub fn normalize_tile_width_framebuffer(x: usize, framebuffer: &Framebuffer) -> usize {
    normalize_tile_position(x, usize::from(framebuffer.width()), 0)
}

pub fn normalize_tile_height(y: usize, rectangle: &Rectangle) -> usize {
    normalize_tile_position(y, usize::from(rectangle.height()), usize::from(rectangle.y_position()))
}

pub fn normalize_tile_height_framebuffer(y: usize, framebuffer: &Framebuffer) -> usize {
    normalize_tile_position(y, usize::from(framebuffer.height()), 0)
}

pub fn create_multiplier_table(quantization: &[u8]) -> Vec<u16> {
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
