use ironvnc_graphics::raw::{RawDecoder, RawEncoder};
use ironvnc_graphics::zlib::{ZlibDecoder, ZlibEncoder};
use ironvnc_graphics::{Framebuffer, PixelsDecoder, PixelsEncoder, Rectangle, COLOR_DARK};
use ironvnc_testsuite_core::graphics::rectangle_with_pixel_format;
use proptest::proptest;

#[test]
fn raw_encoding_roundtrip() {
    proptest!(|((pixel_format, rectangle) in rectangle_with_pixel_format())| {
        let mut encoder = RawEncoder::new(pixel_format);

        let encoded_pixels = encoder.encode(rectangle.pixels()).unwrap();

        let mut decoder = RawDecoder::new(pixel_format);

        let framebuffer = Framebuffer::init(1080, 720, COLOR_DARK);
        let mut decoded_rectangle = Rectangle::init(rectangle.x_position(), rectangle.y_position(), rectangle.width(), rectangle.height(), COLOR_DARK);

        decoder.decode(&encoded_pixels, &framebuffer, &mut decoded_rectangle).unwrap();

        assert_eq!(decoded_rectangle, rectangle);
    });
}

#[test]
fn zlib_encoding_roundtrip() {
    proptest!(|((pixel_format, rectangle) in rectangle_with_pixel_format())| {
        let mut encoder = ZlibEncoder::new(RawEncoder::new(pixel_format));

        let encoded_pixels = encoder.encode(rectangle.pixels()).unwrap();

        let mut decoder = ZlibDecoder::new(RawDecoder::new(pixel_format));

        let framebuffer = Framebuffer::init(1080, 720, COLOR_DARK);
        let mut decoded_rectangle = Rectangle::init(rectangle.x_position(), rectangle.y_position(), rectangle.width(), rectangle.height(), COLOR_DARK);
        decoder.decode(&encoded_pixels, &framebuffer, &mut decoded_rectangle).unwrap();

        assert_eq!(decoded_rectangle, rectangle);
    });
}
