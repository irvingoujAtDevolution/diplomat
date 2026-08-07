use alloc::vec::Vec;
use alloc::{format, vec};
use core::mem::MaybeUninit;
use core::num::NonZeroUsize;

use imgref::{ImgRef, ImgRefMut, ImgVec};
use ironvnc_core::{CheckedPixelFormat, Error, ErrorContext, ReadCursor};
use rgb::RGB8;

use crate::pixel::DecodePixelFn;

const MAX_REGION_WIDTH: usize = 1 << 16;
const MAX_REGION_HEIGHT: usize = 1 << 16;
/// Bytes per stored pixel for the framebuffer.
pub const BYTES_PER_PIXEL: usize = 4;
const ALPHA_OPAQUE: u8 = 0xFF;

/// Byte length of a `width * height` framebuffer. The dimensions come from `u16` wire values, so on
/// a 64-bit host the product always fits; on wasm32 (`usize == u32`) `width * height * bytes` can
/// overflow, which would silently under-allocate and let later writes run past the buffer. We catch
/// that here so it fails loudly instead of corrupting memory.
fn framebuffer_byte_len(width: usize, height: usize) -> usize {
    width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(BYTES_PER_PIXEL))
        .expect("framebuffer dimensions overflow usize")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Region {
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
}

/// Byte order of a stored pixel, picked to match whatever surface ultimately consumes the bytes
/// so the framebuffer can be handed over without a per-pixel channel swap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum PixelLayout {
    /// Bytes stored R,G,B,255 — what HTML canvas `ImageData` consumes directly.
    Rgba,
    /// Bytes stored B,G,R,255 — what WPF/Avalonia `WriteableBitmap` consumes directly.
    Bgra,
}

impl PixelLayout {
    #[inline]
    fn write_rgb(self, dst: &mut [u8; BYTES_PER_PIXEL], pixel: RGB8) {
        match self {
            PixelLayout::Rgba => {
                dst[0] = pixel.r;
                dst[1] = pixel.g;
                dst[2] = pixel.b;
            }
            PixelLayout::Bgra => {
                dst[0] = pixel.b;
                dst[1] = pixel.g;
                dst[2] = pixel.r;
            }
        }
        dst[3] = ALPHA_OPAQUE;
    }

    #[inline]
    fn read_rgb(self, src: &[u8; BYTES_PER_PIXEL]) -> RGB8 {
        match self {
            PixelLayout::Rgba => RGB8::new(src[0], src[1], src[2]),
            PixelLayout::Bgra => RGB8::new(src[2], src[1], src[0]),
        }
    }
}

