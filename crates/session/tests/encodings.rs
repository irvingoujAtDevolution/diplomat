use ironvnc_session::decoder::{PixelsDecoder, RawDecoder};
use ironvnc_session::encoder::{PixelsEncoder, RawEncoder};
use ironvnc_session::framebuffer::{Color, Framebuffer, Rectangle};
use ironvnc_session_generators::encoding::rectangle_with_pixel_format;
use proptest::proptest;

#[test]
fn raw_encoding() {
    proptest!(move |((pixel_format, rectangle) in rectangle_with_pixel_format())| {
        let encoder = RawEncoder::new(pixel_format.clone());

        let encoded_pixels = encoder.encode(rectangle.pixels()).unwrap();

        let decoder = RawDecoder::new(pixel_format);

        let framebuffer = Framebuffer::init(1080, 720, Color::DARK);
        let mut decoded_rectangle = Rectangle::init(rectangle.x_position(), rectangle.y_position(), rectangle.width(), rectangle.height(), Color::DARK);

        decoder.decode(&encoded_pixels, &framebuffer, &mut decoded_rectangle).unwrap();

        assert_eq!(decoded_rectangle, rectangle);
    });
}
