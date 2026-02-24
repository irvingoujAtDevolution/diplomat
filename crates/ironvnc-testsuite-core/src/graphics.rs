#![expect(clippy::unwrap_used, reason = "unwrap is allowed in tests")]

use ironvnc_core::{CheckedPixelFormat, PixelFormat};
use ironvnc_graphics::{Framebuffer, ImgRegion, ImgVec, RGB8, scale_pixel};
use proptest::collection::vec;
use proptest::prelude::prop;
use proptest::prop_compose;
use proptest::sample::select;
use proptest::strategy::{Just, Strategy};

use crate::rfb::true_color_pixel_format;

/// # Panics
///
/// Panics if `pixel_format` contains `red_max`, `green_max` or `blue_max` larger than [`u8::MAX`].
pub fn color(pixel_format: &PixelFormat) -> impl Strategy<Value = RGB8> + use<> {
    (
        0..pixel_format.red_max,
        0..pixel_format.green_max,
        0..pixel_format.blue_max,
    )
        .prop_map(|(red, green, blue)| {
            RGB8::new(
                red.try_into().unwrap(),
                green.try_into().unwrap(),
                blue.try_into().unwrap(),
            )
        })
}

pub fn well_formed_pixel_format() -> impl Strategy<Value = CheckedPixelFormat> {
    #[expect(
        clippy::missing_panics_doc,
        reason = "true_color_pixel_format generates well-formed pixel format"
    )]
    true_color_pixel_format()
        .prop_map(|pixel_format| CheckedPixelFormat::new(pixel_format).expect("pixel format is well-formed"))
}

pub fn scaled_color_from_palette(
    pixel_format: CheckedPixelFormat,
    palette: &'static [RGB8],
) -> impl Strategy<Value = RGB8> {
    select(palette).prop_map(move |color| scale_pixel(color, &CheckedPixelFormat::BPP32_COMMON, &pixel_format))
}

pub fn pixels(pixel_format: &PixelFormat, width: usize, height: usize) -> impl Strategy<Value = ImgVec<RGB8>> + use<> {
    vec(color(pixel_format), width * height).prop_map(move |pixels| ImgVec::new(pixels, width, height))
}

pub fn scaled_pixels_from_palette(
    width: usize,
    height: usize,
    pixel_format: CheckedPixelFormat,
    palette: &'static [RGB8],
) -> impl Strategy<Value = ImgVec<RGB8>> {
    vec(scaled_color_from_palette(pixel_format, palette), width * height)
        .prop_map(move |pixels| ImgVec::new(pixels, width, height))
}

prop_compose! {
    pub fn rectangle(pixel_format: PixelFormat)
        (
            // bigger screen dimension will cause time-consuming test running
            width in 1..32u16,
            height in 1..32u16,
        )
        (
            x_position in prop::num::usize::ANY,
            y_position in prop::num::usize::ANY,
            pixels in pixels(&pixel_format, usize::from(width), usize::from(height)),
        ) -> ImgRegion {
            // INVARIANTS:
            // - `width` != 0
            // - `height` != 0
            // - `pixels` contains `width` and `height` amount of bytes.
            ImgRegion::new(x_position, y_position, pixels)
        }
}

prop_compose! {
    pub fn rectangle_with_pixel_format()
        (
            pixel_format in true_color_pixel_format(),
        )
        (
            pixel_format in Just(pixel_format),
            rectangle in rectangle(pixel_format),
        ) -> (PixelFormat, ImgRegion) {
            (pixel_format, rectangle)
        }
}

pub fn framebuffer() -> impl Strategy<Value = Framebuffer> {
    (4..32usize, 4..32usize)
        .prop_flat_map(|(width, height)| pixels(&PixelFormat::BPP32_COMMON, width, height))
        .prop_map(Framebuffer::from_pixels)
}

pub fn framebuffer_with_scaled_pixels_from_palette(
    pixel_format: CheckedPixelFormat,
    palette: &'static [RGB8],
) -> impl Strategy<Value = Framebuffer> {
    (4..32usize, 4..32usize)
        .prop_flat_map(move |(width, height)| scaled_pixels_from_palette(width, height, pixel_format, palette))
        .prop_map(Framebuffer::from_pixels)
}