pub fn validate_region(region: &Region, framebuffer: &Framebuffer) -> Result<(), Error> {
    if region.width == 0 || region.height == 0 {
        return Err(Error::Other {
            context: ErrorContext::new("region is empty"),
        });
    }

    if region.left > MAX_REGION_WIDTH {
        return Err(Error::Other {
            context: ErrorContext::new("region offset is too big")
                .with_reason(format!("region left: {}, region max: {MAX_REGION_WIDTH}", region.left)),
        });
    }

    if region.top > MAX_REGION_HEIGHT {
        return Err(Error::Other {
            context: ErrorContext::new("region offset is too big")
                .with_reason(format!("region top: {}, region max: {MAX_REGION_HEIGHT}", region.top)),
        });
    }

    if region.width > MAX_REGION_WIDTH {
        return Err(Error::Other {
            context: ErrorContext::new("region is too big").with_reason(format!(
                "region width: {}, region max: {MAX_REGION_WIDTH}",
                region.width
            )),
        });
    }

    if region.height > MAX_REGION_HEIGHT {
        return Err(Error::Other {
            context: ErrorContext::new("region is too big").with_reason(format!(
                "region height: {}, region max: {MAX_REGION_HEIGHT}",
                region.height
            )),
        });
    }

    let right = region.left.checked_add(region.width).ok_or_else(|| Error::Other {
        context: ErrorContext::new("region exceeds framebuffer width"),
    })?;
    let bottom = region.top.checked_add(region.height).ok_or_else(|| Error::Other {
        context: ErrorContext::new("region exceeds framebuffer height"),
    })?;

    if framebuffer.width() < right {
        return Err(Error::Other {
            context: ErrorContext::new("region exceeds framebuffer width").with_reason(alloc::format!(
                "region right: {}, framebuffer width: {}",
                right,
                framebuffer.width()
            )),
        });
    }

    if framebuffer.height() < bottom {
        return Err(Error::Other {
            context: ErrorContext::new("region exceeds framebuffer height").with_reason(alloc::format!(
                "region bottom: {}, framebuffer height: {}",
                bottom,
                framebuffer.height()
            )),
        });
    }

    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImgRegion {
    left: usize,
    top: usize,
    /// INVARIANTS:
    /// - `width` != 0
    /// - `height` != 0
    /// - `pixels.buf().len()` == `width` * `height`
    pixels: ImgVec<RGB8>,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for ImgRegion {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        // Note: width and height are not allowed to be zero as it would trigger an assert in imgref's ImgVec::new
        let width = u.choose_index(512)?;
        let height = u.choose_index(512)?;

        // HACK(fuzz): We return an IncorrectFormat error instead of generating well-formed values directly
        // because historically zero-sized Rectangles were generated.
        if width == 0 || height == 0 {
            return Err(arbitrary::Error::IncorrectFormat);
        }

        Ok(Self {
            left: usize::arbitrary(u)?,
            top: usize::arbitrary(u)?,
            pixels: arbitrary_pixels(u, width, height)?,
        })
    }
}

impl ImgRegion {
    pub fn init(
        x_position: usize,
        y_position: usize,
        width: NonZeroUsize,
        height: NonZeroUsize,
        background_color: RGB8,
    ) -> Self {
        Self {
            left: x_position,
            top: y_position,
            pixels: ImgVec::new(
                vec![background_color; width.get() * height.get()],
                width.get(),
                height.get(),
            ),
        }
    }

    /// Creates a new [ImgRegion].
    ///
    /// INVARIANTS:
    /// - `width` != 0
    /// - `height` != 0
    /// - `pixels.buf().len()` == `width` * `height`
    pub fn new(left: usize, top: usize, pixels: ImgVec<RGB8>) -> Self {
        debug_assert_ne!(pixels.height(), 0);
        debug_assert_ne!(pixels.width(), 0);
        debug_assert_eq!(pixels.buf().len(), pixels.width() * pixels.height());

        Self { left, top, pixels }
    }

    pub fn left(&self) -> usize {
        self.left
    }

    pub fn top(&self) -> usize {
        self.top
    }

    pub fn width(&self) -> NonZeroUsize {
        #[expect(clippy::missing_panics_doc, reason = "panic is not possible per invariant")]
        NonZeroUsize::new(self.pixels.width()).expect("per invariant, width is never zero")
    }

    pub fn height(&self) -> NonZeroUsize {
        #[expect(clippy::missing_panics_doc, reason = "panic is not possible per invariant")]
        NonZeroUsize::new(self.pixels.height()).expect("per invariant, height is never zero")
    }

    /// Returns `self.width()` * `self.height()` amount of pixels.
    pub fn pixels(&self) -> ImgRef<'_, RGB8> {
        self.pixels.as_ref()
    }

    /// Returns `self.width()` * `self.height()` amount of mutable pixels.
    pub fn pixels_mut(&mut self) -> ImgRefMut<'_, RGB8> {
        self.pixels.as_mut()
    }
}

#[derive(Debug, Clone)]
pub struct Framebuffer {
    width: usize,
    height: usize,
    layout: PixelLayout,
    pixels: Vec<u8>,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for Framebuffer {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        // Note: width and height are not allowed to be zero as it would trigger an assert in imgref's ImgVec::new
        let width = u.choose_index(512)?;
        let height = u.choose_index(512)?;

        // HACK(fuzz): We return an IncorrectFormat error instead of generating well-formed values directly
        // because historically zero-sized Rectangles were generated.
        if width == 0 || height == 0 {
            return Err(arbitrary::Error::IncorrectFormat);
        }

        let layout = PixelLayout::arbitrary(u)?;
        Ok(Self::from_pixels(arbitrary_pixels(u, width, height)?, layout))
    }
}

