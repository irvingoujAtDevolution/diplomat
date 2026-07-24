use core::num::NonZeroUsize;

use anyhow::bail;
use ironvnc_graphics::BYTES_PER_PIXEL;

/// A rectangular region of raw pixel bytes in BGRA pixel layout.
#[derive(Debug, Clone)]
pub struct PixelRegion {
    pub(crate) left: usize,
    pub(crate) top: usize,
    pub(crate) width: NonZeroUsize,
    pub(crate) height: NonZeroUsize,
    /// Raw pixel bytes, `width * height * BYTES_PER_PIXEL` bytes.
    pub(crate) pixels: Vec<u8>,
}

impl PixelRegion {
    pub fn new(
        left: usize,
        top: usize,
        width: NonZeroUsize,
        height: NonZeroUsize,
        pixels: Vec<u8>,
    ) -> anyhow::Result<Self> {
        if pixels.len() != width.get() * height.get() * BYTES_PER_PIXEL {
            bail!("Pixel buffer length does not match dimensions");
        }
        Ok(Self {
            left,
            top,
            width,
            height,
            pixels,
        })
    }

    pub fn left(&self) -> usize {
        self.left
    }

    pub fn top(&self) -> usize {
        self.top
    }

    pub fn width(&self) -> NonZeroUsize {
        self.width
    }

    pub fn height(&self) -> NonZeroUsize {
        self.height
    }

    /// Returns the raw bytes reinterpreted as a `&[u32]` slice.
    pub fn pixels(&self) -> &[u32] {
        // SAFETY: The backing `Vec<u8>` is always `width * height * 4` bytes with proper alignment
        // guaranteed by the allocation.
        let (prefix, pixels, suffix) = unsafe { self.pixels.as_slice().align_to::<u32>() };
        debug_assert!(
            prefix.is_empty() && suffix.is_empty(),
            "pixel buffer is not u32-aligned"
        );
        pixels
    }
}
