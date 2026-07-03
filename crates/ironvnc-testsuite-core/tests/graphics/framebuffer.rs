use ironvnc_graphics::{COLOR_DARK, COLOR_WHITE, Framebuffer, ImgVec, PixelLayout, RGB8, Region};
use rstest::rstest;

const WIDTH: usize = 6;
const HEIGHT: usize = 6;
const PIXELS_LEN: usize = WIDTH * HEIGHT;

// It's clearer to read the test cases in the following format.
// rustfmt makes it harder to read.
#[rustfmt::skip]
const MOVED_UP_CASE: [[RGB8; PIXELS_LEN]; 2] = [[
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ],
    [
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ]
];

#[rustfmt::skip]
const MOVED_DOWN_CASE: [[RGB8; PIXELS_LEN]; 2] =
    [[
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ],
    [
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_DARK, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ]
];

#[rustfmt::skip]
const MOVED_RIGHT_CASE: [[RGB8; PIXELS_LEN]; 2] = [[
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ],
    [
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ]
];

#[rustfmt::skip]
const MOVED_LEFT_CASE: [[RGB8; PIXELS_LEN]; 2] = [[
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ],
    [
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ]
];

#[rustfmt::skip]
const MOVED_LEFT_BOTTOM_CASE: [[RGB8; PIXELS_LEN]; 2] = [[
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ],
    [
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ]
];

#[rustfmt::skip]
const MOVED_LEFT_TOP_CASE: [[RGB8; PIXELS_LEN]; 2] = [[
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ],
    [
    COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ]
];

#[rustfmt::skip]
const MOVED_RIGHT_BOTTOM_CASE: [[RGB8; PIXELS_LEN]; 2] = [[
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ],
    [
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE,
    ]
];

#[rustfmt::skip]
const MOVED_RIGHT_TOP_CASE: [[RGB8; PIXELS_LEN]; 2] = [[
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ],
    [
    COLOR_WHITE, COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE,
    COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_DARK,  COLOR_WHITE, COLOR_WHITE,
    COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE, COLOR_WHITE,
    ]
];

#[test]
fn to_owned_sub_image_extracts_offset_window() {
    let pixels = vec![
        RGB8::new(10, 11, 12),
        RGB8::new(20, 21, 22),
        RGB8::new(30, 31, 32),
        RGB8::new(40, 41, 42),
    ];
    // Stored as BGRA to confirm the window is read back as canonical RGB8 regardless of layout.
    let framebuffer = Framebuffer::from_pixels(ImgVec::new(pixels, 2, 2), PixelLayout::Bgra);

    let sub = framebuffer.to_owned_sub_image(1, 0, 1, 2);

    assert_eq!(sub.width(), 1);
    assert_eq!(sub.height(), 2);
    assert_eq!(sub.buf(), &[RGB8::new(20, 21, 22), RGB8::new(40, 41, 42)]);
}

#[test]
#[should_panic(expected = "outside the framebuffer")]
fn to_owned_sub_image_panics_when_window_exceeds_bounds() {
    let framebuffer = Framebuffer::new(2, 2, PixelLayout::Rgba, COLOR_WHITE);
    let _ = framebuffer.to_owned_sub_image(1, 0, 2, 2);
}

#[rstest]
#[expect(clippy::as_conversions)]
#[case::vertical(0, 0, WIDTH / 2, HEIGHT, (WIDTH / 2) as u16, 0)]
#[expect(clippy::as_conversions)]
#[case::horizontal(0, 0, WIDTH, HEIGHT / 2, 0, (HEIGHT / 2) as u16)]
fn copy_from_within_not_overlapping_rectangles(
    #[case] source_left: usize,
    #[case] source_top: usize,
    #[case] source_width: usize,
    #[case] source_height: usize,
    #[case] target_left: u16,
    #[case] target_top: u16,
) {
    let source_region = Region {
        left: source_left,
        top: source_top,
        width: source_width,
        height: source_height,
    };

    let mut framebuffer = Framebuffer::new(WIDTH, HEIGHT, PixelLayout::Rgba, COLOR_WHITE);
    framebuffer.fill_region_with_pixel(COLOR_DARK, source_region);

    // Copy the black source half to the destination half.
    framebuffer
        .copy_from_within(target_left, target_top, source_region)
        .expect("copying non-overlapping rectangles should succeed");

    let buffer = framebuffer.to_rgb_image();
    let expected_dark_row = [COLOR_DARK; WIDTH];

    // The entire framebuffer should be black after the copy.
    for row in buffer.rows() {
        assert_eq!(row, expected_dark_row.as_slice());
    }
}

