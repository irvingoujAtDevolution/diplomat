use alloc::vec::Vec;

use crate::RGBA8;

/// Represents decoded pointer icon bitmap with RGBA pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointerIcon {
    hotspot_x: u16,
    hotspot_y: u16,
    width: u16,
    height: u16,
    pixels_rgba: Vec<RGBA8>,
}

impl PointerIcon {
    /// Creates new empty [`PointerIcon`] (used as a placeholder for invalid cursor image)
    pub fn new_empty() -> Self {
        Self {
            hotspot_x: 0,
            hotspot_y: 0,
            width: 0,
            height: 0,
            pixels_rgba: Default::default(),
        }
    }

    /// Initializes buffer with capacity for `size` pixels. This is method is provided to reduce
    /// memory allocations when decoding pointer image.
    pub fn init_with_capacity(&mut self, size: usize) -> &mut Vec<RGBA8> {
        if self.pixels_rgba.capacity() < size {
            let bytes_to_reserve = size.checked_sub(self.pixels_rgba.len()).unwrap();
            self.pixels_rgba.reserve(bytes_to_reserve);
        }

        self.pixels_rgba.clear();
        // Make sure we keep pointer image in invalid state until we call [`PointerIcon::commit`]
        self.width = 0;
        self.height = 0;

        &mut self.pixels_rgba
    }

    /// Set pointer image size and mark it as valid for usage.
    pub fn commit(&mut self, hotspot_x: u16, hotspot_y: u16, width: u16, height: u16) {
        self.hotspot_x = hotspot_x;
        self.hotspot_y = hotspot_y;
        self.width = width;
        self.height = height;
    }

    /// Returns `true` if pointer image buffer is valid and can be used.
    pub fn is_valid(&self) -> bool {
        self.width > 0 && self.height > 0
    }

    pub fn hotspot_x(&self) -> u16 {
        self.hotspot_x
    }

    pub fn hotspot_y(&self) -> u16 {
        self.hotspot_y
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    pub fn pixels_rgba(&self) -> &[RGBA8] {
        &self.pixels_rgba
    }
}
