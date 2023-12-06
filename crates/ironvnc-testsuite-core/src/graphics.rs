use ironvnc_graphics::{Framebuffer, Rectangle, RGB8};
use ironvnc_pdu::pixel_format::{BitsPerPixel, PixelFormat};
use proptest::collection::vec;
use proptest::prelude::prop;
use proptest::prop_compose;
use proptest::strategy::{Just, Strategy};

use crate::rfb::valid_bits_per_pixel;

// this PixelFormat instance can be used in tests where pixel format is not important
pub const DEFAULT_PIXEL_FORMAT: PixelFormat = PixelFormat {
    bits_per_pixel: BitsPerPixel::Bpp32,
    depth: 24,
    big_endian: false,
    true_color: true,
    red_max: 255,
    green_max: 255,
    blue_max: 255,
    red_shift: 16,
    green_shift: 8,
    blue_shift: 0,
};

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

// generate valid PixelFormat for encoding/decoding pixels
pub fn valid_pixel_format() -> impl Strategy<Value = PixelFormat> {
    valid_bits_per_pixel()
        .prop_flat_map(|bits_per_pixel| (Just(bits_per_pixel), 6..bits_per_pixel.as_u8()))
        .prop_flat_map(|(bits_per_pixel, depth)| (Just(bits_per_pixel), Just(depth), 1..(depth - 2)))
        .prop_flat_map(|(bits_per_pixel, depth, red_bits)| {
            // VNC protocol uses maximum 8 bits for one color. So we can't have more than 8 bits for the red color.
            let red_bits = red_bits.min(8);
            (
                Just(bits_per_pixel),
                Just(depth),
                Just(red_bits),
                1..(depth - red_bits - 1),
            )
        })
        .prop_flat_map(|(bits_per_pixel, depth, red_bits, green_bits)| {
            // VNC protocol uses maximum 8 bit for one color. So we can't have more than 8 bits for the green color.
            let green_bits = green_bits.min(8);
            (
                Just(bits_per_pixel),
                Just(depth),
                Just(red_bits),
                Just(green_bits),
                prop::bool::ANY,
            )
        })
        .prop_map(|(bits_per_pixel, depth, red_bits, green_bits, big_endian)| {
            // VNC protocol uses maximum 8 bit for for one color. So we can't have more than 8 for the blue color.
            let blue_bits = 8.min(depth - red_bits - green_bits);
            let depth = red_bits + green_bits + blue_bits;

            PixelFormat {
                bits_per_pixel,
                depth,
                big_endian,
                true_color: true,
                // safe because red_bits <= 16
                red_max: (2_u32.pow(u32::from(red_bits)) - 1).try_into().unwrap(),
                // safe because green_bits <= 16
                green_max: (2_u32.pow(u32::from(green_bits)) - 1).try_into().unwrap(),
                // safe because blue_bits <= 16
                blue_max: (2_u32.pow(u32::from(blue_bits)) - 1).try_into().unwrap(),
                red_shift: green_bits + blue_bits,
                green_shift: blue_bits,
                blue_shift: 0,
            }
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
            pixel_format in valid_pixel_format(),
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
