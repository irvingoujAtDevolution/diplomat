use ironard_impl::{
    ZLIB_16GRAY_COLOR_PALETTE_BPP32, ZLIB_HALFTONE_COLOR_PALETTE_BPP32, Zlib16GrayDecoder, Zlib16GrayEncoder,
    ZlibHalftoneDecoder, ZlibHalftoneEncoder, ZlibThousandsDecoder, ZlibThousandsEncoder,
};
use ironvnc_core::{CheckedPixelFormat, PixelFormat};
use ironvnc_graphics::{Framebuffer, PixelsDecoder as _, PixelsEncoder as _, RGB8, Region, scale_pixel};
use ironvnc_rfbext_impl::{ZlibDecoder, ZlibEncoder};
use ironvnc_rfc6143_impl::raw::{RawDecoder, RawEncoder};
use ironvnc_testsuite_core::graphics::{
    framebuffer_with_rectangle_and_well_formed_pixel_format,
    framebuffer_with_rectangle_with_pixels_from_palette_and_well_formed_pixel_format,
    framebuffer_with_rectangle_with_scaled_pixels_and_well_formed_pixel_format,
};
use proptest::proptest;

#[test]
fn raw_encoding_roundtrip() {
    proptest!(|((mut framebuffer, rectangle, pixel_format) in framebuffer_with_rectangle_and_well_formed_pixel_format())| {
        let mut encoder = RawEncoder::new(pixel_format);

        let encoded_pixels = encoder.encode(rectangle.pixels()).unwrap();

        let mut decoder = RawDecoder::new(pixel_format).expect("should not fail as `pixel_format` is well-defined");
        let region = Region {
            left: rectangle.left(),
            top: rectangle.top(),
            width: rectangle.width().get(),
            height: rectangle.height().get(),
        };

        decoder.decode(&encoded_pixels, region, &mut framebuffer).unwrap();

        let decoded_rectangle = framebuffer.buffer().sub_image(region.left, region.top, region.width, region.height);

        for (expected, actual) in rectangle.pixels().rows().zip(decoded_rectangle.rows()) {
            // Raw encoding can be lossy with 16/15/8 bpp.
            // So we have to check not whether they are identical, but rather close enough.
            assert!(pixels_eq(actual, expected, find_allowed_errors(pixel_format.raw())));
        }
    });
}

#[test]
fn zlib_encoding_roundtrip() {
    proptest!(|((mut framebuffer, rectangle, pixel_format) in framebuffer_with_rectangle_and_well_formed_pixel_format())| {
        let mut encoder = ZlibEncoder::new(RawEncoder::new(pixel_format));

        let encoded_pixels = encoder.encode(rectangle.pixels()).unwrap();

        let mut decoder = ZlibDecoder::new(RawDecoder::new(pixel_format).expect("should not fail as `pixel_format` is well-defined"));

        let region = Region {
            left: rectangle.left(),
            top: rectangle.top(),
            width: rectangle.width().get(),
            height: rectangle.height().get(),
        };

        decoder.decode(&encoded_pixels, region, &mut framebuffer).unwrap();

        let decoded_rectangle = framebuffer.buffer().sub_image(region.left, region.top, region.width, region.height);

        for (expected, actual) in rectangle.pixels().rows().zip(decoded_rectangle.rows()) {
            // Raw encoding can be lossy with 16/15/8 bpp.
            // So we have to check not whether they are identical, but rather close enough.
            assert!(pixels_eq(actual, expected, find_allowed_errors(pixel_format.raw())));
        }
    });
}

#[test]
fn zlib_halftone_encoding_roundtrip() {
    proptest!(|((mut framebuffer, rectangle, display_pixel_format) in framebuffer_with_rectangle_with_scaled_pixels_and_well_formed_pixel_format(&ZLIB_HALFTONE_COLOR_PALETTE_BPP32))| {
        let mut encoder = ZlibHalftoneEncoder::new(display_pixel_format);

        let framebuffer_initial = framebuffer.clone();

        let encoded_pixels = encoder.encode(rectangle.pixels()).unwrap();

        let mut decoder = ZlibHalftoneDecoder::new(display_pixel_format);

        let region = Region {
            left: rectangle.left(),
            top: rectangle.top(),
            width: rectangle.width().get(),
            height: rectangle.height().get(),
        };

        decoder.decode(&encoded_pixels, region, &mut framebuffer).unwrap();

        let decoded_rectangle = framebuffer.buffer().sub_image(region.left, region.top, region.width, region.height);

        for (expected, actual) in rectangle.pixels().rows().zip(decoded_rectangle.rows()) {
            assert!(pixels_eq(actual, expected, find_allowed_errors(display_pixel_format.raw())));
        }

        assert!(not_updated_pixels_eq(&framebuffer_initial, &framebuffer, region));
    })
}