impl Framebuffer {
    pub fn new(width: usize, height: usize, layout: PixelLayout, background_color: RGB8) -> Self {
        let mut framebuffer = Self {
            width: 0,
            height: 0,
            layout,
            pixels: Vec::new(),
        };
        framebuffer.reset_with_color(width, height, background_color);
        framebuffer
    }

    pub fn from_pixels(pixels: ImgVec<RGB8>, layout: PixelLayout) -> Self {
        let width = pixels.width();
        let height = pixels.height();
        let mut framebuffer = Self {
            width,
            height,
            layout,
            pixels: vec![0; framebuffer_byte_len(width, height)],
        };
        let region = framebuffer.full_region();
        framebuffer.fill_region_with_pixels(pixels.as_ref(), region);
        framebuffer
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn layout(&self) -> PixelLayout {
        self.layout
    }

    pub fn to_rgb_image(&self) -> ImgVec<RGB8> {
        self.to_owned_sub_image(0, 0, self.width, self.height)
    }

    pub fn to_rgb_bytes(&self) -> Vec<u8> {
        let layout = self.layout;
        let mut out = Vec::with_capacity(self.width * self.height * 3);
        for pixel in self
            .pixels
            .as_chunks::<BYTES_PER_PIXEL>()
            .0
            .iter()
            .map(|chunk| layout.read_rgb(chunk))
        {
            out.push(pixel.r);
            out.push(pixel.g);
            out.push(pixel.b);
        }
        out
    }

    pub fn reset_with_color(&mut self, width: usize, height: usize, background_color: RGB8) {
        self.width = width;
        self.height = height;
        self.pixels.clear();
        self.pixels.resize(framebuffer_byte_len(width, height), 0);
        let region = self.full_region();
        self.fill_region_with_pixel(background_color, region);
    }

    /// Decode `src` straight into the region in one pass: each pixel is read with `decode` and
    /// converted to the native storage layout at the moment it is written. Keeping the decode and
    /// the write fused in one loop avoids intermediate buffers. The caller must have validated
    /// `region` and sized `src` for it.
    pub fn fill_region_decoding(
        &mut self,
        region: Region,
        src: &[u8],
        source_pixel_format: CheckedPixelFormat,
        display_pixel_format: CheckedPixelFormat,
        decode: DecodePixelFn,
    ) {
        self.debug_assert_region_in_bounds(&region);
        let mut cursor = ReadCursor::new(src);
        let layout = self.layout;
        let row_len = region.width * BYTES_PER_PIXEL;
        for row in region.top..region.top + region.height {
            let start = self.pixel_offset(region.left, row);
            let row_bytes = &mut self.pixels[start..start + row_len];
            for chunk in row_bytes.as_chunks_mut::<BYTES_PER_PIXEL>().0 {
                layout.write_rgb(chunk, decode(&source_pixel_format, &display_pixel_format, &mut cursor));
            }
        }
    }

    /// The caller must have validated `region` against the framebuffer bounds.
    pub fn fill_region_with_pixels(&mut self, pixels: ImgRef<'_, RGB8>, region: Region) {
        self.debug_assert_region_in_bounds(&region);
        let layout = self.layout;
        let row_len = region.width * BYTES_PER_PIXEL;
        for (row, src_row) in (region.top..region.top + region.height).zip(pixels.rows()) {
            let start = self.pixel_offset(region.left, row);
            let row_bytes = &mut self.pixels[start..start + row_len];
            for (chunk, pixel) in row_bytes
                .as_chunks_mut::<BYTES_PER_PIXEL>()
                .0
                .iter_mut()
                .zip(src_row.iter().take(region.width).copied())
            {
                layout.write_rgb(chunk, pixel);
            }
        }
    }

    /// The caller must have validated `region` against the framebuffer bounds.
    pub fn fill_region_with_pixel(&mut self, pixel: RGB8, region: Region) {
        self.debug_assert_region_in_bounds(&region);
        let mut pattern = [0u8; BYTES_PER_PIXEL];
        self.layout.write_rgb(&mut pattern, pixel);
        let row_len = region.width * BYTES_PER_PIXEL;
        for row in region.top..region.top + region.height {
            let start = self.pixel_offset(region.left, row);
            let row_bytes = &mut self.pixels[start..start + row_len];
            for chunk in row_bytes.as_chunks_mut::<BYTES_PER_PIXEL>().0 {
                *chunk = pattern;
            }
        }
    }

    pub fn copy_from_within(&mut self, dst_x: u16, dst_y: u16, src: Region) -> Result<(), Error> {
        validate_region(&src, self)?;

        let dst_x = usize::from(dst_x);
        let dst_y = usize::from(dst_y);

        if dst_x + src.width > self.width || dst_y + src.height > self.height {
            return Err(Error::Other {
                context: ErrorContext::new("destination is outside of the framebuffer"),
            });
        }

        let stride = self.width * BYTES_PER_PIXEL;
        let src_width = src.width * BYTES_PER_PIXEL;

        let overlap = ((dst_x + src.width) > src.left)
            && (dst_x < (src.left + src.width))
            && ((dst_y + src.height) > src.top)
            && (dst_y < (src.top + src.height));

        if !overlap {
            let mut src_offset = (src.top * stride) + src.left * BYTES_PER_PIXEL;
            let mut dst_offset = (dst_y * stride) + dst_x * BYTES_PER_PIXEL;
            for _ in 0..src.height {
                self.pixels.copy_within(src_offset..src_offset + src_width, dst_offset);
                src_offset += stride;
                dst_offset += stride;
            }
            return Ok(());
        }

        if src.top < dst_y {
            let mut src_offset = ((src.top + src.height - 1) * stride) + src.left * BYTES_PER_PIXEL;
            let mut dst_offset = ((dst_y + src.height - 1) * stride) + dst_x * BYTES_PER_PIXEL;
            for i in 0..src.height {
                self.pixels.copy_within(src_offset..src_offset + src_width, dst_offset);
                if i + 1 != src.height {
                    src_offset -= stride;
                    dst_offset -= stride;
                }
            }
        } else {
            let mut src_offset = (src.top * stride) + src.left * BYTES_PER_PIXEL;
            let mut dst_offset = (dst_y * stride) + dst_x * BYTES_PER_PIXEL;
            for _ in 0..src.height {
                self.pixels.copy_within(src_offset..src_offset + src_width, dst_offset);
                src_offset += stride;
                dst_offset += stride;
            }
        }

        Ok(())
    }

    /// Copies the `[left, left + width) × [top, top + height)` window out as canonical `RGB8`,
    /// converting from the native storage layout.
    ///
    /// # Panics
    ///
    /// Panics if the requested window does not fit inside the framebuffer. Reading past the
    /// bounds would otherwise splice in pixels from neighbouring rows, so we refuse loudly rather
    /// than return a silently wrong image.
    pub fn to_owned_sub_image(&self, left: usize, top: usize, width: usize, height: usize) -> ImgVec<RGB8> {
        let in_bounds = left
            .checked_add(width)
            .zip(top.checked_add(height))
            .is_some_and(|(right, bottom)| right <= self.width && bottom <= self.height);
        assert!(in_bounds, "sub-image window is outside the framebuffer");

        let layout = self.layout;
        let row_len = width * BYTES_PER_PIXEL;
        let mut pixels = Vec::with_capacity(width * height);
        for row in top..top + height {
            let start = self.pixel_offset(left, row);
            let row_bytes = &self.pixels[start..start + row_len];
            pixels.extend(
                row_bytes
                    .as_chunks::<BYTES_PER_PIXEL>()
                    .0
                    .iter()
                    .map(|chunk| layout.read_rgb(chunk)),
            );
        }
        ImgVec::new(pixels, width, height)
    }

    /// Returns the raw stored bytes in the framebuffer's native pixel layout.
    pub fn as_native_bytes(&self) -> &[u8] {
        &self.pixels
    }

    /// Returns the raw stored bytes in the [`Framebuffer::pixel_layout()`] layout as mutable,
    /// where each pixel occupies [`BYTES_PER_PIXEL`] bytes.
    pub fn as_native_bytes_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    /// Copies the `[left, left + width) × [top, top + height)` window out as raw bytes
    /// in the native stored format (no conversion).
    ///
    /// # Panics
    ///
    /// * Panics if the window is out of bounds.
    /// * Panics if the amount of bytes needed to be allocated is more than [usize::MAX].
    pub fn sub_image_raw(&self, left: usize, top: usize, width: usize, height: usize) -> Vec<u8> {
        let row_len = width * BYTES_PER_PIXEL;
        let capacity = row_len
            .checked_mul(height)
            .expect("sub-image byte length overflows usize");
        let mut out = Vec::with_capacity(capacity);
        let spare = out.spare_capacity_mut();

        // SAFETY: `spare` is a valid pointer to `capacity` bytes of uninitialized memory.
        #[expect(clippy::as_conversions, reason = "pointers cast")]
        let slice: &mut [u8] = unsafe { &mut *(spare as *mut [MaybeUninit<u8>] as *mut [u8]) };

        self.copy_sub_image(left, top, width, height, slice)
            .expect("sub-image window is outside the framebuffer");

        // SAFETY: `self.copy_sub_image` initializes exactly `capacity` bytes.
        unsafe {
            out.set_len(capacity);
        }

        out
    }

    pub fn copy_sub_image(&self, x: usize, y: usize, width: usize, height: usize, out: &mut [u8]) -> Result<(), Error> {
        if width == 0 || height == 0 {
            return Ok(());
        }

        validate_region(
            &Region {
                left: x,
                top: y,
                width,
                height,
            },
            self,
        )?;

        let required = width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(BYTES_PER_PIXEL))
            .ok_or_else(|| Error::Other {
                context: ErrorContext::new("destination buffer is too small"),
            })?;
        if out.len() < required {
            return Err(Error::Other {
                context: ErrorContext::new("destination buffer is too small"),
            });
        }

        let src_row_len = width * BYTES_PER_PIXEL;
        let mut dst = 0;
        for row in y..y + height {
            let src = self.pixel_offset(x, row);
            out[dst..dst + src_row_len].copy_from_slice(&self.pixels[src..src + src_row_len]);
            dst += src_row_len;
        }

        Ok(())
    }

