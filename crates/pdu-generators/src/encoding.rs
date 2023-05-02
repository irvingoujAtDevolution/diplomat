use ironvnc_pdu::encoding::{Encoding, EncodingType, Rectangle};
use ironvnc_pdu::pixel_format::PixelFormat;
use ironvnc_pdu::vec::VncVec;
use proptest::collection::vec;
use proptest::prelude::{any, prop};
use proptest::strategy::{Just, Strategy};
use proptest::{prop_compose, prop_oneof};

pub fn encoding_type() -> impl Strategy<Value = EncodingType> {
    prop_oneof![Just(EncodingType::Raw), Just(EncodingType::Zlib),].no_shrink()
}

// Generates valid encoding data. The term "valid" in this context means valid for decoding/encoding.
pub fn encoding_data(
    width: usize,
    height: usize,
    bytes_per_pixel: usize,
    encoding_type: EncodingType,
) -> impl Strategy<Value = VncVec> {
    (1..2048_usize).prop_flat_map(move |len| match encoding_type {
        EncodingType::Raw => vec(any::<u8>(), width * height * bytes_per_pixel)
            .prop_map(VncVec::from)
            .no_shrink(),
        EncodingType::Zlib => vec(any::<u8>(), len).prop_map(VncVec::from).no_shrink(),
    })
}

prop_compose! {
    pub fn encoding(width: usize, height: usize, bytes_per_pixel: usize)
        (encoding_type in encoding_type())
        (
            encoding_type in Just(encoding_type),
            encoding_data in encoding_data(width, height, bytes_per_pixel, encoding_type),
        ) -> Encoding<'static> {
        Encoding {
            encoding_type,
            encoding_data,
        }
    }
}

prop_compose! {
    pub fn rectangle(pixel_format: PixelFormat)
        (
            // big width and height values will cause high memory usage and time consuming values generation
            width in (1..128_u16),
            height in (1..128_u16),
        )
        (
            encoding in encoding(usize::from(width), usize::from(height), usize::from(pixel_format.bits_per_pixel.bytes_per_pixel())),
            x_position in prop::num::u16::ANY,
            y_position in prop::num::u16::ANY,
            width in Just(width),
            height in Just(height),
        ) -> Rectangle<'static> {
            Rectangle {
                x_position,
                y_position,
                width,
                height,
                encoding,
            }
        }
}
