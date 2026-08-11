use ironvnc_core::{CheckedPixelFormat, Encoding as _, PixelFormat};
use ironvnc_graphics::{COLOR_DARK, Framebuffer, PixelLayout, PixelsDecoder as _, RGB8, Region};
use ironvnc_rfbext_impl::CoRreDecoder;
use ironvnc_rfbext_pdu::encoding::CoRre;

fn rgb888be_pixel(r: u8, g: u8, b: u8) -> [u8; 4] {
    [0x00, r, g, b]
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
    input.extend_from_slice(&rgb888be_pixel(0x00, 0xFF, 0x00)); // bg green
    // subrect 1: red at 0,0 2x2
    input.extend_from_slice(&rgb888be_pixel(0xFF, 0x00, 0x00));
    input.extend_from_slice(&[0, 0, 2, 2]);
    // subrect 2: red at 2,2 2x2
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
    input.extend_from_slice(&[3, 3, 2, 2]); // overflows 4×4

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
    input.extend_from_slice(&[0, 0, 0, 1]); // zero width

    assert!(decoder.decode(&input, region, &mut framebuffer).is_err());
}

#[test]
fn corre_find_data_length() {
    let pf = PixelFormat::RGB888LE;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&1u32.to_be_bytes());
    bytes.extend_from_slice(&[0u8; 4]); // bg
    bytes.extend_from_slice(&[0u8; 4]); // fg
    bytes.extend_from_slice(&[0u8; 4]); // U8 geometry

    let len = CoRre::find_data_length(&bytes, &pf, 16, 16).unwrap().unwrap();
    assert_eq!(len, bytes.len());
    assert!(
        CoRre::find_data_length(&bytes[..bytes.len() - 1], &pf, 16, 16)
            .unwrap()
            .is_none()
    );
}
