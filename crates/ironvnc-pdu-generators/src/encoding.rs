use ironard_pdu::{EncodingSetArd, EncodingTypeArd};
use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::encoding::{
    Context, Encoding, EncodingSet, EncodingSetRfc6143, EncodingType, EncodingTypeRfc6143, Rectangle,
};
use ironvnc_pdu::pixel_format::PixelFormat;
use ironvnc_pdu::vec::VncVec;
use ironvnc_pdu::{Error, ErrorContext};
use proptest::collection::vec;
use proptest::prelude::{any, prop};
use proptest::strategy::{BoxedStrategy, Just, Strategy};
use proptest::{prop_compose, prop_oneof};

pub fn encoding_type() -> impl Strategy<Value = EncodingType> {
    prop_oneof![
        Just(EncodingType::RAW),
        Just(EncodingType::ZLIB),
        Just(EncodingType::CURSOR),
        Just(EncodingType::MVS),
        Just(EncodingType::DISPLAY_INFO_ID),
        Just(EncodingType::DISPLAY_INFO_ID2)
    ]
    .no_shrink()
}

// Generates valid encoding data. The term "valid" in this context means valid for decoding/encoding.
pub fn encoding_data(
    width: u16,
    height: u16,
    bytes_per_pixel: usize,
    encoding_type: EncodingType,
) -> BoxedStrategy<VncVec> {
    (1..2048_usize)
        .prop_flat_map(move |len| match encoding_type {
            EncodingType::RAW => vec(any::<u8>(), usize::from(width) * usize::from(height) * bytes_per_pixel)
                .prop_map(VncVec::from)
                .no_shrink()
                .boxed(),
            EncodingType::ZLIB => vec(any::<u8>(), len).prop_map(VncVec::from).no_shrink().boxed(),
            EncodingType::CURSOR => {
                let width = usize::from(width);
                let height = usize::from(height);

                let pixels_size = width * height * bytes_per_pixel;
                let bitmask_size = ((width + 7) / 8) * height;

                let cursor_size = pixels_size + bitmask_size;

                vec(any::<u8>(), cursor_size).prop_map(VncVec::from).boxed()
            }
            EncodingType::MVS => vec(any::<u8>(), len).prop_map(VncVec::from).no_shrink().boxed(),
            EncodingType::DISPLAY_INFO_ID => {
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
                    .prop_map(VncVec::from)
                    .no_shrink()
                    .boxed()
            }
            EncodingType::DISPLAY_INFO_ID2 => vec(any::<u8>(), len).prop_map(VncVec::from).no_shrink().boxed(),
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
        )
        (
            encoding in encoding(width, height, usize::from(pixel_format.bits_per_pixel.bytes_per_pixel())),
            x_position in prop::num::u16::ANY,
            y_position in prop::num::u16::ANY,
            width in Just(width),
            height in Just(height),
        ) -> Rectangle<'static, EncodingSetPduTests> {
            Rectangle {
                x_position,
                y_position,
                width,
                height,
                encoding,
            }
        }
}

prop_compose! {
    pub fn encoding(width: u16, height: u16, bytes_per_pixel: usize)
        (encoding_type in encoding_type())
        (
            encoding_type in Just(encoding_type),
            encoding_data in encoding_data(width, height, bytes_per_pixel, encoding_type),
        ) -> Encoding<'static, EncodingSetPduTests> {
        Encoding {
            encoding_type: EncodingTypePduTests::try_from(encoding_type).unwrap(),
            encoding_data,
        }
    }
}

// TODO: Refactor `EncodingSetPduTests`  when we come up with better design for composing encodings
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodingTypePduTests {
    Rfc6143Encoding(EncodingTypeRfc6143),
    ArdEncoding(EncodingTypeArd),
}

impl TryFrom<EncodingType> for EncodingTypePduTests {
    type Error = Error;

    fn try_from(value: EncodingType) -> Result<Self, Self::Error> {
        match (EncodingTypeRfc6143::try_from(value), EncodingTypeArd::try_from(value)) {
            (Ok(vnc), Ok(_)) => Ok(EncodingTypePduTests::Rfc6143Encoding(vnc)), // should never happen
            (Ok(vnc), Err(_)) => Ok(EncodingTypePduTests::Rfc6143Encoding(vnc)),
            (Err(_), Ok(ard)) => Ok(EncodingTypePduTests::ArdEncoding(ard)),
            (Err(_), Err(_)) => Err(Error::Other {
                context: ErrorContext::new("Encoding type is not supported"),
            }),
        }
    }
}

impl From<EncodingTypePduTests> for EncodingType {
    fn from(value: EncodingTypePduTests) -> Self {
        match value {
            EncodingTypePduTests::Rfc6143Encoding(vnc) => vnc.into(),
            EncodingTypePduTests::ArdEncoding(ard) => ard.into(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct EncodingSetPduTests;
impl EncodingSet for EncodingSetPduTests {
    type Type = EncodingTypePduTests;

    fn write_data(encoding_type: EncodingTypePduTests, data: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match encoding_type {
            EncodingTypePduTests::Rfc6143Encoding(vnc) => EncodingSetRfc6143::write_data(vnc, data, dst),
            EncodingTypePduTests::ArdEncoding(ard) => EncodingSetArd::write_data(ard, data, dst),
        }
    }

    fn read_data<'r>(
        encoding_type: EncodingTypePduTests,
        context: &Context<'_>,
        src: &mut ReadCursor<'r>,
    ) -> Result<&'r [u8], Error> {
        match encoding_type {
            EncodingTypePduTests::Rfc6143Encoding(vnc) => EncodingSetRfc6143::read_data(vnc, context, src),
            EncodingTypePduTests::ArdEncoding(ard) => EncodingSetArd::read_data(ard, context, src),
        }
    }

    fn find_data_length(
        encoding_type: EncodingTypePduTests,
        context: &Context<'_>,
        src: &mut ReadCursor<'_>,
    ) -> Result<usize, Error> {
        match encoding_type {
            EncodingTypePduTests::Rfc6143Encoding(vnc) => EncodingSetRfc6143::find_data_length(vnc, context, src),
            EncodingTypePduTests::ArdEncoding(ard) => EncodingSetArd::find_data_length(ard, context, src),
        }
    }

    fn tag_length(encoding_type: Self::Type) -> usize {
        match encoding_type {
            EncodingTypePduTests::Rfc6143Encoding(vnc) => EncodingSetRfc6143::tag_length(vnc),
            EncodingTypePduTests::ArdEncoding(ard) => EncodingSetArd::tag_length(ard),
        }
    }

    fn raw_encoding_type(encoding_type: Self::Type) -> EncodingType {
        match encoding_type {
            EncodingTypePduTests::Rfc6143Encoding(vnc) => EncodingSetRfc6143::raw_encoding_type(vnc),
            EncodingTypePduTests::ArdEncoding(ard) => EncodingSetArd::raw_encoding_type(ard),
        }
    }
}