#[rstest]
#[case::moved_up(2,1,&MOVED_UP_CASE[0],&MOVED_UP_CASE[1])]
#[case::moved_down(1,2,&MOVED_DOWN_CASE[0],&MOVED_DOWN_CASE[1])]
fn copy_from_within_overlapping_rectangles_vertical(
    #[case] source_top: usize,
    #[case] target_top: u16,
    #[case] pixels: &'static [RGB8; PIXELS_LEN],
    #[case] expected_grid: &'static [RGB8; PIXELS_LEN],
) {
    let source_region = Region {
        left: 1,
        top: source_top,
        width: 4,
        height: 3,
    };

    let mut framebuffer = Framebuffer::from_pixels(ImgVec::new(pixels.to_vec(), WIDTH, HEIGHT), PixelLayout::Rgba);

    framebuffer
        .copy_from_within(1, target_top, source_region)
        .expect("copying overlapping rectangles vertically should succeed");

    let (expected_grid, leftover) = expected_grid.as_chunks::<WIDTH>();
    assert_eq!(leftover.len(), 0); // Sanity check.
    for (actual_row, expected_row) in framebuffer.to_rgb_image().rows().zip(expected_grid) {
        assert_eq!(actual_row, expected_row);
    }
}

#[rstest]
#[case::moved_right(2, &MOVED_RIGHT_CASE[0], &MOVED_RIGHT_CASE[1])]
#[case::moved_left(0, &MOVED_LEFT_CASE[0], &MOVED_LEFT_CASE[1])]
fn copy_from_within_overlapping_rectangles_horizontal(
    #[case] target_left: u16,
    #[case] pixels: &'static [RGB8; PIXELS_LEN],
    #[case] expected_grid: &'static [RGB8; PIXELS_LEN],
) {
    let source_region = Region {
        left: 1,
        top: 1,
        width: 4,
        height: 4,
    };

    let mut framebuffer = Framebuffer::from_pixels(ImgVec::new(pixels.to_vec(), WIDTH, HEIGHT), PixelLayout::Rgba);

    framebuffer
        .copy_from_within(target_left, 1, source_region)
        .expect("copying overlapping rectangles horizontally should succeed");

    let (expected_grid, leftover) = expected_grid.as_chunks::<WIDTH>();
    assert_eq!(leftover.len(), 0); // Sanity check.
    for (actual_row, expected_row) in framebuffer.to_rgb_image().rows().zip(expected_grid) {
        assert_eq!(actual_row, expected_row);
    }
}

#[rstest]
#[case::moved_left_bottom(0, 2, &MOVED_LEFT_BOTTOM_CASE[0], &MOVED_LEFT_BOTTOM_CASE[1])]
#[case::moved_left_top(0, 0, &MOVED_LEFT_TOP_CASE[0], &MOVED_LEFT_TOP_CASE[1])]
#[case::moved_right_bottom(2, 2, &MOVED_RIGHT_BOTTOM_CASE[0], &MOVED_RIGHT_BOTTOM_CASE[1])]
#[case::moved_right_top(2, 0, &MOVED_RIGHT_TOP_CASE[0], &MOVED_RIGHT_TOP_CASE[1])]
fn copy_from_within_overlapping_rectangles_diagonal(
    #[case] target_left: u16,
    #[case] target_top: u16,
    #[case] pixels: &'static [RGB8; PIXELS_LEN],
    #[case] expected_grid: &'static [RGB8; PIXELS_LEN],
) {
    let source_region = Region {
        left: 1,
        top: 1,
        width: 4,
        height: 4,
    };

    let mut framebuffer = Framebuffer::from_pixels(ImgVec::new(pixels.to_vec(), WIDTH, HEIGHT), PixelLayout::Rgba);

    framebuffer
        .copy_from_within(target_left, target_top, source_region)
        .expect("copying overlapping rectangles diagonally should succeed");

    let (expected_grid, leftover) = expected_grid.as_chunks::<WIDTH>();
    assert_eq!(leftover.len(), 0); // Sanity check.
    for (actual_row, expected_row) in framebuffer.to_rgb_image().rows().zip(expected_grid) {
        assert_eq!(actual_row, expected_row);
    }
}
