use ironvnc_core::{BitsPerPixel, CheckedPixelFormat, PixelFormat};
use rstest::rstest;

fn color_map_case() -> PixelFormat {
    PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 24,
        big_endian: false,
        true_color: false,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        red_shift: 16,
        green_shift: 8,
        blue_shift: 0,
    }
}

fn invalid_color_max_values_case() -> PixelFormat {
    PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 24,
        big_endian: false,
        true_color: true,
        red_max: 0,
        green_max: 300,
        blue_max: 255,
        red_shift: 16,
        green_shift: 8,
        blue_shift: 0,
    }
}

fn depth_greater_than_bits_per_pixel_case() -> PixelFormat {
    PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp16,
        depth: 24,
        big_endian: false,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        red_shift: 16,
        green_shift: 8,
        blue_shift: 0,
    }
}

fn not_monotonic_color_shifts_case() -> PixelFormat {
    PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 24,
        big_endian: false,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        red_shift: 8,
        green_shift: 16,
        blue_shift: 0,
    }
}

fn invalid_color_depth_rgb_order_case() -> PixelFormat {
    PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 24,
        big_endian: false,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        // red_depth is 24 - 15 = 9, which is invalid
        red_shift: 15,
        green_shift: 8,
        blue_shift: 0,
    }
}

fn invalid_color_depth_bgr_order_case() -> PixelFormat {
    PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 24,
        big_endian: false,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        // red_depth is 8 - 8 = 0, which is invalid
        red_shift: 8,
        green_shift: 8,
        blue_shift: 16,
    }
}

fn color_depth_less_then_red_shift_rgb_order_case() -> PixelFormat {
    PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 16,
        big_endian: false,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        red_shift: 20,
        green_shift: 8,
        blue_shift: 0,
    }
}

fn color_depth_less_then_blue_shift_bgr_order_case() -> PixelFormat {
    PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 16,
        big_endian: false,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        red_shift: 0,
        green_shift: 8,
        blue_shift: 20,
    }
}

fn color_depths_sum_not_equal_to_pixel_depth_case() -> PixelFormat {
    PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 32,
        big_endian: false,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        red_shift: 16,
        green_shift: 8,
        blue_shift: 0,
    }
}

fn color_max_not_consistent_with_color_depth_rgb_order_case() -> PixelFormat {
    PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 24,
        big_endian: false,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        // red_depth is 24 - 15 = 7, for which red_max must be 127
        red_shift: 17,
        // green_depth is 17 - 10 = 7, for which green_max must be 127
        green_shift: 10,
        // blue_depth is 10 - 8 = 2, for which blue_max must be 3
        blue_shift: 8,
    }
}

fn color_max_not_consistent_with_color_depth_bgr_order_case() -> PixelFormat {
    PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp16,
        depth: 16,
        big_endian: false,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        // red_depth is 9 - 5 = 4, for which red_max must be 15
        red_shift: 5,
        // green_depth is 11 - 9 = 2, for which green_max must be 3
        green_shift: 9,
        // blue_depth is 16 - 11 = 5, for which blue_max must be 31
        blue_shift: 11,
    }
}

#[rstest]
#[case::color_map(color_map_case())]
#[case::invalid_color_max_values(invalid_color_max_values_case())]
#[case::depth_greater_than_bits_per_pixel(depth_greater_than_bits_per_pixel_case())]
#[case::not_monotonic_color_shifts(not_monotonic_color_shifts_case())]
#[case::invalid_color_depth_in_rgb_order(invalid_color_depth_rgb_order_case())]
#[case::invalid_color_depth_in_bgr_order(invalid_color_depth_bgr_order_case())]
#[case::color_depth_less_then_red_shift_in_rgb_order(color_depth_less_then_red_shift_rgb_order_case())]
#[case::color_depth_less_then_blue_shift_in_bgr_order(color_depth_less_then_blue_shift_bgr_order_case())]
#[case::color_max_not_consistent_with_color_depth_in_rgb_order(
    color_max_not_consistent_with_color_depth_rgb_order_case()
)]
#[case::color_max_not_consistent_with_color_depth_in_bgr_order(
    color_max_not_consistent_with_color_depth_bgr_order_case()
)]
#[case::color_depths_sum_not_equal_to_pixel_depth(color_depths_sum_not_equal_to_pixel_depth_case())]
fn pixel_format_not_well_formed(#[case] test_pixel_format: PixelFormat) {
    let result = CheckedPixelFormat::new(test_pixel_format);
    assert!(result.is_err());
}

#[rstest]
#[case::rgb888le(PixelFormat::RGB888LE)]
#[case::rgb888be(CheckedPixelFormat::RGB888BE.into_raw())]
#[case::rgb555le(CheckedPixelFormat::RGB555BE.into_raw())]
fn assure_well_known_pixel_formats_presets_are_checked(#[case] pixel_format: PixelFormat) {
    let _ = CheckedPixelFormat::new(pixel_format).unwrap();
}
