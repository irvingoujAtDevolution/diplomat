#![allow(
    unused_crate_dependencies,
    reason = "integration test binary inherits package deps; only a subset is used here"
)]
#![allow(
    clippy::unwrap_used,
    clippy::as_conversions,
    reason = "test helpers use unwrap/as for brevity"
)]

use ironvnc_compression::zlib;
use ironvnc_core::{BitsPerPixel, CheckedPixelFormat, Encoding as _, PixelFormat, WriteBuf};
use ironvnc_graphics::{COLOR_DARK, Framebuffer, PixelLayout, PixelsDecoder as _, RGB8, Region};
use ironvnc_rfbext_impl::{CoRreDecoder, RreDecoder, ZrleDecoder};
use ironvnc_rfbext_pdu::encoding::{CoRre, Rre, Zrle};

fn rgb888be_pixel(r: u8, g: u8, b: u8) -> [u8; 4] {
    [0x00, r, g, b]
}

fn cpixel_be(r: u8, g: u8, b: u8) -> [u8; 3] {
    [r, g, b]
}

fn compress(data: &[u8]) -> Vec<u8> {
    let mut compressor = zlib::Compressor::new(zlib::CompressionConfig::default().with_header());
    let mut out = WriteBuf::new();
    compressor.compress(data, &mut out).unwrap();
    out.filled().to_vec()
}

fn compress_sync_stream(chunks: &[&[u8]]) -> Vec<Vec<u8>> {
    let mut compressor = zlib::Compressor::new(
        zlib::CompressionConfig::default()
            .with_header()
            .with_flush(zlib::FlushCompress::Sync)
            .with_output_buffer_size(4096),
    );
    chunks
        .iter()
        .map(|chunk| {
            let mut out = WriteBuf::new();
            compressor.compress(chunk, &mut out).unwrap();
            out.filled().to_vec()
        })
        .collect()
}

fn bgr888be() -> CheckedPixelFormat {
    CheckedPixelFormat::new(PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 24,
        big_endian: true,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        red_shift: 0,
        green_shift: 8,
        blue_shift: 16,
    })
    .unwrap()
}

/// 16-bit RGB565 colour packed in a 32-bpp PIXEL (not max=255).
fn rgb565_32le() -> CheckedPixelFormat {
    CheckedPixelFormat::new(PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 16,
        big_endian: false,
        true_color: true,
        red_max: 31,
        green_max: 63,
        blue_max: 31,
        red_shift: 11,
        green_shift: 5,
        blue_shift: 0,
    })
    .unwrap()
}

#[test]
fn rre_solid_background() {
    let mut decoder = RreDecoder::new(CheckedPixelFormat::RGB888BE);
    let width = 4;
    let height = 4;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let mut input = Vec::new();
    input.extend_from_slice(&0u32.to_be_bytes());
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0x00, 0x00));

    decoder.decode(&input, region, &mut framebuffer).unwrap();

    let expected = RGB8::new(0xFF, 0x00, 0x00);
    assert!(framebuffer.to_rgb_image().pixels().all(|p| p == expected));
}

#[test]
fn rre_background_with_subrects() {
    let mut decoder = RreDecoder::new(CheckedPixelFormat::RGB888BE);
    let width = 4;
    let height = 4;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let mut input = Vec::new();
    input.extend_from_slice(&2u32.to_be_bytes());
    input.extend_from_slice(&rgb888be_pixel(0x00, 0xFF, 0x00));
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0x00, 0x00));
    input.extend_from_slice(&0u16.to_be_bytes());
    input.extend_from_slice(&0u16.to_be_bytes());
    input.extend_from_slice(&2u16.to_be_bytes());
    input.extend_from_slice(&2u16.to_be_bytes());
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0x00, 0x00));
    input.extend_from_slice(&2u16.to_be_bytes());
    input.extend_from_slice(&2u16.to_be_bytes());
    input.extend_from_slice(&2u16.to_be_bytes());
    input.extend_from_slice(&2u16.to_be_bytes());

    decoder.decode(&input, region, &mut framebuffer).unwrap();

    let expected = [
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
    ];
    assert_eq!(framebuffer.to_rgb_image().buf().as_slice(), expected.as_slice());
}

#[test]
fn rre_subrect_out_of_bounds_errors() {
    let mut decoder = RreDecoder::new(CheckedPixelFormat::RGB888BE);
    let mut framebuffer = Framebuffer::new(4, 4, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width: 4,
        height: 4,
    };

    let mut input = Vec::new();
    input.extend_from_slice(&1u32.to_be_bytes());
    input.extend_from_slice(&rgb888be_pixel(0, 0, 0));
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0, 0));
    input.extend_from_slice(&3u16.to_be_bytes());
    input.extend_from_slice(&3u16.to_be_bytes());
    input.extend_from_slice(&2u16.to_be_bytes());
    input.extend_from_slice(&2u16.to_be_bytes());

    assert!(decoder.decode(&input, region, &mut framebuffer).is_err());
}

