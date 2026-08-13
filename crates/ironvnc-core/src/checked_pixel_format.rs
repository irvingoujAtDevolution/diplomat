use alloc::format;

use crate::{BitsPerPixel, Error, ErrorContext, PixelFormat};

/// A wrapper around [`PixelFormat`] that guarantees it is well-formed.
///
/// INVARIANT: The underlying `PixelFormat` is well-formed.
///
/// The `PixelFormat` is well-formed if it satisfies the following conditions:
/// * It is a true color format (i.e., `true_color` is `true`).
/// * The `red_max`, `green_max`, and `blue_max` values are within the range [1; 255].
///   We assume that each color component takes no more than 8 bits.
///   Rationale: to our knowledge, no VNC server will ever advertise
///   `red-max > 255 (0xFF)`, `green-max > 255 (0xFF)` or `blue-max > 255 (0xFF)`.
/// * The `bits_per_pixel` value is greater than or equal to the `depth` value.
/// * The color shifts (`red_shift`, `green_shift`, `blue_shift`) are in strictly monotonic order.
/// * The calculated color depths are within the range [1; 8].
/// * The sum of the color component depths is equal to the pixel format depth.
/// * The `red_max`, `green_max`, and `blue_max` values are consistent with their respective color depths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckedPixelFormat(PixelFormat);

impl CheckedPixelFormat {
    /// Preset for 24-bit RGB color with 8 bits per color component in little-endian byte order.
    pub const RGB888LE: Self = Self(PixelFormat::RGB888LE);

    /// Preset for 24-bit RGB color with 8 bits per color component in big-endian byte order.
    pub const RGB888BE: Self = Self(PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 24,
        big_endian: true,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        red_shift: 16,
        green_shift: 8,
        blue_shift: 0,
    });

    /// Preset for 15-bit RGB color with 5 bits per color component in big-endian byte order.
    pub const RGB555BE: CheckedPixelFormat = Self(PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp16,
        depth: 15,
        big_endian: true,
        true_color: true,
        red_max: 31,
        green_max: 31,
        blue_max: 31,
        red_shift: 10,
        green_shift: 5,
        blue_shift: 0,
    });

    /// Creates a new instance of [`CheckedPixelFormat`].
    ///
    /// # Errors
    ///
    /// Returns an error if the provided `pixel_format` is not well-formed.
    pub fn new(pixel_format: PixelFormat) -> Result<Self, Error> {
        validate_pixel_format(pixel_format)
    }

    /// Returns the depth of the pixel format.
    ///
    /// Value can't be greater than 24.
    pub fn depth(&self) -> u8 {
        self.0.depth
    }

    /// Returns the bits per pixel of the pixel format.
    pub fn bits_per_pixel(&self) -> BitsPerPixel {
        self.0.bits_per_pixel
    }

    /// Returns the bytes per pixel of the pixel format.
    ///
    /// Value can't be greater than 4.
    pub fn bytes_per_pixel(&self) -> u8 {
        self.0.bytes_per_pixel()
    }

    /// Amount of bits skipped to get to the red component from
    /// [`CheckedPixelFormat::bytes_per_pixel()`] bytes.
    pub fn red_shift(&self) -> u8 {
        self.0.red_shift
    }

    /// Amount of bits skipped to get to the green component from
    /// [`CheckedPixelFormat::bytes_per_pixel()`] bytes.
    pub fn green_shift(&self) -> u8 {
        self.0.green_shift
    }

    /// Amount of bits skipped to get to the blue component from
    /// [`CheckedPixelFormat::bytes_per_pixel()`] bytes.
    pub fn blue_shift(&self) -> u8 {
        self.0.blue_shift
    }

    /// Returns whether [`CheckedPixelFormat::bytes_per_pixel()`] bytes per pixel is big endian encoded.
    pub fn big_endian(&self) -> bool {
        self.0.big_endian
    }

    /// Return max value for red color.
    pub fn red_max(&self) -> u8 {
        #[expect(clippy::missing_panics_doc, reason = "doesn't panic per invariant")]
        u8::try_from(self.0.red_max).expect("per invariant, `red_max` is within [1; 255]")
    }

    /// Returns max value for green color.
    pub fn green_max(&self) -> u8 {
        #[expect(clippy::missing_panics_doc, reason = "doesn't panic per invariant")]
        u8::try_from(self.0.green_max).expect("per invariant, `green_max` is within [1; 255]")
    }

    /// Returns max value for blue color.
    pub fn blue_max(&self) -> u8 {
        #[expect(clippy::missing_panics_doc, reason = "doesn't panic per invariant")]
        u8::try_from(self.0.blue_max).expect("per invariant, `blue_max` is within [1; 255]")
    }

    /// Get a read-only reference to the underlying `PixelFormat`.
    pub fn raw(&self) -> &PixelFormat {
        &self.0
    }

    /// Returns the underlying `PixelFormat`.
    pub fn into_raw(self) -> PixelFormat {
        self.0
    }

    /// Check if the [`Self`] is 4 bytes 24-bit RGB color with 8 bits per color component.
    pub fn is_rgb_888(&self) -> bool {
        self.0.bits_per_pixel == BitsPerPixel::Bpp32
            && self.0.depth == 24
            && self.0.true_color
            && self.0.red_max == 255
            && self.0.green_max == 255
            && self.0.blue_max == 255
            && self.0.red_shift == 16
            && self.0.green_shift == 8
            && self.0.blue_shift == 0
    }

    /// Compare if two [`CheckedPixelFormat`] color components differ,
    /// which implies scaling is needed to convert from one to the other pixel system.
    pub fn is_color_depth_different(&self, other: &CheckedPixelFormat) -> bool {
        self.red_max() != other.red_max()
            || self.green_max() != other.green_max()
            || self.blue_max() != other.blue_max()
    }
}