    pub fn pixel_layout(&self) -> PixelLayout {
        self.layout
    }

    fn pixel_offset(&self, x: usize, y: usize) -> usize {
        (y * self.width + x) * BYTES_PER_PIXEL
    }

    fn full_region(&self) -> Region {
        Region {
            left: 0,
            top: 0,
            width: self.width,
            height: self.height,
        }
    }

    fn debug_assert_region_in_bounds(&self, region: &Region) {
        debug_assert!(
            region
                .left
                .checked_add(region.width)
                .zip(region.top.checked_add(region.height))
                .is_some_and(|(right, bottom)| right <= self.width && bottom <= self.height),
            "region must lie within the framebuffer (the caller validates)",
        );
    }
}

#[cfg(feature = "arbitrary")]
fn arbitrary_pixels(
    u: &mut arbitrary::Unstructured<'_>,
    width: usize,
    height: usize,
) -> arbitrary::Result<ImgVec<RGB8>> {
    let pixels_amount = width * height;
    let mut pixels = Vec::with_capacity(pixels_amount);
    for _ in 0..pixels_amount {
        let pixel = RGB8::new(u.arbitrary()?, u.arbitrary()?, u.arbitrary()?);
        pixels.push(pixel);
    }
    Ok(ImgVec::new(pixels, width, height))
}
