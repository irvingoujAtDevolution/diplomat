use core::str::FromStr;

use anyhow::anyhow;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ColorOrder {
    Rgb,
    Bgr,
}

#[derive(Debug, Clone)]
pub struct PixelFormatArg {
    pub red_depth: u8,
    pub green_depth: u8,
    pub blue_depth: u8,
    pub big_endian: bool,
    pub color_order: ColorOrder,
}

impl FromStr for PixelFormatArg {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        const COLOR_ORDER_LENGTH: usize = 3;
        const COLOR_DEPTHS_LENGTH: usize = 3;

        let (color_order_str, s) = s.split_at(COLOR_ORDER_LENGTH);
        let (color_depths_str, endianness_str) = s.split_at(COLOR_DEPTHS_LENGTH);

        let color_order = match color_order_str {
            str if str.eq_ignore_ascii_case("rgb") => ColorOrder::Rgb,
            str if str.eq_ignore_ascii_case("bgr") => ColorOrder::Bgr,
            _ => {
                return Err(anyhow!(
                    "unknown color order: {color_order_str} (expected `rgb` or `bgr`)"
                ));
            }
        };

        let color_depths = color_depths_str
            .chars()
            .map(|c| {
                Ok(u8::try_from(
                    c.to_digit(10).ok_or(anyhow!("invalid color depth value: {c}"))?,
                )?)
            })
            .collect::<Result<Vec<_>, anyhow::Error>>()?;

        if color_depths.len() != 3 {
            return Err(anyhow!(
                "invalid number of color channels: {} (expected 3)",
                color_depths.len()
            ));
        }

        let (red_depth, green_depth, blue_depth) = match color_order {
            ColorOrder::Rgb => (color_depths[0], color_depths[1], color_depths[2]),
            ColorOrder::Bgr => (color_depths[2], color_depths[1], color_depths[0]),
        };

        if !(1..=8).contains(&red_depth) || !(1..=8).contains(&green_depth) || !(1..=8).contains(&blue_depth) {
            return Err(anyhow!("color depth must be within range [1; 8]"));
        }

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
