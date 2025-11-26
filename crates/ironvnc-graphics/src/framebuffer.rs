use alloc::{format, vec};
use core::num::NonZeroUsize;

use imgref::{ImgRef, ImgRefMut, ImgVec};
use ironvnc_core::{Error, ErrorContext};
use rgb::RGB8;

const MAX_REGION_WIDTH: usize = 1 << 16;
const MAX_REGION_HEIGHT: usize = 1 << 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Region {
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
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

    if framebuffer.width() < region.left + region.width {
        return Err(Error::Other {
            context: ErrorContext::new("region exceeds framebuffer width").with_reason(alloc::format!(
                "region right: {}, framebuffer width: {}",
                region.left + region.width,
                framebuffer.width()
            )),
        });
    }

    if framebuffer.height() < region.top + region.height {
        return Err(Error::Other {
            context: ErrorContext::new("region exceeds framebuffer height").with_reason(alloc::format!(
                "region right: {}, framebuffer height: {}",
                region.top + region.height,
                framebuffer.width()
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
pub struct Framebuffer(ImgVec<RGB8>);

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

        Ok(Self(arbitrary_pixels(u, width, height)?))
    }
}

impl Framebuffer {
    pub fn new(width: usize, height: usize, background_color: RGB8) -> Self {
        Self(ImgVec::new(vec![background_color; width * height], width, height))
    }

    pub fn from_pixels(pixels: ImgVec<RGB8>) -> Self {
        Self(pixels)
    }

    pub fn width(&self) -> usize {
        self.0.width()
    }

    pub fn height(&self) -> usize {
        self.0.height()
    }

    pub fn buffer(&self) -> ImgRef<'_, RGB8> {
        self.0.as_ref()
    }

    pub fn buffer_mut(&mut self) -> ImgRefMut<'_, RGB8> {
        self.0.as_mut()
    }

    /// Return pixels within [left, left + width] and [top, top + height] range of the current [`Framebuffer`]
    pub fn to_owned_sub_image(&self, left: usize, top: usize, width: usize, height: usize) -> ImgVec<RGB8> {
        // HACK: wait for https://github.com/kornelski/imgref/issues/22
        let (pixels, width, height) = self.buffer().sub_image(left, top, width, height).to_contiguous_buf();
        ImgVec::new(pixels.into_owned(), width, height)
    }

    /// Clears the buffer, resizes it to new size with a new background color
    pub fn reset_with_color(&mut self, width: usize, height: usize, background_color: RGB8) {
        let mut buf = core::mem::take(self.0.buf_mut());
        buf.clear();
        buf.resize(width * height, background_color);

        self.0 = ImgVec::new(buf, width, height);
    }

    pub fn fill_region_with_pixels(&mut self, pixels: ImgRef<'_, RGB8>, region: Region) {
        let mut destination = self
            .0
            .sub_image_mut(region.left, region.top, region.width, region.height);
        for (dst, src) in destination.rows_mut().zip(pixels.rows()) {
            let row_size = usize::min(dst.len(), src.len());
            dst[..row_size].copy_from_slice(&src[..row_size]);
        }
    }

    pub fn fill_region_with_pixel(&mut self, pixel: RGB8, region: Region) {
        let mut destination = self
            .0
            .sub_image_mut(region.left, region.top, region.width, region.height);
        destination
            .rows_mut()
            .flat_map(|row| row.iter_mut())
            .for_each(|dst_pixel| *dst_pixel = pixel);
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