#[test]
fn rre_zero_size_subrect_errors() {
    let mut decoder = RreDecoder::new(CheckedPixelFormat::RGB888BE);
    let mut framebuffer = Framebuffer::new(4, 4, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width: 4,
        height: 4,
    };

    let mut input = Vec::new();
    input.extend_from_slice(&1u32.to_be_bytes());
    input.extend_from_slice(&rgb888be_pixel(0, 0, 0));
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0, 0));
    input.extend_from_slice(&0u16.to_be_bytes());
    input.extend_from_slice(&0u16.to_be_bytes());
    input.extend_from_slice(&0u16.to_be_bytes());
    input.extend_from_slice(&1u16.to_be_bytes());

    assert!(decoder.decode(&input, region, &mut framebuffer).is_err());
}

#[test]
fn rre_truncated_payload_errors() {
    let mut decoder = RreDecoder::new(CheckedPixelFormat::RGB888BE);
    let mut framebuffer = Framebuffer::new(4, 4, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width: 4,
        height: 4,
    };

    let mut input = Vec::new();
    input.extend_from_slice(&1u32.to_be_bytes());
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0x00, 0x00));

    assert!(decoder.decode(&input, region, &mut framebuffer).is_err());
}

#[test]
fn rre_find_data_length() {
    let pf = PixelFormat::RGB888LE;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&1u32.to_be_bytes());
    bytes.extend_from_slice(&[0u8; 4]);
    bytes.extend_from_slice(&[0u8; 4]);
    bytes.extend_from_slice(&[0u8; 8]);

    let len = Rre::find_data_length(&bytes, &pf, 16, 16).unwrap().unwrap();
    assert_eq!(len, bytes.len());
    assert!(
        Rre::find_data_length(&bytes[..bytes.len() - 1], &pf, 16, 16)
            .unwrap()
            .is_none()
    );
}

#[test]
fn corre_solid_background() {
    let mut decoder = CoRreDecoder::new(CheckedPixelFormat::RGB888BE);
    let width = 4;
    let height = 4;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let mut input = Vec::new();
    input.extend_from_slice(&0u32.to_be_bytes());
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0x00, 0x00));

    decoder.decode(&input, region, &mut framebuffer).unwrap();

    let expected = RGB8::new(0xFF, 0x00, 0x00);
    assert!(framebuffer.to_rgb_image().pixels().all(|p| p == expected));
}

#[test]
fn corre_background_with_subrects() {
    let mut decoder = CoRreDecoder::new(CheckedPixelFormat::RGB888BE);
    let width = 4;
    let height = 4;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let mut input = Vec::new();
    input.extend_from_slice(&2u32.to_be_bytes());
    input.extend_from_slice(&rgb888be_pixel(0x00, 0xFF, 0x00));
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0x00, 0x00));
    input.extend_from_slice(&[0, 0, 2, 2]);
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0x00, 0x00));
    input.extend_from_slice(&[2, 2, 2, 2]);

    decoder.decode(&input, region, &mut framebuffer).unwrap();

    let expected = [
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 0, g: 255, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
        RGB8 { r: 255, g: 0, b: 0 },
    ];
    assert_eq!(framebuffer.to_rgb_image().buf().as_slice(), expected.as_slice());
}

#[test]
fn corre_subrect_out_of_bounds_errors() {
    let mut decoder = CoRreDecoder::new(CheckedPixelFormat::RGB888BE);
    let mut framebuffer = Framebuffer::new(4, 4, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width: 4,
        height: 4,
    };

    let mut input = Vec::new();
    input.extend_from_slice(&1u32.to_be_bytes());
    input.extend_from_slice(&rgb888be_pixel(0, 0, 0));
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0, 0));
    input.extend_from_slice(&[3, 3, 2, 2]);

    assert!(decoder.decode(&input, region, &mut framebuffer).is_err());
}

#[test]
fn corre_zero_size_subrect_errors() {
    let mut decoder = CoRreDecoder::new(CheckedPixelFormat::RGB888BE);
    let mut framebuffer = Framebuffer::new(4, 4, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width: 4,
        height: 4,
    };

    let mut input = Vec::new();
    input.extend_from_slice(&1u32.to_be_bytes());
    input.extend_from_slice(&rgb888be_pixel(0, 0, 0));
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0, 0));
    input.extend_from_slice(&[0, 0, 0, 1]);

    assert!(decoder.decode(&input, region, &mut framebuffer).is_err());
}

