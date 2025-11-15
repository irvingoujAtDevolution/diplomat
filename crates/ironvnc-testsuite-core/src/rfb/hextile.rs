use ironvnc_rfbext_pdu::encoding::{HEXTILE_TILE_SIZE, HextileTileType};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::prop_oneof;

fn hextile_raw_strategy(width: u8, height: u8, bytes_per_pixel: usize) -> impl Strategy<Value = Vec<u8>> {
    vec(any::<u8>(), usize::from(width) * usize::from(height) * bytes_per_pixel)
}

fn hextile_tile_strategy(
    encoding_type: HextileTileType,
    width: u8,
    height: u8,
    bytes_per_pixel: usize,
) -> impl Strategy<Value = Vec<u8>> {
    let extend_strategy_with_random_pixels =
        move |bytes: BoxedStrategy<Vec<u8>>, pixels_count: usize| -> BoxedStrategy<Vec<u8>> {
            (bytes, vec(prop::num::u8::ANY, pixels_count * bytes_per_pixel))
                .prop_map(move |(bytes, background_pixel)| [bytes.as_slice(), background_pixel.as_slice()].concat())
                .boxed()
        };

    let mut bytes = Just(Vec::new()).boxed();
    if encoding_type.contains(HextileTileType::BACKGROUND_SPECIFIED) {
        bytes = extend_strategy_with_random_pixels(bytes, 1);
    }

    if encoding_type.contains(HextileTileType::FOREGROUND_SPECIFIED) {
        bytes = extend_strategy_with_random_pixels(bytes, 1);
    }

    if encoding_type.contains(HextileTileType::ANY_SUBRECTS) {
        let (subrects_count, subrects) = hextile_subrects_strategy(width, height);

        bytes = bytes
            .prop_map(move |mut bytes| {
                bytes.push(subrects_count);
                bytes
            })
            .boxed();

        if encoding_type.contains(HextileTileType::SUBRECTS_COLOURED) {
            bytes = extend_strategy_with_random_pixels(bytes, usize::from(subrects_count));
        }

        bytes = (bytes, subrects)
            .prop_map(|(bytes, subrects)| [bytes.as_slice(), subrects.as_slice()].concat())
            .boxed();
    }

    bytes
}

fn hextile_subrects_strategy(width: u8, height: u8) -> (u8, BoxedStrategy<Vec<u8>>) {
    const HEXTILE_SUBTILE_WIDTH: u8 = 8;
    const HEXTILE_SUBTILE_HEIGHT: u8 = 8;

    let mut subrects = Just(Vec::new()).boxed();
    let mut subrects_count = 0;

    let mut x_subrect = 0;
    let mut y_subrect = 0;

    while x_subrect < width && y_subrect < height {
        let subrect_width = u8::min(HEXTILE_SUBTILE_WIDTH, width - x_subrect);
        let subrect_height = u8::min(HEXTILE_SUBTILE_HEIGHT, height - y_subrect);

        subrects = subrects
            .prop_map(move |subrects| {
                // Make sure that these take less than 128 otherwise a pair can't be lossless encoded in a single u8
                debug_assert!(x_subrect < 0x7F);
                debug_assert!(y_subrect < 0x7F);

                let position = x_subrect | (y_subrect << 4);
                let dimensions = width | (height << 4);

                let subrect = [position, dimensions];

                [subrects.as_slice(), &subrect[..]].concat()
            })
            .boxed();

        subrects_count += 1;

        x_subrect += subrect_width;
        if x_subrect >= width {
            y_subrect += subrect_height;

            if y_subrect < height {
                x_subrect = 0;
            }
        }
    }

    (subrects_count, subrects)
}

fn hextile_encoding_type_strategy() -> impl Strategy<Value = HextileTileType> {
    prop_oneof![
        Just(HextileTileType::RAW),
        proptest::bits::u8::between(1, 4).prop_map(HextileTileType::from_bits_retain)
    ]
}

pub(crate) fn hextile_encoding_data_strategy(
    width: usize,
    height: usize,
    bytes_per_pixel: usize,
) -> impl Strategy<Value = Vec<u8>> {
    let mut x_tile = 0;
    let mut y_tile = 0;

    let mut out = Just(Vec::new()).boxed();

    while x_tile < width && y_tile < height {
        let tile_width = u8::try_from(usize::min(HEXTILE_TILE_SIZE, width - x_tile))
            .expect("tile_width can't be more than 8 (HEXTILE_TILE_SIZE)");
        let tile_height = u8::try_from(usize::min(HEXTILE_TILE_SIZE, height - y_tile))
            .expect("tile_height can't be more than 8 (HEXTILE_TILE_SIZE)");

        out = (out, hextile_encoding_type_strategy())
            .prop_flat_map(move |(mut bytes, encoding_type)| {
                bytes.push(encoding_type.bits());

                if encoding_type.contains(HextileTileType::RAW) {
                    hextile_raw_strategy(tile_width, tile_height, bytes_per_pixel).boxed()
                } else {
                    hextile_tile_strategy(encoding_type, tile_width, tile_height, bytes_per_pixel).boxed()
                }
                .prop_map(move |tile_data| [bytes.as_slice(), tile_data.as_slice()].concat())
            })
            .boxed();

        x_tile += usize::from(tile_width);
        if x_tile >= width {
            y_tile += usize::from(tile_height);

            if y_tile < height {
                x_tile = 0;
            }
        }
    }

    out
}
