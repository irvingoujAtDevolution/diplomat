use ironvnc_core::{CheckedPixelFormat, Encoding as _, PixelFormat};
use ironvnc_graphics::{COLOR_DARK, Framebuffer, PixelLayout, PixelsDecoder as _, RGB8, Region};
use ironvnc_rfbext_impl::RreDecoder;
use ironvnc_rfbext_pdu::encoding::Rre;

fn rgb888be_pixel(r: u8, g: u8, b: u8) -> [u8; 4] {
    // RGB888BE: high byte unused, then R, G, B
    [0x00, r, g, b]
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
    input.extend_from_slice(&0u32.to_be_bytes()); // no subrects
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

    // BG green, two red 2x2 subrects at (0,0) and (2,2)
    let mut input = Vec::new();
    input.extend_from_slice(&2u32.to_be_bytes());
    input.extend_from_slice(&rgb888be_pixel(0x00, 0xFF, 0x00)); // bg green
    // subrect 1: red at 0,0 2x2
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0x00, 0x00));
    input.extend_from_slice(&0u16.to_be_bytes());
    input.extend_from_slice(&0u16.to_be_bytes());
    input.extend_from_slice(&2u16.to_be_bytes());
    input.extend_from_slice(&2u16.to_be_bytes());
    // subrect 2: red at 2,2 2x2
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
    input.extend_from_slice(&3u16.to_be_bytes()); // x
    input.extend_from_slice(&3u16.to_be_bytes()); // y
    input.extend_from_slice(&2u16.to_be_bytes()); // w → overflows
    input.extend_from_slice(&2u16.to_be_bytes()); // h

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
    input.extend_from_slice(&0u16.to_be_bytes()); // zero width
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

    // Claims one subrect but only background is present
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
    bytes.extend_from_slice(&[0u8; 4]); // bg
    bytes.extend_from_slice(&[0u8; 4]); // fg
    bytes.extend_from_slice(&[0u8; 8]); // geometry

    let len = Rre::find_data_length(&bytes, &pf, 16, 16).unwrap().unwrap();
    assert_eq!(len, bytes.len());

    // Truncated
    assert!(
        Rre::find_data_length(&bytes[..bytes.len() - 1], &pf, 16, 16)
            .unwrap()
            .is_none()
    );
}