#[test]
fn zlib_16gray_encoding_roundtrip() {
    proptest!(|((mut framebuffer, mut rectangle, display_pixel_format) in framebuffer_with_rectangle_with_pixels_from_palette_and_well_formed_pixel_format(&ZLIB_16GRAY_COLOR_PALETTE_BPP32))| {
        let mut encoder = Zlib16GrayEncoder::default();

        let encoded_pixels = encoder.encode(rectangle.pixels()).unwrap();

        let mut decoder = Zlib16GrayDecoder::new(display_pixel_format);

        let framebuffer_initial = framebuffer.clone();

        let region = Region {
            left: rectangle.left(),
            top: rectangle.top(),
            width: rectangle.width().get(),
            height: rectangle.height().get(),
        };

        decoder.decode(&encoded_pixels, region, &mut framebuffer).unwrap();

        let decoded_rectangle = framebuffer.buffer().sub_image(region.left, region.top, region.width, region.height);

        // Rectangle contains unscaled pixels, so we need to scale them to check the decoder.
        // We can't pass scaled pixels to the encoder and then scale them back (as ZlibHalftone does)
        // because of the pixel conversion error. This mismatch prevents the original pixel from being restored
        // and makes it impossible to find correct pixel index in the palette.
        for pixel in rectangle.pixels_mut() {
            *pixel = scale_pixel(*pixel, &CheckedPixelFormat::BPP32_COMMON, &display_pixel_format);
        }

        for (expected, actual) in rectangle.pixels().rows().zip(decoded_rectangle.rows()) {
            assert!(pixels_eq(actual, expected, find_allowed_errors(display_pixel_format.raw())));
        }

        assert!(not_updated_pixels_eq(&framebuffer_initial, &framebuffer, region));
    })
}

#[test]
fn zlib_thousands_encoding_roundtrip() {
    proptest!(|((mut framebuffer, rectangle, _) in framebuffer_with_rectangle_and_well_formed_pixel_format())| {
        let mut encoder = ZlibThousandsEncoder::default();

        let encoded_pixels = encoder.encode(rectangle.pixels()).unwrap();

        let mut decoder = ZlibThousandsDecoder::default();

        let region = Region {
            left: rectangle.left(),
            top: rectangle.top(),
            width: rectangle.width().get(),
            height: rectangle.height().get(),
        };

        decoder.decode(&encoded_pixels, region, &mut framebuffer).unwrap();

        let decoded_rectangle = framebuffer.buffer().sub_image(region.left, region.top, region.width, region.height);

        for (expected, actual) in rectangle.pixels().rows().zip(decoded_rectangle.rows()) {
            // Raw encoding can be lossy with 16/15/8 bpp.
            // So we have to check not whether they are identical, but rather close enough.
            assert!(pixels_eq(actual, expected, find_allowed_errors(CheckedPixelFormat::ZLIB_THOUSANDS_SOURCE_PIXEL_FORMAT.raw())));
        }
    });
}

fn find_allowed_errors(destination_pixel_format: &PixelFormat) -> RGB8 {
    // The allowed error depends on:
    //
    //  a) The number of bits the format can hold
    //  b) The number of bits the source format could hold
    //
    // TigerVNC reference: https://github.com/TigerVNC/tigervnc/blob/24a89098ffa13b33bc5bb712530e1e19ee948823/tests/unit/conv.cxx#L83C3-L90

    // In tests, we use PixelFormat::BPP32_COMMON, so it's fine to have it hardcoded here.
    let red_coding_bits = PixelFormat::BPP32_COMMON.red_max.trailing_ones();
    let green_coding_bits = PixelFormat::BPP32_COMMON.green_max.trailing_ones();
    let blue_coding_bits = PixelFormat::BPP32_COMMON.blue_max.trailing_ones();

    let source_pixel_format = PixelFormat::BPP32_COMMON;
    let source_red_bits = source_pixel_format.red_max.trailing_ones();
    let source_green_bits = source_pixel_format.green_max.trailing_ones();
    let source_blue_bits = source_pixel_format.blue_max.trailing_ones();

    let destination_red_bits = destination_pixel_format.red_max.trailing_ones();
    let destination_green_bits = destination_pixel_format.green_max.trailing_ones();
    let destination_blue_bits = destination_pixel_format.blue_max.trailing_ones();

    let red_error = (1 << (red_coding_bits - core::cmp::min(destination_red_bits, source_red_bits))) - 1;
    let green_error = (1 << (green_coding_bits - core::cmp::min(destination_green_bits, source_green_bits))) - 1;
    let blue_error = (1 << (blue_coding_bits - core::cmp::min(destination_blue_bits, source_blue_bits))) - 1;

    RGB8::new(red_error, green_error, blue_error)
}

fn pixels_eq(actual: &[RGB8], expected: &[RGB8], epsilon: RGB8) -> bool {
    actual.iter().zip(expected).all(|(actual, expected)| {
        (i16::from(actual.r) - i16::from(expected.r)).abs() <= i16::from(epsilon.r)
            && (i16::from(actual.g) - i16::from(expected.g)).abs() <= i16::from(epsilon.g)
            && (i16::from(actual.b) - i16::from(expected.b)).abs() <= i16::from(epsilon.b)
    })
}

fn not_updated_pixels_eq(
    initial_framebuffer: &Framebuffer,
    updated_framebuffer: &Framebuffer,
    update_region: Region,
) -> bool {
    initial_framebuffer
        .buffer()
        .pixels()
        .zip(updated_framebuffer.buffer().pixels())
        .enumerate()
        .all(|(i, (actual, expected))| {
            let col_idx = i % initial_framebuffer.width();
            let row_idx = i / initial_framebuffer.width();

            if (col_idx >= update_region.left && col_idx < update_region.left + update_region.width)
                || (row_idx >= update_region.top && row_idx < update_region.top + update_region.height)
            {
                return true;
            }

            actual == expected
        })
}