#[test]
fn corre_find_data_length() {
    let pf = PixelFormat::RGB888LE;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&1u32.to_be_bytes());
    bytes.extend_from_slice(&[0u8; 4]);
    bytes.extend_from_slice(&[0u8; 4]);
    bytes.extend_from_slice(&[0u8; 4]);

    let len = CoRre::find_data_length(&bytes, &pf, 16, 16).unwrap().unwrap();
    assert_eq!(len, bytes.len());
    assert!(
        CoRre::find_data_length(&bytes[..bytes.len() - 1], &pf, 16, 16)
            .unwrap()
            .is_none()
    );
}

#[test]
fn zrle_solid_tile() {
    let mut decoder = ZrleDecoder::new(CheckedPixelFormat::RGB888BE);
    let width = 4;
    let height = 4;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let mut tiles = Vec::new();
    tiles.push(1u8);
    tiles.extend_from_slice(&cpixel_be(0xFF, 0x00, 0x00));

    let compressed = compress(&tiles);
    decoder.decode(&compressed, region, &mut framebuffer).unwrap();

    let expected = RGB8::new(0xFF, 0x00, 0x00);
    assert!(framebuffer.to_rgb_image().pixels().all(|p| p == expected));
}

#[test]
fn zrle_raw_tile() {
    let mut decoder = ZrleDecoder::new(CheckedPixelFormat::RGB888BE);
    let width = 2;
    let height = 2;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let mut tiles = Vec::new();
    tiles.push(0u8);
    tiles.extend_from_slice(&cpixel_be(0xFF, 0x00, 0x00));
    tiles.extend_from_slice(&cpixel_be(0x00, 0xFF, 0x00));
    tiles.extend_from_slice(&cpixel_be(0x00, 0x00, 0xFF));
    tiles.extend_from_slice(&cpixel_be(0xFF, 0xFF, 0x00));

    let compressed = compress(&tiles);
    decoder.decode(&compressed, region, &mut framebuffer).unwrap();

    assert_eq!(
        framebuffer.to_rgb_image().buf().as_slice(),
        &[
            RGB8::new(0xFF, 0x00, 0x00),
            RGB8::new(0x00, 0xFF, 0x00),
            RGB8::new(0x00, 0x00, 0xFF),
            RGB8::new(0xFF, 0xFF, 0x00),
        ]
    );
}

#[test]
fn zrle_plain_rle_tile() {
    let mut decoder = ZrleDecoder::new(CheckedPixelFormat::RGB888BE);
    let width = 3;
    let height = 1;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let mut tiles = Vec::new();
    tiles.push(128u8);
    tiles.extend_from_slice(&cpixel_be(0x00, 0x00, 0xFF));
    tiles.push(2u8);

    let compressed = compress(&tiles);
    decoder.decode(&compressed, region, &mut framebuffer).unwrap();

    let expected = RGB8::new(0x00, 0x00, 0xFF);
    assert!(framebuffer.to_rgb_image().pixels().all(|p| p == expected));
}

#[test]
fn zrle_palette_tile_two_colors() {
    let mut decoder = ZrleDecoder::new(CheckedPixelFormat::RGB888BE);
    let width = 4;
    let height = 1;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let mut tiles = Vec::new();
    tiles.push(2u8);
    tiles.extend_from_slice(&cpixel_be(0xFF, 0x00, 0x00));
    tiles.extend_from_slice(&cpixel_be(0x00, 0x00, 0xFF));
    tiles.push(0b0101_0000);

    let compressed = compress(&tiles);
    decoder.decode(&compressed, region, &mut framebuffer).unwrap();

    assert_eq!(
        framebuffer.to_rgb_image().buf().as_slice(),
        &[
            RGB8::new(0xFF, 0x00, 0x00),
            RGB8::new(0x00, 0x00, 0xFF),
            RGB8::new(0xFF, 0x00, 0x00),
            RGB8::new(0x00, 0x00, 0xFF),
        ]
    );
}

#[test]
fn zrle_invalid_subencoding_errors() {
    let mut decoder = ZrleDecoder::new(CheckedPixelFormat::RGB888BE);
    let mut framebuffer = Framebuffer::new(2, 2, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width: 2,
        height: 2,
    };

    let compressed = compress(&[17u8]);
    assert!(decoder.decode(&compressed, region, &mut framebuffer).is_err());
}

