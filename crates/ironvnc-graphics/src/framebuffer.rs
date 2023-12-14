use alloc::vec::Vec;
use alloc::{format, vec};

use ironvnc_core::{Error, ErrorContext};
use rgb::RGB8;

// TODO(#107): replace by `imgref`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rectangle {
    x_position: u16,
    y_position: u16,
    width: u16,
    height: u16,
    pixels: Vec<RGB8>,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for Rectangle {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let width = u.choose_index(512)?.try_into().unwrap();
        let height = u.choose_index(512)?.try_into().unwrap();

        Ok(Self {
            x_position: u16::arbitrary(u)?,
            y_position: u16::arbitrary(u)?,
            width,
            height,
            pixels: arbitrary_pixels(u, usize::from(width), usize::from(height))?,
        })
    }
}

impl Rectangle {
    pub fn init(x_position: u16, y_position: u16, width: u16, height: u16, background_color: RGB8) -> Self {
        Self {
            x_position,
            y_position,
            width,
            height,
            pixels: vec![background_color; usize::from(width) * usize::from(height)],
        }
    }

    fn check_pixels_len(width: impl Into<usize>, height: impl Into<usize>, pixels: &[RGB8]) -> Result<(), Error> {
        let width = width.into();
        let height = height.into();

        if pixels.len() != width * height {
            return Err(Error::Other {
                context: ErrorContext::new("invalid pixels amount").with_reason(format!(
                    "expected {} pixels but got {}",
                    width * height,
                    pixels.len()
                )),
            });
        }

        Ok(())
    }

    pub fn new(x_position: u16, y_position: u16, width: u16, height: u16, pixels: Vec<RGB8>) -> Result<Self, Error> {
        Self::check_pixels_len(width, height, &pixels)?;

        Ok(Self {
            x_position,
            y_position,
            width,
            height,
            pixels,
        })
    }

    pub fn x_position(&self) -> u16 {
        self.x_position
    }

    pub fn y_position(&self) -> u16 {
        self.y_position
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    pub fn pixels(&self) -> &[RGB8] {
        &self.pixels
    }

    pub fn pixels_mut(&mut self) -> &mut [RGB8] {
        &mut self.pixels
    }

    pub fn set_pixels(&mut self, pixels: Vec<RGB8>) -> Result<(), Error> {
        Self::check_pixels_len(self.width, self.height, &pixels)?;

        self.pixels = pixels;

        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Framebuffer {
    width: u16,
    height: u16,
    buffer: Vec<RGB8>,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for Framebuffer {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let width = u.choose_index(512)?.try_into().unwrap();
        let height = u.choose_index(512)?.try_into().unwrap();

        Ok(Self {
            width,
            height,
            buffer: arbitrary_pixels(u, usize::from(width), usize::from(height))?,
        })
    }
}

impl Framebuffer {
    pub fn init(width: u16, height: u16, background_color: RGB8) -> Self {
        Self {
            width,
            height,
            buffer: vec![background_color; usize::from(width) * usize::from(height)],
        }
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    pub fn new(width: u16, height: u16, buffer: Vec<RGB8>) -> Result<Self, Error> {
        if usize::from(width) * usize::from(height) != buffer.len() {
            return Err(Error::Other {
                context: ErrorContext::new("Invalid Framebuffer pixels len").with_reason(format!(
                    "Expected width * height = {} pixels but got {}.",
                    usize::from(width) * usize::from(height),
                    buffer.len()
                )),
            });
        }

        Ok(Self { width, height, buffer })
    }

    pub fn buffer(&self) -> &[RGB8] {
        &self.buffer
    }

    pub fn copy_region_into(&self, rectangle: &mut Rectangle) -> Result<(), Error> {
        if rectangle.width() + rectangle.x_position() > self.width {
            return Err(Error::Other {
                context: ErrorContext::new("Rectangle extends beyond the framebuffer").with_reason(format!(
                    "Rectangle x-position({}), width({}). Framebuffer width: ({}).",
                    rectangle.x_position(),
                    rectangle.width(),
                    self.width
                )),
            });
        }

        if rectangle.height() + rectangle.y_position() > self.height {
            return Err(Error::Other {
                context: ErrorContext::new("Rectangle extends beyond the framebuffer").with_reason(format!(
                    "Rectangle y-position({}), height({}). Framebuffer height: ({}).",
                    rectangle.y_position(),
                    rectangle.height(),
                    self.height
                )),
            });
        }

        let rectangle_x_position = usize::from(rectangle.x_position());
        let rectangle_y_position = usize::from(rectangle.y_position());
        let width = usize::from(self.width);
        let rectangle_width = usize::from(rectangle.width());
        let rectangle_height = usize::from(rectangle.height());

        let pixels_amount = rectangle_width * rectangle_height;
        let mut pixels = Vec::with_capacity(pixels_amount);

        for i in 0..rectangle_height {
            let start = width * (rectangle_y_position + i) + rectangle_x_position;

            pixels.extend_from_slice(&self.buffer[start..(start + rectangle_width)]);
        }

        rectangle.set_pixels(pixels)?;

        Ok(())
    }

    pub fn apply(&mut self, rectangle: &Rectangle) -> Result<(), Error> {
        let width = usize::from(self.width);
        let height = usize::from(self.height);

        let rectangle_width = usize::from(rectangle.width());
        let rectangle_height = usize::from(rectangle.height());
        let rectangle_x_position = usize::from(rectangle.x_position());
        let rectangle_y_position = usize::from(rectangle.y_position());

        if rectangle_width + rectangle_x_position > width {
            return Err(Error::Other {
                context: ErrorContext::new("Rectangle extends beyond the framebuffer").with_reason(format!(
                    "Rectangle x-position({}), width({}). Framebuffer width: ({}).",
                    rectangle.x_position(),
                    rectangle.width(),
                    self.width
                )),
            });
        }

        if rectangle_height + rectangle_y_position > height {
            return Err(Error::Other {
                context: ErrorContext::new("Rectangle extends beyond the framebuffer").with_reason(format!(
                    "Rectangle y-position({}), height({}). Framebuffer height: ({}).",
                    rectangle.y_position(),
                    rectangle.height(),
                    self.width
                )),
            });
        }

        let pixels = rectangle.pixels();

        for row in 0..usize::from(rectangle.height()) {
            let colors_slice = &pixels[(rectangle_width * row)..(rectangle_width * (row + 1))];

            let start = width * (rectangle_y_position + row) + rectangle_x_position;
            self.buffer[start..(start + rectangle_width)].clone_from_slice(colors_slice);
        }

        Ok(())
    }

    /// Clears the buffer, resizes it to new size with a new background color
    pub fn reset_with_color(&mut self, width: u16, height: u16, background_color: RGB8) {
        self.buffer.clear();
        self.buffer
            .resize(usize::from(width) * usize::from(height), background_color);

        self.width = width;
        self.height = height;
    }
}

#[cfg(feature = "arbitrary")]
fn arbitrary_pixels(u: &mut arbitrary::Unstructured, width: usize, height: usize) -> arbitrary::Result<Vec<RGB8>> {
    let pixels_amount = width * height;
    let mut pixels = Vec::with_capacity(pixels_amount);
    for _ in 0..pixels_amount {
        let pixel = RGB8::new(u.arbitrary()?, u.arbitrary()?, u.arbitrary()?);
        pixels.push(pixel);
    }
    Ok(pixels)
}