impl AsRef<PixelFormat> for CheckedPixelFormat {
    fn as_ref(&self) -> &PixelFormat {
        &self.0
    }
}

/// Validates that the provided `pixel_format` is well-formed.
///
/// The `PixelFormat` is well-formed if it satisfies the following conditions:
/// * It is a true color format (i.e., `true_color` is `true`).
/// * The `red_max`, `green_max`, and `blue_max` values are within the range [1; 255].
/// * The `bits_per_pixel` value is greater than or equal to the `depth` value.
/// * The color shifts (`red_shift`, `green_shift`, `blue_shift`) are in strictly monotonic order.
/// * The calculated color depths are within the range [1; 8].
/// * The sum of the color component depths is equal to the pixel format depth.
/// * The `red_max`, `green_max`, and `blue_max` values are consistent with their respective color depths.
fn validate_pixel_format(pixel_format: PixelFormat) -> Result<CheckedPixelFormat, Error> {
    // Currently, pixel formats with a color map are not supported.
    if !pixel_format.true_color {
        return Err(Error::Other {
            context: ErrorContext::new("pixel formats with a color map are not supported"),
        });
    }

    if !(1..256).contains(&pixel_format.red_max)
        || !(1..256).contains(&pixel_format.green_max)
        || !(1..256).contains(&pixel_format.blue_max)
    {
        return Err(Error::Other {
            context: ErrorContext::new("color max values must be within range [1; 255]").with_reason(alloc::format!(
                "got: red_max={}, green_max={}, blue_max={}",
                pixel_format.red_max,
                pixel_format.green_max,
                pixel_format.blue_max
            )),
        });
    }

    if pixel_format.bits_per_pixel.as_u8() < pixel_format.depth {
        return Err(Error::Other {
            context: ErrorContext::new("bits per pixel must be greater than or equal to depth").with_reason(
                alloc::format!(
                    "got: bits_per_pixel={}, depth={}",
                    pixel_format.bits_per_pixel.as_u8(),
                    pixel_format.depth
                ),
            ),
        });
    }

    // When `red_shift` > `green_shift`, the color order is RGB.
    // When `red_shift` < `green_shift`, the color order is BGR.
    let is_rgb_color_order = if pixel_format.red_shift > pixel_format.green_shift
        && pixel_format.green_shift > pixel_format.blue_shift
    {
        true
    } else if pixel_format.red_shift < pixel_format.green_shift && pixel_format.green_shift < pixel_format.blue_shift {
        false
    } else {
        return Err(Error::Other {
            context: ErrorContext::new("color shifts must be in strictly monotonic order").with_reason(alloc::format!(
                "got: red_shift={}, green_shift={}, blue_shift={}",
                pixel_format.red_shift,
                pixel_format.green_shift,
                pixel_format.blue_shift
            )),
        });
    };

    let (red_depth, green_depth, blue_depth) = if is_rgb_color_order {
        if pixel_format.depth < pixel_format.red_shift {
            return Err(Error::Other {
                context: ErrorContext::new("red shift must be less than pixel format depth").with_reason(format!(
                    "got: red_shift={}, pixel_format_depth={}",
                    pixel_format.red_shift, pixel_format.depth
                )),
            });
        }

        (
            pixel_format.depth - pixel_format.red_shift,
            pixel_format.red_shift - pixel_format.green_shift,
            pixel_format.green_shift - pixel_format.blue_shift,
        )
    } else {
        if pixel_format.depth < pixel_format.blue_shift {
            return Err(Error::Other {
                context: ErrorContext::new("blue shift must be less than pixel format depth").with_reason(format!(
                    "got: blue_shift={}, pixel_format_depth={}",
                    pixel_format.blue_shift, pixel_format.depth
                )),
            });
        }

        (
            pixel_format.green_shift - pixel_format.red_shift,
            pixel_format.blue_shift - pixel_format.green_shift,
            pixel_format.depth - pixel_format.blue_shift,
        )
    };

    if !(1..=8).contains(&red_depth) || !(1..=8).contains(&green_depth) || !(1..=8).contains(&blue_depth) {
        return Err(Error::Other {
            context: ErrorContext::new("color depth must be within range [1; 8]").with_reason(alloc::format!(
                "got: red_depth={}, green_depth={}, blue_depth={}. \
                Color depths are calculated based on shifts and depth: \
                red_shift={}, green_shift={}, blue_shift={}, pixel_depth={}",
                red_depth,
                green_depth,
                blue_depth,
                pixel_format.red_shift,
                pixel_format.green_shift,
                pixel_format.blue_shift,
                pixel_format.depth
            )),
        });
    }

    if red_depth + green_depth + blue_depth != pixel_format.depth {
        return Err(Error::Other {
            context: ErrorContext::new("sum of color components depths must be equal to pixel format depth")
                .with_reason(alloc::format!(
                    "got: red_depth={}, green_depth={}, blue_depth={}, pixel_format_depth={} \
                    Color depths are calculated based on shifts: red_shift={}, green_shift={}, blue_shift={}",
                    red_depth,
                    green_depth,
                    blue_depth,
                    pixel_format.depth,
                    pixel_format.red_shift,
                    pixel_format.green_shift,
                    pixel_format.blue_shift
                )),
        });
    }

    if pixel_format.red_max + 1 != (1 << red_depth)
        || pixel_format.green_max + 1 != (1 << green_depth)
        || pixel_format.blue_max + 1 != (1 << blue_depth)
    {
        return Err(Error::Other {
            context: ErrorContext::new("color max values must be consistent with their respective depths").with_reason(
                alloc::format!(
                    "got: red_max={}, green_max={}, blue_max={}, red_depth={}, green_depth={}, blue_depth={}",
                    pixel_format.red_max,
                    pixel_format.green_max,
                    pixel_format.blue_max,
                    red_depth,
                    green_depth,
                    blue_depth
                ),
            ),
        });
    }

    Ok(CheckedPixelFormat(pixel_format))
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for CheckedPixelFormat {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        // Generate three color depths in [1; 8].
        let red_depth: u8 = u.int_in_range(1..=8)?;
        let green_depth: u8 = u.int_in_range(1..=8)?;
        let blue_depth: u8 = u.int_in_range(1..=8)?;

        let depth = red_depth + green_depth + blue_depth;

        let bits_per_pixel = if depth <= 8 {
            BitsPerPixel::Bpp8
        } else if depth <= 16 {
            BitsPerPixel::Bpp16
        } else {
            BitsPerPixel::Bpp32
        };

        let big_endian: bool = u.arbitrary()?;

        // Choose RGB or BGR order.
        let is_rgb: bool = u.arbitrary()?;

        let (red_shift, green_shift, blue_shift) = if is_rgb {
            // RGB: red_shift > green_shift > blue_shift
            // Validation computes depths as: red_depth = depth - red_shift,
            // green_depth = red_shift - green_shift, blue_depth = green_shift - blue_shift.
            // So the lowest shift must be 0 to satisfy depth == sum of computed depths.
            let blue_shift: u8 = 0;
            let green_shift = blue_shift + blue_depth;
            let red_shift = green_shift + green_depth;
            (red_shift, green_shift, blue_shift)
        } else {
            // BGR: blue_shift > green_shift > red_shift
            // Validation computes depths as: red_depth = green_shift - red_shift,
            // green_depth = blue_shift - green_shift, blue_depth = depth - blue_shift.
            // So the lowest shift must be 0 to satisfy depth == sum of computed depths.
            let red_shift: u8 = 0;
            let green_shift = red_shift + red_depth;
            let blue_shift = green_shift + green_depth;
            (red_shift, green_shift, blue_shift)
        };

        let red_max = (1u16 << red_depth) - 1;
        let green_max = (1u16 << green_depth) - 1;
        let blue_max = (1u16 << blue_depth) - 1;

        Ok(CheckedPixelFormat(PixelFormat {
            bits_per_pixel,
            depth,
            big_endian,
            true_color: true,
            red_max,
            green_max,
            blue_max,
            red_shift,
            green_shift,
            blue_shift,
        }))
    }
}