#[test]
fn zrle_find_data_length() {
    let pf = PixelFormat::RGB888LE;
    let payload = [1u8, 2, 3, 4];
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&payload);

    let len = Zrle::find_data_length(&bytes, &pf, 16, 16).unwrap().unwrap();
    assert_eq!(len, bytes.len());

    let unpacked = Zrle::unpack_payload(&bytes, &pf, 16, 16).unwrap();
    assert_eq!(unpacked, &payload);

    // Incomplete length tag → not enough to know the frame size yet.
    assert!(Zrle::find_data_length(&bytes[..3], &pf, 16, 16).unwrap().is_none());
}

#[test]
fn zrle_multi_tile_region() {
    let mut decoder = ZrleDecoder::new(CheckedPixelFormat::RGB888BE);
    let width = 65;
    let height = 1;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let mut tiles = Vec::new();
    tiles.push(1u8);
    tiles.extend_from_slice(&cpixel_be(0xFF, 0x00, 0x00));
    tiles.push(1u8);
    tiles.extend_from_slice(&cpixel_be(0x00, 0x00, 0xFF));

    let compressed = compress(&tiles);
    decoder.decode(&compressed, region, &mut framebuffer).unwrap();

    let image = framebuffer.to_rgb_image();
    let pixels = image.buf().as_slice();
    assert_eq!(pixels.len(), 65);
    assert!(pixels[..64].iter().all(|p| *p == RGB8::new(0xFF, 0x00, 0x00)));
    assert_eq!(pixels[64], RGB8::new(0x00, 0x00, 0xFF));
}

#[test]
fn zrle_palette_four_colors_two_bit() {
    let mut decoder = ZrleDecoder::new(CheckedPixelFormat::RGB888BE);
    let width = 3;
    let height = 2;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let mut tiles = Vec::new();
    tiles.push(4u8);
    tiles.extend_from_slice(&cpixel_be(0xFF, 0x00, 0x00));
    tiles.extend_from_slice(&cpixel_be(0x00, 0xFF, 0x00));
    tiles.extend_from_slice(&cpixel_be(0x00, 0x00, 0xFF));
    tiles.extend_from_slice(&cpixel_be(0xFF, 0xFF, 0x00));
    tiles.push(0b0001_1000);
    tiles.push(0b1100_0100);

    let compressed = compress(&tiles);
    decoder.decode(&compressed, region, &mut framebuffer).unwrap();

    assert_eq!(
        framebuffer.to_rgb_image().buf().as_slice(),
        &[
            RGB8::new(0xFF, 0x00, 0x00),
            RGB8::new(0x00, 0xFF, 0x00),
            RGB8::new(0x00, 0x00, 0xFF),
            RGB8::new(0xFF, 0xFF, 0x00),
            RGB8::new(0xFF, 0x00, 0x00),
            RGB8::new(0x00, 0xFF, 0x00),
        ]
    );
}

#[test]
fn zrle_palette_rle_tile() {
    let mut decoder = ZrleDecoder::new(CheckedPixelFormat::RGB888BE);
    let width = 4;
    let height = 1;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let mut tiles = Vec::new();
    tiles.push(130u8);
    tiles.extend_from_slice(&cpixel_be(0xFF, 0x00, 0x00));
    tiles.extend_from_slice(&cpixel_be(0x00, 0x00, 0xFF));
    tiles.push(0u8);
    tiles.push(128u8 | 1);
    tiles.push(2u8);

    let compressed = compress(&tiles);
    decoder.decode(&compressed, region, &mut framebuffer).unwrap();

    assert_eq!(
        framebuffer.to_rgb_image().buf().as_slice(),
        &[
            RGB8::new(0xFF, 0x00, 0x00),
            RGB8::new(0x00, 0x00, 0xFF),
            RGB8::new(0x00, 0x00, 0xFF),
            RGB8::new(0x00, 0x00, 0xFF),
        ]
    );
}

#[test]
fn zrle_plain_rle_ff_length_continuation() {
    let mut decoder = ZrleDecoder::new(CheckedPixelFormat::RGB888BE);
    let width = 16;
    let height = 16;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let mut tiles = Vec::new();
    tiles.push(128u8);
    tiles.extend_from_slice(&cpixel_be(0x11, 0x22, 0x33));
    tiles.push(255u8);
    tiles.push(0u8);

    let compressed = compress(&tiles);
    decoder.decode(&compressed, region, &mut framebuffer).unwrap();

    let expected = RGB8::new(0x11, 0x22, 0x33);
    assert!(framebuffer.to_rgb_image().pixels().all(|p| p == expected));
}

