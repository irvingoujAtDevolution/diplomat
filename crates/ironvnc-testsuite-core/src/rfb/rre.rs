use ironvnc_core::PixelFormat;
use proptest::collection::vec;
use proptest::prelude::*;

pub(super) fn rre_encoding(width: u16, height: u16, pixel_format: PixelFormat) -> impl Strategy<Value = Vec<u8>> {
    let bytes_per_pixel = usize::from(pixel_format.bits_per_pixel.bytes_per_pixel());

    (0..8u32)
        .prop_flat_map(move |subrects| {
            (
                rre_header(subrects, bytes_per_pixel),
                rre_subrects(subrects, width, height, bytes_per_pixel),
            )
        })
        .prop_map(|(header, subrects)| [header.as_slice(), subrects.as_slice()].concat())
}

fn rre_header(subrects: u32, bytes_per_pixel: usize) -> impl Strategy<Value = Vec<u8>> {
    vec(prop::num::u8::ANY, bytes_per_pixel).prop_map(move |pixel| {
        let mut out = Vec::new();
        out.extend_from_slice(&subrects.to_be_bytes());
        out.extend_from_slice(&pixel);
        out
    })
}

fn rre_subrects(subrects: u32, width: u16, height: u16, bytes_per_pixel: usize) -> impl Strategy<Value = Vec<u8>> {
    let mut out = Just(Vec::new()).boxed();

    for _ in 0..subrects {
        out = (out, vec(prop::num::u8::ANY, bytes_per_pixel), 0..width, 0..height)
            .prop_flat_map(move |(out, pixel, x, y)| {
                (Just(out), Just(pixel), Just(x), Just(y), 1..=width - x, 1..=height - y)
            })
            .prop_map(move |(mut out, pixel, x, y, width, height)| {
                out.extend_from_slice(&pixel);
                out.extend_from_slice(&x.to_be_bytes());
                out.extend_from_slice(&y.to_be_bytes());
                out.extend_from_slice(&width.to_be_bytes());
                out.extend_from_slice(&height.to_be_bytes());
                out
            })
            .boxed()
    }

    out
}

pub(super) fn corre_encoding(width: u16, height: u16, pixel_format: PixelFormat) -> impl Strategy<Value = Vec<u8>> {
    let bytes_per_pixel = usize::from(pixel_format.bits_per_pixel.bytes_per_pixel());

    (0..8u32)
        .prop_flat_map(move |subrects| {
            (
                rre_header(subrects, bytes_per_pixel),
                corre_subrects(subrects, width, height, bytes_per_pixel),
            )
        })
        .prop_map(|(header, subrects)| [header.as_slice(), subrects.as_slice()].concat())
}

fn corre_subrects(subrects: u32, width: u16, height: u16, bytes_per_pixel: usize) -> impl Strategy<Value = Vec<u8>> {
    let mut out = Just(Vec::new()).boxed();

    let clamp = |x: u16| u8::try_from(x.clamp(0, u16::from(u8::MAX))).expect("x <= u8::MAX");

    for _ in 0..subrects {
        out = (
            out,
            vec(prop::num::u8::ANY, bytes_per_pixel),
            0..clamp(width),
            0..clamp(height),
        )
            .prop_flat_map(move |(out, pixel, x, y)| {
                (
                    Just(out),
                    Just(pixel),
                    Just(x),
                    Just(y),
                    1..=clamp(width - u16::from(x)),
                    1..=clamp(height - u16::from(y)),
                )
            })
            .prop_map(move |(mut out, pixel, x, y, width, height)| {
                out.extend_from_slice(&pixel);
                out.extend_from_slice(&x.to_be_bytes());
                out.extend_from_slice(&y.to_be_bytes());
                out.extend_from_slice(&width.to_be_bytes());
                out.extend_from_slice(&height.to_be_bytes());
                out
            })
            .boxed()
    }

    out
}
