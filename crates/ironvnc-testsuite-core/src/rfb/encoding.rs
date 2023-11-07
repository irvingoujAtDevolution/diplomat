use ironvnc_pdu::encoding::{EncodingId, OwnedRectangle};
use ironvnc_pdu::pixel_format::PixelFormat;
use ironvnc_pdu::screen::Screen;
use ironvnc_pdu::vec::VncVec;
use ironvnc_pdu::Pdu;
use proptest::collection::vec;
use proptest::prelude::{any, prop};
use proptest::strategy::{BoxedStrategy, Just, Strategy};
use proptest::{prop_compose, prop_oneof};

use crate::AnyEncoding;

pub fn encoding_id() -> impl Strategy<Value = EncodingId> {
    prop_oneof![
        Just(EncodingId::RAW),
        Just(EncodingId::ZLIB),
        Just(EncodingId::CURSOR),
        Just(EncodingId::ARD_MVS),
        Just(EncodingId::ARD_DISPLAY_INFO_ID),
        Just(EncodingId::ARD_DISPLAY_INFO_ID_2),
        Just(EncodingId::ARD_CURSOR_IMAGE_ALPHA),
        Just(EncodingId::ARD_CURSOR_POSITION),
        Just(EncodingId::EXTENDED_DESKTOP_SIZE),
    ]
    .no_shrink()
}

// Generates valid encoding data. The term "valid" in this context means valid for decoding/encoding.
pub fn encoding_data(
    width: u16,
    height: u16,
    bytes_per_pixel: usize,
    encoding_id: EncodingId,
) -> BoxedStrategy<VncVec> {
    (1..128_usize)
        .prop_flat_map(move |len| match encoding_id {
            EncodingId::RAW => vec(any::<u8>(), usize::from(width) * usize::from(height) * bytes_per_pixel)
                .prop_map(VncVec::from)
                .no_shrink()
                .boxed(),
            EncodingId::ZLIB => vec(any::<u8>(), len).prop_map_into().no_shrink().boxed(),
            EncodingId::CURSOR => {
                let width = usize::from(width);
                let height = usize::from(height);

                let pixels_size = width * height * bytes_per_pixel;
                let bitmask_size = ((width + 7) / 8) * height;

                let cursor_size = pixels_size + bitmask_size;

                vec(any::<u8>(), cursor_size).prop_map_into().boxed()
            }
            EncodingId::ARD_MVS => vec(any::<u8>(), len).prop_map_into().no_shrink().boxed(),
            EncodingId::ARD_DISPLAY_INFO_ID => {
                let displays_count = u16::try_from(len).unwrap(); // the len max is 2048 so we don't panic here
                any::<u32>()
                    .prop_flat_map(move |version| {
                        let mut header: Vec<u8> = Vec::new();
                        header.extend_from_slice(&width.to_be_bytes());
                        header.extend_from_slice(&height.to_be_bytes());
                        header.extend_from_slice(&version.to_be_bytes());
                        header.extend_from_slice(&displays_count.to_be_bytes());
                        Just(header)
                    })
                    .prop_flat_map(move |header| {
                        (
                            Just(header),
                            vec(any::<u8>(), (4 + PixelFormat::SIZE) * usize::from(displays_count)),
                        )
                    })
                    .prop_flat_map(move |(header, displays)| Just([header, displays].concat()))
                    .prop_map_into()
                    .no_shrink()
                    .boxed()
            }
            EncodingId::ARD_DISPLAY_INFO_ID_2 => vec(any::<u8>(), len).prop_map(VncVec::from).no_shrink().boxed(),
            EncodingId::ARD_CURSOR_IMAGE_ALPHA => {
                let cursor_length = u32::try_from(len).unwrap();
                any::<u32>()
                    .prop_flat_map(move |cursor_id| {
                        let mut header: Vec<u8> = Vec::new();
                        header.extend_from_slice(&cursor_id.to_be_bytes());
                        header.extend_from_slice(&cursor_length.to_be_bytes());
                        Just(header)
                    })
                    .prop_flat_map(move |header| (Just(header), vec(any::<u8>(), len)))
                    .prop_flat_map(move |(header, cursor)| Just([header, cursor].concat()))
                    .prop_map_into()
                    .no_shrink()
                    .boxed()
            }
            EncodingId::ARD_CURSOR_POSITION => Just(VncVec::from(Vec::new())).no_shrink().boxed(),
            EncodingId::EXTENDED_DESKTOP_SIZE => {
                (0..5u8).prop_flat_map(|screens_count|
                (
                    Just(vec![screens_count]),
                    vec(any::<u8>(), 3 /* padding */ + Screen::FIXED_PART_SIZE * usize::try_from(screens_count).expect("Length is within 1..128 range. We shouldn't panic here")),
                ))
                    .prop_flat_map(|(screens_count, body)| Just([screens_count, body].concat()))
                    .prop_map_into()
                    .no_shrink()
                    .boxed()
            }
            _ => unreachable!(), // EncodingType is always known
        })
        .boxed()
}

prop_compose! {
    pub fn rectangle(pixel_format: PixelFormat)
        (
            // big width and height values will cause high memory usage and time consuming values generation
            width in (1..128_u16),
            height in (1..128_u16),
            encoding_id in encoding_id(),
        )
        (
            encoding_id in Just(encoding_id),
            encoding_data in encoding_data(width, height, usize::from(pixel_format.bits_per_pixel.bytes_per_pixel()), encoding_id),
            x_position in prop::num::u16::ANY,
            y_position in prop::num::u16::ANY,
            width in Just(width),
            height in Just(height),
        ) -> OwnedRectangle<AnyEncoding> {
            OwnedRectangle {
                x_position,
                y_position,
                width,
                height,
                encoding_type: AnyEncoding::try_from(encoding_id).unwrap(),
                encoding_data,
            }
        }
}
