use alloc::{format, vec};

use imgref::{ImgRef, ImgRefMut, ImgVec};
use ironvnc_core::{Error, ErrorContext};
use rgb::RGB8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImgRegion {
    left: usize,
    top: usize,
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
    pub fn init(x_position: usize, y_position: usize, width: usize, height: usize, background_color: RGB8) -> Self {
        Self {
            left: x_position,
            top: y_position,
            pixels: ImgVec::new(vec![background_color; width * height], width, height),
        }
    }

    pub fn new(left: usize, top: usize, pixels: ImgVec<RGB8>) -> Self {
        Self { left, top, pixels }
    }

    pub fn left(&self) -> usize {
        self.left
    }

    pub fn top(&self) -> usize {
        self.top
    }

    pub fn width(&self) -> usize {
        self.pixels.width()
    }

    pub fn height(&self) -> usize {
        self.pixels.height()
    }

    pub fn pixels(&self) -> ImgRef<RGB8> {
        self.pixels.as_ref()
    }

    pub fn pixels_mut(&mut self) -> ImgRefMut<RGB8> {
        self.pixels.as_mut()
    }

    pub fn set_pixels(&mut self, pixels: ImgVec<RGB8>) -> Result<(), Error> {
        self.pixels = pixels;

        Ok(())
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

    pub fn buffer(&self) -> ImgRef<RGB8> {
        self.0.as_ref()
    }

    pub fn copy_region_into(&self, rectangle: &mut ImgRegion) -> Result<(), Error> {
        let rectangle_x_position = rectangle.left();
        let rectangle_y_position = rectangle.top();

        if rectangle.width() + rectangle_x_position > self.width() {
            return Err(Error::Other {
                context: ErrorContext::new("Rectangle extends beyond the framebuffer").with_reason(format!(
                    "Rectangle x-position({}), width({}). Framebuffer width: ({}).",
                    rectangle.left(),
                    rectangle.width(),
                    self.width()
                )),
            });
        }

        if rectangle.height() + rectangle_y_position > self.height() {
            return Err(Error::Other {
                context: ErrorContext::new("Rectangle extends beyond the framebuffer").with_reason(format!(
                    "Rectangle y-position({}), height({}). Framebuffer height: ({}).",
                    rectangle.top(),
                    rectangle.height(),
                    self.height()
                )),
            });
        }

        let mirror = self.0.sub_image(
            rectangle_x_position,
            rectangle_y_position,
            rectangle.width(),
            rectangle.height(),
        );

        for (dst_row, src_row) in rectangle.pixels.rows_mut().zip(mirror.rows()) {
            dst_row.copy_from_slice(src_row);
        }

        Ok(())
    }

    pub fn apply(&mut self, rectangle: &ImgRegion) -> Result<(), Error> {
        let rectangle_x_position = rectangle.left();
        let rectangle_y_position = rectangle.top();

        if rectangle.width() + rectangle_x_position > self.width() {
            return Err(Error::Other {
                context: ErrorContext::new("Rectangle extends beyond the framebuffer").with_reason(format!(
                    "Rectangle x-position({}), width({}). Framebuffer width: ({}).",
                    rectangle.left(),
                    rectangle.width(),
                    self.width()
                )),
            });
        }

        if rectangle.height() + rectangle_y_position > self.height() {
            return Err(Error::Other {
                context: ErrorContext::new("Rectangle extends beyond the framebuffer").with_reason(format!(
                    "Rectangle y-position({}), height({}). Framebuffer height: ({}).",
                    rectangle.top(),
                    rectangle.height(),
                    self.height()
                )),
            });
        }

        let mut mirror = self.0.sub_image_mut(
            rectangle_x_position,
            rectangle_y_position,
            rectangle.width(),
            rectangle.height(),
        );

        for (dst_row, src_row) in mirror.rows_mut().zip(rectangle.pixels.rows()) {
            dst_row.copy_from_slice(src_row);
        }

        Ok(())
    }

    /// Clears the buffer, resizes it to new size with a new background color
    pub fn reset_with_color(&mut self, width: usize, height: usize, background_color: RGB8) {
        let mut buf = core::mem::take(self.0.buf_mut());
        buf.clear();
        buf.resize(width * height, background_color);

        self.0 = ImgVec::new(buf, width, height);
    }
}

#[cfg(feature = "arbitrary")]
fn arbitrary_pixels(u: &mut arbitrary::Unstructured, width: usize, height: usize) -> arbitrary::Result<ImgVec<RGB8>> {
    let pixels_amount = width * height;
    let mut pixels = Vec::with_capacity(pixels_amount);
    for _ in 0..pixels_amount {
        let pixel = RGB8::new(u.arbitrary()?, u.arbitrary()?, u.arbitrary()?);
        pixels.push(pixel);
    }
    Ok(ImgVec::new(pixels, width, height))
}
