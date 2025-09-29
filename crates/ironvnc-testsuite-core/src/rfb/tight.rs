use ironvnc_core::PixelFormat;
use ironvnc_rfbext_pdu::encoding::{Tight, TightCompressionMethod, TightFilter};
use proptest::collection::vec;
use proptest::prelude::*;

pub(super) fn tight_encoding(width: usize, height: usize, pixel_format: PixelFormat) -> impl Strategy<Value = Vec<u8>> {
    let bytes_per_pixel = Tight::bytes_per_pixel(&pixel_format);
    prop_oneof![
        vec(prop::num::u8::ANY, bytes_per_pixel).prop_map(|data| (TightCompressionMethod::Fill, data)),
        (0..128usize)
            .prop_flat_map(|data_size| vec(prop::num::u8::ANY, data_size))
            .prop_map(|data| (TightCompressionMethod::Jpeg, data)),
        (0..128usize)
            .prop_flat_map(|data_size| vec(prop::num::u8::ANY, data_size))
            .prop_map(|data| (TightCompressionMethod::Png, data)),
        tight_basic_strategy(width, height, bytes_per_pixel).prop_map(|data| (TightCompressionMethod::Basic, data)),
    ]
    .prop_map(|(method, mut data)| {
        if method == TightCompressionMethod::Basic {
            data[0] |= u8::from(method);
            data
        } else {
            let mut out = vec![u8::from(method)];

            if method == TightCompressionMethod::Jpeg || method == TightCompressionMethod::Png {
                encode_size(data.len(), &mut out);
            }
            out.extend_from_slice(&data);
            out
        }
    })
}

fn tight_basic_strategy(width: usize, height: usize, bytes_per_pixel: usize) -> impl Strategy<Value = Vec<u8>> {
    (
        prop::bool::ANY,
        prop_oneof![
            tight_data(width * height * bytes_per_pixel).prop_map(|data| (TightFilter::Copy, data)),
            tight_palette_filter_strategy(width, height, bytes_per_pixel),
            tight_data(width * height * bytes_per_pixel).prop_map(|data| (TightFilter::Gradient, data)),
        ],
    )
        .prop_map(|(copy_without_filter_id_mask, (filter, filter_data))| {
            let mut out = if filter == TightFilter::Copy && copy_without_filter_id_mask {
                // If FILTER_ID_MASK isn't set then Copy is used by default.
                vec![0]
            } else {
                vec![Tight::FILTER_ID_MASK, u8::from(filter)]
            };

            out.extend_from_slice(&filter_data);
            out
        })
}

fn tight_palette_filter_strategy(
    width: usize,
    height: usize,
    bytes_per_pixel: usize,
) -> impl Strategy<Value = (TightFilter, Vec<u8>)> {
    (2..32usize)
        .prop_flat_map(move |palette_size| {
            (
                Just(palette_size),
                vec(prop::num::u8::ANY, palette_size * bytes_per_pixel),
            )
        })
        .prop_flat_map(move |(palette_size, palette)| {
            let mut out = vec![
                u8::try_from(palette_size - 1)
                    .expect("It's safe to unwrap because palette can't be more than 96 bytes"),
            ];
            out.extend_from_slice(&palette);

            let indexes_length = if palette_size == 2 {
                width.div_ceil(8) * height
            } else {
                width * height
            };

            (Just(out), tight_data(indexes_length))
                .prop_map(|(mut out, indexes)| {
                    out.extend_from_slice(&indexes);
                    out
                })
                .prop_map(|out| (TightFilter::Palette, out))
        })
}

fn encode_size(size: usize, buf: &mut Vec<u8>) {
    let b = u8::try_from(size & 0x7F).expect("can't panic since we get u8 after masking");
    if size < 0x80 {
        buf.push(b);
    } else {
        buf.push(b | 0x80);

        let b = u8::try_from((size >> 7) & 0x7F).expect("can't panic since we get u8 after masking");

        if size < 0x4000 {
            buf.push(b)
        } else {
            buf.push(b | 0x80);

            let b = u8::try_from((size >> 14) & 0xFF).expect("can't panic since we get u8 after masking");
            buf.push(b)
        }
    }
}

fn tight_data(data_size: usize) -> impl Strategy<Value = Vec<u8>> {
    if data_size < Tight::MIN_COMPRESSED_SIZE {
        vec(prop::num::u8::ANY, data_size).boxed()
    } else {
        (0..128usize)
            .prop_flat_map(|data_size| {
                vec(prop::num::u8::ANY, data_size).prop_map(|compressed_data| {
                    let mut data = Vec::new();
                    encode_size(compressed_data.len(), &mut data);
                    data.extend_from_slice(&compressed_data);
                    data
                })
            })
            .boxed()
    }
}
