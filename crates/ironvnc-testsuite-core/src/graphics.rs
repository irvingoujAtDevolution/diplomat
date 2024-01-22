use ironvnc_core::PixelFormat;
use ironvnc_graphics::{Framebuffer, ImgRegion, ImgVec, RGB8};
use proptest::collection::vec;
use proptest::prelude::prop;
use proptest::prop_compose;
use proptest::strategy::{Just, Strategy};

use crate::rfb::{true_color_pixel_format, DEFAULT_PIXEL_FORMAT};

pub fn color(pixel_format: &PixelFormat) -> impl Strategy<Value = RGB8> {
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

pub fn pixels(pixel_format: &PixelFormat, width: usize, height: usize) -> impl Strategy<Value = ImgVec<RGB8>> {
    vec(color(pixel_format), width * height).prop_map(move |pixels| ImgVec::new(pixels, width, height))
}

prop_compose! {
    pub fn rectangle(pixel_format: PixelFormat)
        (
            // bigger screen dimension will cause time-consuming test running
            width in 1..32_u16,
            height in 1..32_u16,
        )
        (
            x_position in prop::num::usize::ANY,
            y_position in prop::num::usize::ANY,
            pixels in pixels(&pixel_format, usize::from(width), usize::from(height)),
        ) -> ImgRegion {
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
    (4..32_usize, 4..32_usize)
        .prop_flat_map(|(width, height)| pixels(&DEFAULT_PIXEL_FORMAT, width, height))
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
        .prop_map(|(x_position, y_position, pixels)| ImgRegion::new(x_position, y_position, pixels))
}

prop_compose! {
    pub fn framebuffer_with_rectangle_and_pixel_format()
        (
            framebuffer in framebuffer(),
            pixel_format in true_color_pixel_format(),
        )
        (
            rectangle in rectangle_in_dimension(framebuffer.width(), framebuffer.height(), pixel_format),
            framebuffer in Just(framebuffer),
            pixel_froamt in Just(pixel_format),
        ) -> (Framebuffer, ImgRegion, PixelFormat) {
            (framebuffer, rectangle, pixel_froamt)
        }
}
