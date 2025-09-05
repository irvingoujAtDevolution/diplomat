use core::str::FromStr;
use std::num::NonZeroU8;

use anyhow::{Context, anyhow};
use ironvnc_core::{BitsPerPixel, PixelFormat};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ColorOrder {
    Rgb,
    Bgr,
}

#[derive(Debug, Clone)]
pub struct PixelFormatArg {
    // INVARIANT: `red_depth <= 8`
    pub red_depth: NonZeroU8,
    // INVARIANT: `green_depth <= 8`
    pub green_depth: NonZeroU8,
    // INVARIANT: `blue_depth <= 8`
    pub blue_depth: NonZeroU8,
    pub big_endian: bool,
    pub color_order: ColorOrder,
}

impl FromStr for PixelFormatArg {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        const COLOR_ORDER_LENGTH: usize = 3;
        const COLOR_DEPTHS_LENGTH: usize = 3;

        let (color_order_str, s) = s
            .split_at_checked(COLOR_ORDER_LENGTH)
            .context("invalid color order format")?;

        let color_order = match color_order_str {
            str if str.eq_ignore_ascii_case("rgb") => ColorOrder::Rgb,
            str if str.eq_ignore_ascii_case("bgr") => ColorOrder::Bgr,
            _ => {
                return Err(anyhow!(
                    "unknown color order: {color_order_str} (expected `rgb` or `bgr`)"
                ));
            }
        };

        let (color_depths_str, endianness_str) = s
            .split_at_checked(COLOR_DEPTHS_LENGTH)
            .context("invalid number of color channels (must be 3)")?;

        let color_depths = color_depths_str
            .chars()
            .map(|c| Ok(u8::try_from(c.to_digit(10).context("invalid color depth value: {c}")?)?))
            .collect::<Result<Vec<_>, anyhow::Error>>()?;

        let (red_depth, green_depth, blue_depth) = match color_order {
            ColorOrder::Rgb => (color_depths[0], color_depths[1], color_depths[2]),
            ColorOrder::Bgr => (color_depths[2], color_depths[1], color_depths[0]),
        };

        // Ensure the invariants on `red_depth`,`green_depth` and `blue_depth` are respected.
        if !(1..=8).contains(&red_depth) || !(1..=8).contains(&green_depth) || !(1..=8).contains(&blue_depth) {
            return Err(anyhow!("color depth must be within range [1; 8]"));
        }

        let red_depth = NonZeroU8::new(red_depth).expect("Per invariant: red_depth != 0");
        let green_depth = NonZeroU8::new(green_depth).expect("Per invariant: green_depth != 0");
        let blue_depth = NonZeroU8::new(blue_depth).expect("Per invariant: blue_depth != 0");

        let big_endian = match endianness_str {
            str if str.eq_ignore_ascii_case("be") => true,
            str if str.eq_ignore_ascii_case("le") => false,
            _ => return Err(anyhow!("unknown endianness: {endianness_str} (expected `be` or `le`)")),
        };

        Ok(Self {
            red_depth,
            green_depth,
            blue_depth,
            big_endian,
            color_order,
        })
    }
}

impl From<PixelFormatArg> for PixelFormat {
    fn from(arg: PixelFormatArg) -> Self {
        let red_depth = arg.red_depth.get();
        let green_depth = arg.green_depth.get();
        let blue_depth = arg.blue_depth.get();

        let depth = red_depth + green_depth + blue_depth;
        let bits_per_pixel = BitsPerPixel::from_pixel_depth(depth)
            .expect("per invariants: 3 <= red_depth + green_depth + blue_depth <= 24");

        let red_max = 2u16.pow(u32::from(red_depth)) - 1;
        let green_max = 2u16.pow(u32::from(green_depth)) - 1;
        let blue_max = 2u16.pow(u32::from(blue_depth)) - 1;

        let (red_shift, green_shift, blue_shift) = match arg.color_order {
            ColorOrder::Rgb => (blue_depth + green_depth, blue_depth, 0),
            ColorOrder::Bgr => (0, red_depth, red_depth + green_depth),
        };

        PixelFormat {
            bits_per_pixel,
            depth,
            big_endian: arg.big_endian,
            true_color: true,
            red_max,
            green_max,
            blue_max,
            red_shift,
            green_shift,
            blue_shift,
        }
    }
}
