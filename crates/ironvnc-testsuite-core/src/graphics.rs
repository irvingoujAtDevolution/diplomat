use ironvnc_graphics::{Framebuffer, Rectangle, RGB8};
use ironvnc_pdu::pixel_format::PixelFormat;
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

prop_compose! {
    pub fn rectangle(pixel_format: PixelFormat)
        (
            // bigger screen dimension will cause time-consuming test running
            width in 1..32_u16,
            height in 1..32_u16,
        )
        (
            x_position in prop::num::u16::ANY,
            y_position in prop::num::u16::ANY,
            width in Just(width),
            height in Just(height),
            pixels in vec(color(&pixel_format), usize::from(width) * usize::from(height)),
        ) -> Rectangle {
            Rectangle::new(x_position, y_position, width, height, pixels).unwrap()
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
        ) -> (PixelFormat, Rectangle) {
            (pixel_format, rectangle)
        }
}

prop_compose! {
    pub fn framebuffer()
        (
            width in 4..32_u16,
            height in 4..32_u16,
        )
        (
            width in Just(width),
            height in Just(height),
            buffer in vec(color(&DEFAULT_PIXEL_FORMAT), usize::from(width) * usize::from(height)),
        ) -> Framebuffer {
            Framebuffer::new(width, height, buffer).unwrap()
        }
}

pub fn rectangle_in_dimension(buffer_width: u16, buffer_height: u16) -> impl Strategy<Value = Rectangle> {
    (0..(buffer_width - 2), 0..(buffer_height - 2))
        .prop_flat_map(move |(x_position, y_position)| {
            (
                Just(x_position),
                Just(y_position),
                1..(buffer_width - x_position),
                1..(buffer_height - y_position),
            )
        })
        .prop_flat_map(|(x_position, y_position, width, height)| {
            (
                Just(x_position),
                Just(y_position),
                Just(width),
                Just(height),
                vec(color(&DEFAULT_PIXEL_FORMAT), usize::from(width) * usize::from(height)),
            )
        })
        .prop_map(|(x_position, y_position, width, height, pixels)| {
            Rectangle::new(x_position, y_position, width, height, pixels).unwrap()
        })
}

prop_compose! {
    pub fn framebuffer_with_rectangle()
        (
            framebuffer in framebuffer(),
        )
        (
            rectangle in rectangle_in_dimension(framebuffer.width(), framebuffer.height()),
            framebuffer in Just(framebuffer),
        ) -> (Rectangle, Framebuffer) {
            (rectangle, framebuffer)
        }
}
