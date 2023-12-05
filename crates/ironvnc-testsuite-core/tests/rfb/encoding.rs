use ironvnc_pdu::cursor::WriteCursor;
use ironvnc_pdu::encoding::{EncodingType as _, OwnedRectangle};
use ironvnc_pdu::pixel_format::PixelFormat;
use ironvnc_testsuite_core::graphics::valid_pixel_format;
use ironvnc_testsuite_core::{rfb, TestEncoding};
use proptest::prelude::*;

/// Checks that `Encoding::TAG_LENGTH`, `Encoding::find_data_length` and `Encoding::write_data` agree with each other.
#[test]
fn check_well_behaved() {
    const LEFTOVER: &[u8] = &[4, 3, 2, 1];

    proptest!(|((pixel_format, rectangle) in rectangle_strategy())| {
        // Add some leftover bytes, just to make the test a bit more harsh.
        // In practice, `rectangle.encoding_data` should never contain extra bytes, otherwise there
        // is a bug in the framing logic (i.e.: in one of the `find_*_length` functions).
        let encoding_data_with_leftover = [rectangle.encoding_data.as_bytes(), LEFTOVER].concat();

        let encoding_type = TestEncoding::from_encoding_id(rectangle.header.encoding_type).expect("known encoding type");
        assert_eq!(encoding_type.encoding_id(), rectangle.header.encoding_type, "encoding ID round trip");

        let tag_length = encoding_type.tag_length();

        let data_length = encoding_type.find_data_length(
            &encoding_data_with_leftover,
            &pixel_format,
            rectangle.header.width,
            rectangle.header.height
        ).expect("find_data_length");
        assert_eq!(data_length, rectangle.encoding_data.len(), "found data length");

        let effective_payload = encoding_type.unpack_payload(
            &encoding_data_with_leftover,
            &pixel_format,
            rectangle.header.width,
            rectangle.header.height
        ).expect("unpack_payload");
        assert_eq!(effective_payload.len(), data_length - tag_length, "unpacked payload length");

        let mut dst = vec![0; data_length];
        let mut dst_cursor = WriteCursor::new(&mut dst);
        encoding_type.write_data(&mut dst_cursor, effective_payload).expect("write_data");
        assert_eq!(dst_cursor.remaining().len(), 0);
        assert_eq!(dst, rectangle.encoding_data.as_bytes());
    });

    // Local proptest strategy.
    fn rectangle_strategy() -> impl Strategy<Value = (PixelFormat, OwnedRectangle)> {
        valid_pixel_format().prop_flat_map(|pixel_format| (Just(pixel_format), rfb::rectangle(pixel_format)))
    }
}
