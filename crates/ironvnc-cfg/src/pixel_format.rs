use anyhow::{Context as _, bail, ensure};
use ironvnc_core::{BitsPerPixel, PixelFormat};

pub fn parse_pixel_format(s: &str) -> anyhow::Result<PixelFormat> {
    const COLOR_ORDER_LENGTH: usize = 3;
    const COLOR_DEPTHS_LENGTH: usize = 3;

    let (color_order_str, s) = s
        .split_at_checked(COLOR_ORDER_LENGTH)
        .context("invalid color order format")?;

    let is_color_order_rgb = match color_order_str {
        str if str.eq_ignore_ascii_case("rgb") => true,
        str if str.eq_ignore_ascii_case("bgr") => false,
        _ => {
            bail!("unknown color order: {color_order_str} (expected `rgb` or `bgr`)");
        }
    };

    let (color_depths_str, endianness_str) = s
        .split_at_checked(COLOR_DEPTHS_LENGTH)
        .context("invalid number of color channels (must be 3)")?;

    let color_depths = color_depths_str
        .chars()
        .map(|c| Ok(u8::try_from(c.to_digit(10).context("invalid color depth value: {c}")?)?))
        .collect::<Result<Vec<_>, anyhow::Error>>()?;

    let (red_depth, green_depth, blue_depth) = if is_color_order_rgb {
        (color_depths[0], color_depths[1], color_depths[2])
    } else {
        (color_depths[2], color_depths[1], color_depths[0])
    };

    ensure!(
        (1..=8).contains(&red_depth) && (1..=8).contains(&green_depth) && (1..=8).contains(&blue_depth),
        "color depth must be within range [1; 8]"
    );

    let big_endian = match endianness_str {
        str if str.eq_ignore_ascii_case("be") => true,
        str if str.eq_ignore_ascii_case("le") => false,
        _ => bail!("unknown endianness: {endianness_str} (expected `be` or `le`)"),
    };

    let depth = red_depth + green_depth + blue_depth;
    #[expect(clippy::missing_panics_doc, reason = "doesn't panic since we have a check above")]
    let bits_per_pixel =
        BitsPerPixel::from_pixel_depth(depth).expect("3 <= red_depth + green_depth + blue_depth <= 24");

    let red_max = 2u16.pow(u32::from(red_depth)) - 1;
    let green_max = 2u16.pow(u32::from(green_depth)) - 1;
    let blue_max = 2u16.pow(u32::from(blue_depth)) - 1;

    let (red_shift, green_shift, blue_shift) = if is_color_order_rgb {
        (blue_depth + green_depth, blue_depth, 0)
    } else {
        (0, red_depth, red_depth + green_depth)
    };

    Ok(PixelFormat {
        bits_per_pixel,
        depth,
        big_endian,
        true_color: true,
        red_max,
        green_max,
        blue_max,
        red_shift,
        green_shift,
        blue_shift,
    })
}
