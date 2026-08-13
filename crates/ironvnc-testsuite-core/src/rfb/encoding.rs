use core::mem::size_of_val;

use ironvnc_core::{Encode as _, EncodingId, FindLength as _, OwnedRectangle, PixelFormat, RectangleHeader, VncVec};
use ironvnc_rfbext_pdu::screen::Screen;
use proptest::collection::vec;
use proptest::prelude::{any, prop};
use proptest::prop_oneof;
use proptest::strategy::{BoxedStrategy, Just, Strategy};

use crate::rfb::hextile::hextile_encoding_data_strategy;
use crate::rfb::rre::{corre_encoding, rre_encoding};
use crate::rfb::tight::tight_encoding;
use crate::vmrc::{
    vmrc_cache_update, vmrc_cursor_state, vmrc_cursor_update, vmrc_key_repeat_info, vmrc_led_state, vmrc_stamp_update,
};

pub fn encoding_id() -> impl Strategy<Value = EncodingId> {
    prop_oneof![
        Just(EncodingId::RAW),
        Just(EncodingId::ZLIB),
        Just(EncodingId::HEXTILE),
        Just(EncodingId::TIGHT),
        Just(EncodingId::TIGHT_PNG),
        Just(EncodingId::CURSOR),
        Just(EncodingId::ZRLE),
        Just(EncodingId::RRE),
        Just(EncodingId::CO_RRE),
        Just(EncodingId::ZLIB_HALFTONE),
        Just(EncodingId::ZLIB_16GRAY),
        Just(EncodingId::ZLIB_THOUSANDS),
        Just(EncodingId::ARD_MVS),
        Just(EncodingId::ARD_DISPLAY_INFO),
        Just(EncodingId::ARD_DISPLAY_INFO_2),
        Just(EncodingId::ARD_CURSOR_IMAGE_ALPHA),
        Just(EncodingId::ARD_CURSOR_POSITION),
        Just(EncodingId::EXTENDED_DESKTOP_SIZE),
        Just(EncodingId::DESKTOP_SIZE),
        Just(EncodingId::COPY_RECT),
        Just(EncodingId::DESKTOP_NAME),
        Just(EncodingId::LAST_RECT),
        Just(EncodingId::JPEG_QUALITY_LEVEL_0),
        Just(EncodingId::JPEG_QUALITY_LEVEL_1),
        Just(EncodingId::JPEG_QUALITY_LEVEL_2),
        Just(EncodingId::JPEG_QUALITY_LEVEL_3),
        Just(EncodingId::JPEG_QUALITY_LEVEL_4),
        Just(EncodingId::JPEG_QUALITY_LEVEL_5),
        Just(EncodingId::JPEG_QUALITY_LEVEL_6),
        Just(EncodingId::JPEG_QUALITY_LEVEL_7),
        Just(EncodingId::JPEG_QUALITY_LEVEL_8),
        Just(EncodingId::JPEG_QUALITY_LEVEL_9),
        Just(EncodingId::COMPRESSION_LEVEL_6),
        Just(EncodingId::VMWARE_UPDATE_CACHE),
        Just(EncodingId::VMWARE_FRAME_STAMP),
        Just(EncodingId::VMWARE_KEY_REPEAT),
        Just(EncodingId::VMWARE_CURSOR_POSITION),
        Just(EncodingId::VMWARE_LED_STATE),
        Just(EncodingId::VMWARE_CURSOR),
        Just(EncodingId::VMWARE_CURSOR_STATE),
        Just(EncodingId::ARD_AVC),
    ]
    .no_shrink()
}

