use ironvnc_core::{BitsPerPixel, CheckedPixelFormat, PixelFormat};
use ironvnc_graphics::{COLOR_DARK, Framebuffer, PixelsDecoder as _, RGB8, Region};
use ironvnc_rfbext_impl::HextileDecoder;

const EXPECTED: [RGB8; 16] = [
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

fn default_pixel_format() -> CheckedPixelFormat {
    CheckedPixelFormat::new(PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 24,
        big_endian: true,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        red_shift: 16,
        green_shift: 8,
        blue_shift: 0,
    })
    .expect("pixel format is well-formed")
}

#[test]
fn hextile_raw_tile() {
    let mut decoder = HextileDecoder::new(default_pixel_format()).unwrap();

    let width = 4;
    let height = 4;
    let mut framebuffer = Framebuffer::new(width, height, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let input = [
        0x01, // Raw subencoding type
        0x00, 0xFF, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0xFF,
        0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0xFF, 0x00,
        0x00, 0x00, 0xFF, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00,
        0xFF, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00,
    ];

    decoder.decode(&input, region, &mut framebuffer).unwrap();

    let actual = framebuffer.buffer();
    assert_eq!(&EXPECTED, actual.buf());
}

#[test]
fn hextile_solid_background() {
    let mut decoder = HextileDecoder::new(default_pixel_format()).unwrap();

    let width = 4;
    let height = 4;
    let mut framebuffer = Framebuffer::new(width, height, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let expected = RGB8::new(0xFF, 0x00, 0x00);
    let input = [
        0x02, // Background subtype
        0x00, 0xff, 0x00, 0x00,
    ];

    decoder.decode(&input, region, &mut framebuffer).unwrap();

    let actual = framebuffer.buffer();
    assert!(actual.pixels().all(|pixel| pixel == expected));
}

#[test]
fn hextile_fg_bg_subrects() {
    let mut decoder = HextileDecoder::new(default_pixel_format()).unwrap();
    let width = 4;
    let height = 4;
    let mut framebuffer = Framebuffer::new(width, height, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let input = vec![
        0x02 | 0x04 | 0x08, // Background, Foreground and AnySubrects subencodings
        // Background pixel
        0x00,
        0x00,
        0xFF,
        0x00,
        // Foreground pixel
        0x00,
        0xFF,
        0x00,
        0x00,
        2,            // Subrects count
        0,            // x: 0, y: 0
        1 | (1 << 4), // width: 2, height: 2
        2 | (2 << 4), // x: 2, y: 2
        1 | (1 << 4), // width: 2, height: 2
    ];

    decoder.decode(&input, region, &mut framebuffer).unwrap();

    let actual = framebuffer.buffer();
    assert_eq!(&EXPECTED, actual.buf());
}

#[test]
fn hextile_bg_with_empty_frame_afterwards() {
    let mut decoder = HextileDecoder::new(default_pixel_format()).unwrap();

    let width = 8;
    let height = 4;
    let mut framebuffer = Framebuffer::new(width, height, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let input = vec![
        0x02, // Background subencoding
        0x00, 0x00, 0xFF, 0x00, // Background pixel
        0x00, // Empty frame
        // The same background
        0xFF, 0x00, 0xFF, 0x00, 0xFF, 0x00, 0xFF, 0x00,
    ];

    // RGBA
    let expected = vec![RGB8::new(0x00, 0xFF, 0x00); 32];
    decoder.decode(&input, region, &mut framebuffer).unwrap();

    let actual = framebuffer.buffer();
    assert_eq!(&expected, actual.buf());
}

#[test]
fn hextile_bg_with_coloured_subrects() {
    let mut decoder = HextileDecoder::new(default_pixel_format()).unwrap();
    let width = 4;
    let height = 4;
    let mut framebuffer = Framebuffer::new(width, height, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width,
        height,
    };

    let input = vec![
        0x02 | 0x08 | 0x10, // Background, AnuSubrects, ColouredSubrects subencodings
        // Background pixel
        0x00,
        0x00,
        0xFF,
        0x00,
        2, // Subrects count
        // Foreground pixel
        0x00,
        0xFF,
        0x00,
        0x00,
        0,            // x: 0, y: 0
        1 | (1 << 4), // width: 2, height: 2
        // Foreground pixel
        0x00,
        0xFF,
        0x00,
        0x00,
        2 | (2 << 4), // Foreground pixel
        1 | (1 << 4), // width: 2, height: 2
    ];

    decoder.decode(&input, region, &mut framebuffer).unwrap();

    let actual = framebuffer.buffer();
    assert_eq!(&EXPECTED, actual.buf());
}

#[test]
fn hextile_use_cached_fg_bg_if_not_specified() {
    let mut decoder = HextileDecoder::new(default_pixel_format()).unwrap();
    let width: u8 = 4;
    let height = 18;
    let mut framebuffer = Framebuffer::new(usize::from(width), height, COLOR_DARK);
    let region = Region {
        left: 0,
        top: 0,
        width: usize::from(width),
        height,
    };

    let mut input: Vec<u8> = vec![
        0x02 | 0x04 | 0x08, // Background, Foreground and AnySubrects subencodings
        // Background pixel
        0xFF,
        0x00,
        0xFF,
        0x00,
        // Foreground pixel
        0xFF,
        0xFF,
        0x00,
        0x00,
        8, // subrects count
    ];

    for i in 0..width {
        input.push(i * width); // x: 0, y: i*4
        input.push(1 | (1 << width)); // width: 2, height: 2
        input.push((2 << width) | (i * width + 2)); // x: 2, y: i * 4 + 2
        input.push(1 | (1 << width)); // width: 2, height: 2
    }

    input.push(0x08); // anysubrects
    input.push(1); // 1 subrect
    input.push(0); // x: 0, y: 0
    input.push(1 | (1 << 4)); // width: 2, height: 2

    let expected = [
        EXPECTED.as_slice(),
        EXPECTED.as_slice(),
        EXPECTED.as_slice(),
        EXPECTED.as_slice(),
        &EXPECTED[..8],
    ]
    .concat();

    decoder.decode(&input, region, &mut framebuffer).unwrap();

    let actual = framebuffer.buffer();
    assert_eq!(&expected, actual.buf());
}
