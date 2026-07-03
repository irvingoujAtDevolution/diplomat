use ironard_impl::{
    ZLIB_16GRAY_COLOR_PALETTE_BPP32, ZLIB_HALFTONE_COLOR_PALETTE_BPP32, Zlib16GrayDecoder, Zlib16GrayEncoder,
    ZlibHalftoneDecoder, ZlibHalftoneEncoder, ZlibThousandsDecoder, ZlibThousandsEncoder,
};
use ironvnc_core::{CheckedPixelFormat, PixelFormat};
use ironvnc_graphics::{
    Framebuffer, ImgVec, PixelLayout, PixelsDecoder as _, PixelsEncoder as _, RGB8, Region, scale_pixel,
};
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

        let mut decoder = RawDecoder::new(pixel_format);
        let region = Region {
            left: rectangle.left(),
            top: rectangle.top(),
            width: rectangle.width().get(),
            height: rectangle.height().get(),
        };

        decoder.decode(&encoded_pixels, region, &mut framebuffer).unwrap();

        let decoded_framebuffer = framebuffer.to_rgb_image();
        let decoded_rectangle = decoded_framebuffer.sub_image(region.left, region.top, region.width, region.height);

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

        let mut decoder = ZlibDecoder::new(RawDecoder::new(pixel_format));

        let region = Region {
            left: rectangle.left(),
            top: rectangle.top(),
            width: rectangle.width().get(),
            height: rectangle.height().get(),
        };

        decoder.decode(&encoded_pixels, region, &mut framebuffer).unwrap();

        let decoded_framebuffer = framebuffer.to_rgb_image();
        let decoded_rectangle = decoded_framebuffer.sub_image(region.left, region.top, region.width, region.height);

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

        let decoded_framebuffer = framebuffer.to_rgb_image();
        let decoded_rectangle = decoded_framebuffer.sub_image(region.left, region.top, region.width, region.height);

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

        let decoded_framebuffer = framebuffer.to_rgb_image();
        let decoded_rectangle = decoded_framebuffer.sub_image(region.left, region.top, region.width, region.height);

        // Rectangle contains unscaled pixels, so we need to scale them to check the decoder.
        // We can't pass scaled pixels to the encoder and then scale them back (as ZlibHalftone does)
        // because of the pixel conversion error. This mismatch prevents the original pixel from being restored
        // and makes it impossible to find correct pixel index in the palette.
        for pixel in rectangle.pixels_mut() {
            *pixel = scale_pixel(*pixel, &CheckedPixelFormat::RGB888LE, &display_pixel_format);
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

        let decoded_framebuffer = framebuffer.to_rgb_image();
        let decoded_rectangle = decoded_framebuffer.sub_image(region.left, region.top, region.width, region.height);

        for (expected, actual) in rectangle.pixels().rows().zip(decoded_rectangle.rows()) {
            // Raw encoding can be lossy with 16/15/8 bpp.
            // So we have to check not whether they are identical, but rather close enough.
            assert!(pixels_eq(actual, expected, find_allowed_errors(CheckedPixelFormat::RGB555BE.raw())));
        }
    });
}

// An odd width (partial trailing byte) and a second row (per-row byte re-alignment) are the
// fragile parts of the fused palette decoders, so they get a deterministic anchor here.
#[test]
fn zlib_halftone_decode_odd_width_two_rows() {
    let dark = ZLIB_HALFTONE_COLOR_PALETTE_BPP32[0];
    let white = ZLIB_HALFTONE_COLOR_PALETTE_BPP32[1];
    let pixels = ImgVec::new(vec![white, dark, white, dark, dark, white], 3, 2);

    let mut encoder = ZlibHalftoneEncoder::new(CheckedPixelFormat::RGB888LE);
    let encoded = encoder.encode(pixels.as_ref()).unwrap();

    let mut framebuffer = Framebuffer::new(3, 2, PixelLayout::Rgba, dark);
    let region = Region {
        left: 0,
        top: 0,
        width: 3,
        height: 2,
    };
    let mut decoder = ZlibHalftoneDecoder::new(CheckedPixelFormat::RGB888LE);
    decoder.decode(&encoded, region, &mut framebuffer).unwrap();

    assert_eq!(framebuffer.to_rgb_image().buf(), pixels.buf());
}

#[test]
fn zlib_16gray_decode_odd_width_two_rows() {
    let palette = &ZLIB_16GRAY_COLOR_PALETTE_BPP32;
    let pixels = ImgVec::new(
        vec![palette[3], palette[5], palette[9], palette[0], palette[15], palette[1]],
        3,
        2,
    );

    let mut encoder = Zlib16GrayEncoder::default();
    let encoded = encoder.encode(pixels.as_ref()).unwrap();

    let mut framebuffer = Framebuffer::new(3, 2, PixelLayout::Rgba, palette[0]);
    let region = Region {
        left: 0,
        top: 0,
        width: 3,
        height: 2,
    };
    let mut decoder = Zlib16GrayDecoder::new(CheckedPixelFormat::RGB888LE);
    decoder.decode(&encoded, region, &mut framebuffer).unwrap();

    assert_eq!(framebuffer.to_rgb_image().buf(), pixels.buf());
}

fn find_allowed_errors(destination_pixel_format: &PixelFormat) -> RGB8 {
    // The allowed error depends on:
    //
    //  a) The number of bits the format can hold
    //  b) The number of bits the source format could hold
    //
    // TigerVNC reference: https://github.com/TigerVNC/tigervnc/blob/24a89098ffa13b33bc5bb712530e1e19ee948823/tests/unit/conv.cxx#L83C3-L90

    // In tests, we use PixelFormat::RGB888LE, so it's fine to have it hardcoded here.
    let red_coding_bits = PixelFormat::RGB888LE.red_max.trailing_ones();
    let green_coding_bits = PixelFormat::RGB888LE.green_max.trailing_ones();
    let blue_coding_bits = PixelFormat::RGB888LE.blue_max.trailing_ones();

    let source_pixel_format = PixelFormat::RGB888LE;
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
    let initial = initial_framebuffer.to_rgb_image();
    let updated = updated_framebuffer.to_rgb_image();

    initial
        .pixels()
        .zip(updated.pixels())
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