// Generates valid encoding data. The term "valid" in this context means valid for decoding/encoding.
#[expect(clippy::missing_panics_doc, reason = "panics are justified and never happen")]
pub fn encoding_data(
    width: u16,
    height: u16,
    pixel_format: PixelFormat,
    encoding_id: EncodingId,
) -> BoxedStrategy<VncVec> {
    let bytes_per_pixel = usize::from(pixel_format.bytes_per_pixel());

    (1..32u16)
        .prop_flat_map(move |len| match encoding_id {
            EncodingId::RAW => vec(any::<u8>(), usize::from(width) * usize::from(height) * bytes_per_pixel)
                .prop_map(VncVec::from)
                .no_shrink()
                .boxed(),
            EncodingId::ZLIB => vec(any::<u8>(), usize::from(len))
                .prop_map(move |payload| [u32::from(len).to_be_bytes().as_slice(), payload.as_slice()].concat())
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::HEXTILE => {
                hextile_encoding_data_strategy(usize::from(width), usize::from(height), bytes_per_pixel)
                    .prop_map_into()
                    .no_shrink()
                    .boxed()
            }
            EncodingId::TIGHT => tight_encoding(usize::from(width), usize::from(height), pixel_format)
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::TIGHT_PNG => tight_encoding(usize::from(width), usize::from(height), pixel_format)
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::ZRLE => vec(any::<u8>(), usize::from(len))
                .prop_map(move |payload| [(u32::from(len)).to_be_bytes().as_slice(), payload.as_slice()].concat())
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::RRE => rre_encoding(width, height, pixel_format)
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::CO_RRE => corre_encoding(width, height, pixel_format)
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::CURSOR => {
                let width = usize::from(width);
                let height = usize::from(height);

                let pixels_size = width * height * bytes_per_pixel;
                let bitmask_size = width.div_ceil(8) * height;

                let cursor_size = pixels_size + bitmask_size;

                vec(any::<u8>(), cursor_size).prop_map_into().no_shrink().boxed()
            }
            EncodingId::ZLIB_HALFTONE => vec(any::<u8>(), usize::from(len))
                .prop_map(move |payload| [(u32::from(len)).to_be_bytes().as_slice(), payload.as_slice()].concat())
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::ZLIB_16GRAY => vec(any::<u8>(), usize::from(len))
                .prop_map(move |payload| [(u32::from(len)).to_be_bytes().as_slice(), payload.as_slice()].concat())
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::ZLIB_THOUSANDS => vec(any::<u8>(), usize::from(len))
                .prop_map(move |payload| [(u32::from(len)).to_be_bytes().as_slice(), payload.as_slice()].concat())
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::ARD_MVS => vec(any::<u8>(), usize::from(len))
                .prop_map(move |payload| [(u32::from(len)).to_be_bytes().as_slice(), payload.as_slice()].concat())
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::ARD_DISPLAY_INFO => {
                let n_displays = len;
                any::<u32>()
                    .prop_flat_map(move |version| {
                        let mut header: Vec<u8> = Vec::new();
                        header.extend_from_slice(&width.to_be_bytes());
                        header.extend_from_slice(&height.to_be_bytes());
                        header.extend_from_slice(&version.to_be_bytes());
                        header.extend_from_slice(&n_displays.to_be_bytes());
                        Just(header)
                    })
                    .prop_flat_map(move |header| {
                        (
                            Just(header),
                            vec(any::<u8>(), (4 + PixelFormat::SIZE) * usize::from(n_displays)),
                        )
                    })
                    .prop_map(move |(header, displays)| [header, displays].concat())
                    .prop_map_into()
                    .no_shrink()
                    .boxed()
            }
            EncodingId::ARD_DISPLAY_INFO_2 => vec(any::<u8>(), usize::from(len))
                .prop_map(move |payload| [len.to_be_bytes().as_slice(), payload.as_slice()].concat())
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::ARD_CURSOR_IMAGE_ALPHA => {
                let cursor_length = u32::from(len);
                any::<u32>()
                    .prop_flat_map(move |cursor_id| {
                        let mut header: Vec<u8> = Vec::new();
                        header.extend_from_slice(&cursor_id.to_be_bytes());
                        header.extend_from_slice(&cursor_length.to_be_bytes());
                        Just(header)
                    })
                    .prop_flat_map(move |header| (Just(header), vec(any::<u8>(), usize::from(len))))
                    .prop_map(move |(header, cursor)| [header, cursor].concat())
                    .prop_map_into()
                    .no_shrink()
                    .boxed()
            }
            EncodingId::ARD_CURSOR_POSITION => Just(VncVec::from(Vec::new())).boxed(),
            EncodingId::EXTENDED_DESKTOP_SIZE => {
                (0..5u8)
                    .prop_flat_map(|screens_count| {
                        (
                            Just(vec![screens_count]),
                            vec(
                                any::<u8>(),
                                3 /* padding */ + Screen::FIXED_PART_SIZE * usize::from(screens_count),
                            ),
                        )
                    })
                    .prop_map(|(screens_count, body)| [screens_count, body].concat())
                    .prop_map_into()
                    .no_shrink()
                    .boxed()
            }
            EncodingId::DESKTOP_SIZE => Just(VncVec::from(Vec::new())).boxed(),
            EncodingId::COPY_RECT => any::<(u16, u16)>()
                .prop_flat_map(|(src_x, src_y)| {
                    let mut data = Vec::with_capacity(size_of_val(&src_x) + size_of_val(&src_y));
                    data.extend_from_slice(&src_x.to_be_bytes());
                    data.extend_from_slice(&src_y.to_be_bytes());
                    Just(data)
                })
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::DESKTOP_NAME => vec(any::<u8>(), usize::from(len))
                .prop_flat_map(move |name| {
                    let mut data: Vec<u8> = Vec::with_capacity(size_of::<u32>() + name.len());
                    let name_length = u32::try_from(name.len()).expect("can't panic since name.len() is less 32");
                    data.extend_from_slice(&name_length.to_be_bytes());
                    data.extend_from_slice(&name);
                    Just(data)
                })
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::LAST_RECT => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::JPEG_QUALITY_LEVEL_0 => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::JPEG_QUALITY_LEVEL_1 => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::JPEG_QUALITY_LEVEL_2 => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::JPEG_QUALITY_LEVEL_3 => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::JPEG_QUALITY_LEVEL_4 => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::JPEG_QUALITY_LEVEL_5 => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::JPEG_QUALITY_LEVEL_6 => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::JPEG_QUALITY_LEVEL_7 => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::JPEG_QUALITY_LEVEL_8 => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::JPEG_QUALITY_LEVEL_9 => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::COMPRESSION_LEVEL_6 => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::VMWARE_UPDATE_CACHE => vmrc_cache_update()
                .prop_map(|cache_update| {
                    cache_update
                        .encode_vec()
                        .expect("shouldn't fail with a valid structure")
                })
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::VMWARE_FRAME_STAMP => vmrc_stamp_update()
                .prop_map(|stamp_update| {
                    stamp_update
                        .encode_vec()
                        .expect("shouldn't fail with a valid structure")
                })
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::VMWARE_KEY_REPEAT => vmrc_key_repeat_info()
                .prop_map(|key_repeat_info| {
                    key_repeat_info
                        .encode_vec()
                        .expect("shouldn't fail with a valid structure")
                })
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::VMWARE_CURSOR_POSITION => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::VMWARE_LED_STATE => vmrc_led_state()
                .prop_map(|led_state| led_state.encode_vec().expect("shouldn't fail with a valid structure"))
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::VMWARE_CURSOR => vmrc_cursor_update(width, height, pixel_format)
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::VMWARE_SERVER_CAPS => Just(Vec::new()).prop_map_into().no_shrink().boxed(),
            EncodingId::VMWARE_CURSOR_STATE => vmrc_cursor_state()
                .prop_map(|cursor_state| {
                    cursor_state
                        .encode_vec()
                        .expect("shouldn't fail with a valid structure")
                })
                .prop_map_into()
                .no_shrink()
                .boxed(),
            EncodingId::ARD_AVC => vec(any::<u8>(), usize::from(len))
                .prop_map(move |payload| [len.to_be_bytes().as_slice(), payload.as_slice()].concat())
                .prop_map_into()
                .no_shrink()
                .boxed(),
            _ => unreachable!(), // EncodingType is always known
        })
        .boxed()
}

pub(super) fn rectangle_header() -> impl Strategy<Value = RectangleHeader> {
    (
        // Big width and height values will cause high memory usage and time consuming generation of `Rectangle`s
        1..32u16,
        1..32u16,
        encoding_id(),
        prop::num::u16::ANY,
        prop::num::u16::ANY,
    )
        .prop_map(
            |(width, height, encoding_type, x_position, y_position)| RectangleHeader {
                x_position,
                y_position,
                width,
                height,
                encoding_type,
            },
        )
}

pub fn rectangle(pixel_format: PixelFormat) -> impl Strategy<Value = OwnedRectangle> {
    rectangle_header()
        .prop_flat_map(move |header| {
            (
                encoding_data(header.width, header.height, pixel_format, header.encoding_type),
                Just(header),
            )
        })
        .prop_map(|(encoding_data, header)| OwnedRectangle { header, encoding_data })
}
