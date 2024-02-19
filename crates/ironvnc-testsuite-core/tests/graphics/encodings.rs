use ironvnc_graphics::{PixelsDecoder, PixelsEncoder, Region};
use ironvnc_rfbext_impl::zlib::{ZlibDecoder, ZlibEncoder};
use ironvnc_rfc6143_impl::raw::{RawDecoder, RawEncoder};
use ironvnc_testsuite_core::graphics::framebuffer_with_rectangle_and_pixel_format;
use proptest::proptest;

#[test]
fn raw_encoding_roundtrip() {
    proptest!(|((mut framebuffer, rectangle, pixel_format) in framebuffer_with_rectangle_and_pixel_format())| {
        let mut encoder = RawEncoder::new(pixel_format);

        let encoded_pixels = encoder.encode(rectangle.pixels()).unwrap();

        let mut decoder = RawDecoder::new(pixel_format);
        let region = Region {
            left: rectangle.left(),
            top: rectangle.top(),
            width: rectangle.width(),
            height: rectangle.height(),
        };

        decoder.decode(&encoded_pixels, region, &mut framebuffer).unwrap();

        let decoded_rectangle = framebuffer.buffer().sub_image(region.left, region.top, region.width, region.height);

        for (expected, actual) in rectangle.pixels().rows().zip(decoded_rectangle.rows()) {
            assert_eq!(expected, actual);
        }
    });
}

#[test]
fn zlib_encoding_roundtrip() {
    proptest!(|((mut framebuffer, rectangle, pixel_format) in framebuffer_with_rectangle_and_pixel_format())| {
        let mut encoder = ZlibEncoder::new(RawEncoder::new(pixel_format));

        let encoded_pixels = encoder.encode(rectangle.pixels()).unwrap();

        let mut decoder = ZlibDecoder::new(RawDecoder::new(pixel_format));

        let region = Region {
            left: rectangle.left(),
            top: rectangle.top(),
            width: rectangle.width(),
            height: rectangle.height(),
        };

        decoder.decode(&encoded_pixels, region, &mut framebuffer).unwrap();

        let decoded_rectangle = framebuffer.buffer().sub_image(region.left, region.top, region.width, region.height);

        for (expected, actual) in rectangle.pixels().rows().zip(decoded_rectangle.rows()) {
            assert_eq!(expected, actual);
        }
    });
}