pub fn rectangle_in_dimension(
    buffer_width: usize,
    buffer_height: usize,
    pixel_format: PixelFormat,
) -> impl Strategy<Value = ImgRegion> {
    (0..(buffer_width - 2), 0..(buffer_height - 2))
        .prop_flat_map(move |(x_position, y_position)| {
            (
                Just(x_position),
                Just(y_position),
                1..(buffer_width - x_position),
                1..(buffer_height - y_position),
            )
        })
        .prop_flat_map(move |(x_position, y_position, width, height)| {
            (Just(x_position), Just(y_position), pixels(&pixel_format, width, height))
        })
        .prop_map(|(x_position, y_position, pixels)|
                // INVARIANTS:
                // - `width` != 0
                // - `height` != 0
                // - `pixels` contains `width` and `height` amount of bytes.
                ImgRegion::new(x_position, y_position, pixels))
}

pub fn rectangle_in_dimension_with_scaled_pixels_from_palette(
    buffer_width: usize,
    buffer_height: usize,
    pixel_format: CheckedPixelFormat,
    palette: &'static [RGB8],
) -> impl Strategy<Value = ImgRegion> {
    (0..(buffer_width - 2), 0..(buffer_height - 2))
        .prop_flat_map(move |(x_position, y_position)| {
            (
                Just(x_position),
                Just(y_position),
                1..(buffer_width - x_position),
                1..(buffer_height - y_position),
            )
        })
        .prop_flat_map(move |(x_position, y_position, width, height)| {
            (
                Just(x_position),
                Just(y_position),
                scaled_pixels_from_palette(width, height, pixel_format, palette),
            )
        })
        .prop_map(|(x_position, y_position, pixels)|
                // INVARIANTS:
                // - `width` != 0
                // - `height` != 0
                // - `pixels` contains `width` and `height` amount of bytes.
                ImgRegion::new(x_position, y_position, pixels))
}

prop_compose! {
    pub fn framebuffer_with_rectangle_and_well_formed_pixel_format()
        (
            framebuffer in framebuffer(),
            pixel_format in well_formed_pixel_format(),
        )
        (
            rectangle in rectangle_in_dimension(framebuffer.width(), framebuffer.height(), pixel_format.into_raw()),
            framebuffer in Just(framebuffer),
            pixel_format in Just(pixel_format),
        ) -> (Framebuffer, ImgRegion, CheckedPixelFormat) {
            (framebuffer, rectangle, pixel_format)
        }
}

pub fn framebuffer_with_rectangle_with_scaled_pixels_and_well_formed_pixel_format(
    palette: &'static [RGB8],
) -> impl Strategy<Value = (Framebuffer, ImgRegion, CheckedPixelFormat)> {
    well_formed_pixel_format()
        .prop_flat_map(move |display_pixel_format| {
            (
                framebuffer_with_scaled_pixels_from_palette(display_pixel_format, palette),
                Just(display_pixel_format),
            )
        })
        .prop_flat_map(move |(framebuffer, display_pixel_format)| {
            (
                rectangle_in_dimension_with_scaled_pixels_from_palette(
                    framebuffer.width(),
                    framebuffer.height(),
                    display_pixel_format,
                    palette,
                ),
                Just(framebuffer),
                Just(display_pixel_format),
            )
        })
        .prop_map(|(rectangle, framebuffer, display_pixel_format)| (framebuffer, rectangle, display_pixel_format))
}

pub fn framebuffer_with_rectangle_with_pixels_from_palette_and_well_formed_pixel_format(
    palette: &'static [RGB8],
) -> impl Strategy<Value = (Framebuffer, ImgRegion, CheckedPixelFormat)> {
    (
        framebuffer_with_scaled_pixels_from_palette(CheckedPixelFormat::BPP32_COMMON, palette),
        well_formed_pixel_format(),
    )
        .prop_flat_map(move |(framebuffer, display_pixel_format)| {
            (
                rectangle_in_dimension_with_scaled_pixels_from_palette(
                    framebuffer.width(),
                    framebuffer.height(),
                    CheckedPixelFormat::BPP32_COMMON,
                    palette,
                ),
                Just(framebuffer),
                Just(display_pixel_format),
            )
        })
        .prop_map(|(rectangle, framebuffer, display_pixel_format)| (framebuffer, rectangle, display_pixel_format))
}