#[test]
fn zrle_solid_tile_rgb888le() {
    let mut decoder = ZrleDecoder::new(CheckedPixelFormat::RGB888LE);
    let width = 2;
    let height = 2;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    // RGB888LE: red_shift=16, LE wire PIXEL is B,G,R,0 → compact CPIXEL is B,G,R
    let mut tiles = Vec::new();
    tiles.push(1u8);
    tiles.extend_from_slice(&[0xCC, 0xBB, 0xAA]);

    let compressed = compress(&tiles);
    decoder.decode(&compressed, region, &mut framebuffer).unwrap();

    let expected = RGB8::new(0xAA, 0xBB, 0xCC);
    assert!(framebuffer.to_rgb_image().pixels().all(|p| p == expected));
}

#[test]
fn zrle_rle_run_exceeds_tile_errors() {
    let mut decoder = ZrleDecoder::new(CheckedPixelFormat::RGB888BE);
    let mut framebuffer = Framebuffer::new(2, 2, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width: 2,
        height: 2,
    };

    let mut tiles = Vec::new();
    tiles.push(128u8);
    tiles.extend_from_slice(&cpixel_be(0xFF, 0x00, 0x00));
    tiles.push(4u8);

    let compressed = compress(&tiles);
    assert!(decoder.decode(&compressed, region, &mut framebuffer).is_err());
}

#[test]
fn zrle_solid_tile_bgr888be() {
    // BGR layout is not `is_rgb_888()`, but still uses 3-byte CPIXEL on the wire.
    let mut decoder = ZrleDecoder::new(bgr888be());
    let width = 2;
    let height = 2;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    // BE PIXEL for pure red (R=0xFF) is [0x00, B=0, G=0, R=0xFF] → CPIXEL [0x00, 0x00, 0xFF].
    let mut tiles = Vec::new();
    tiles.push(1u8);
    tiles.extend_from_slice(&[0x00, 0x00, 0xFF]);

    let compressed = compress(&tiles);
    decoder.decode(&compressed, region, &mut framebuffer).unwrap();

    let expected = RGB8::new(0xFF, 0x00, 0x00);
    assert!(framebuffer.to_rgb_image().pixels().all(|p| p == expected));
}

#[test]
fn zrle_solid_tile_rgb565_in_32bpp_le() {
    // RFC 6143: 32-bpp depth≤24 with colour bits in the LS 3 bytes uses 3-byte CPIXEL
    // even when channel maxima are not 255 (e.g. RGB565 packed in 32 bits).
    let mut decoder = ZrleDecoder::new(rgb565_32le());
    let width = 2;
    let height = 2;
    let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    // Pure red: pixel value 31<<11 = 0x0000F800. LE PIXEL bytes [00, F8, 00, 00]
    // → compact LS CPIXEL [00, F8, 00].
    let mut tiles = Vec::new();
    tiles.push(1u8);
    tiles.extend_from_slice(&[0x00, 0xF8, 0x00]);

    let compressed = compress(&tiles);
    decoder.decode(&compressed, region, &mut framebuffer).unwrap();

    let expected = RGB8::new(0xFF, 0x00, 0x00);
    assert!(framebuffer.to_rgb_image().pixels().all(|p| p == expected));
}

#[test]
fn zrle_persistent_zlib_stream_across_rectangles() {
    // Real ZRLE keeps one zlib stream across rectangles (Sync flush, not Finish).
    let mut decoder = ZrleDecoder::new(CheckedPixelFormat::RGB888BE);

    let mut tiles1 = Vec::new();
    tiles1.push(1u8);
    tiles1.extend_from_slice(&cpixel_be(0xFF, 0x00, 0x00));

    let mut tiles2 = Vec::new();
    tiles2.push(1u8);
    tiles2.extend_from_slice(&cpixel_be(0x00, 0xFF, 0x00));

    let chunks = compress_sync_stream(&[&tiles1, &tiles2]);
    assert_eq!(chunks.len(), 2);

    let region = Region {
        left: 0,
        top: 0,
        width: 2,
        height: 2,
    };

    let mut framebuffer = Framebuffer::new(2, 2, PixelLayout::Rgba, COLOR_DARK);
    decoder.decode(&chunks[0], region, &mut framebuffer).unwrap();
    assert!(
        framebuffer
            .to_rgb_image()
            .pixels()
            .all(|p| p == RGB8::new(0xFF, 0x00, 0x00))
    );

    let mut framebuffer = Framebuffer::new(2, 2, PixelLayout::Rgba, COLOR_DARK);
    decoder.decode(&chunks[1], region, &mut framebuffer).unwrap();
    assert!(
        framebuffer
            .to_rgb_image()
            .pixels()
            .all(|p| p == RGB8::new(0x00, 0xFF, 0x00))
    );
}
