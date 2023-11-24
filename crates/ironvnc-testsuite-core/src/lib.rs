use std::vec::Vec;

use ironard_pdu::{ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfoId, ArdDisplayInfoId2, ArdMvs};
use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::encoding::{Cursor, Raw, Zlib};
use ironvnc_pdu::screen::ExtendedDesktopSize;
use ironvnc_pdu::{define_encoding_set, Pdu, PduDecode, PduDecodeOwned, PduEncode};
pub mod ard;
pub mod connector;
pub mod graphics;
pub mod macros;
pub mod rand;
pub mod realvnc;
pub mod rfb;
pub mod ultra;
pub mod vencrypt;

define_encoding_set! {
    /// The set of all encodings supported by IronVNC
    pub struct TestEncodingSet => enum TestEncoding {
        Raw,
        Zlib,
        Cursor,
        ExtendedDesktopSize,
        ArdMvs,
        ArdDisplayInfoId,
        ArdDisplayInfoId2,
        ArdCursorImageAlpha,
        ArdCursorPosition,
    }
}

pub fn assert_amount_wrote_equal_frame_length_property<T>(message: T)
where
    T: core::fmt::Debug + crate::PduEncode + PartialEq,
{
    let expected_frame_length = message.frame_length();
    let mut dst = vec![0; expected_frame_length];
    let mut cursor = WriteCursor::new(&mut dst);
    message.encode_cursor(&mut cursor).expect("message payload");
    assert!(cursor.eof());
    assert_eq!(cursor.pos(), expected_frame_length);
}

pub fn assert_consumed_equal_frame_length_property<'a, T>(src: &'a [u8])
where
    T: core::fmt::Debug + PduDecode<'a> + Pdu + PartialEq,
{
    let frame_length = <T as Pdu>::find_frame_length(src).expect("required length");
    assert!(src.len() >= frame_length);

    let mut cursor = ReadCursor::new(src);
    let cursor_len_before = cursor.len();
    let _ = T::decode_cursor(&mut cursor).expect("message");
    let cursor_len_after = cursor.len();

    // Make sure we consumed as much bytes as expected
    assert_eq!(cursor_len_before - cursor_len_after, frame_length, "frame length");
    assert_eq!(cursor.pos(), frame_length, "cursor position");
}

pub fn assert_decode_encode_round_trip_property<'a, T>(original_payload: &'a [u8])
where
    T: core::fmt::Debug + PduDecode<'a> + PduEncode + PartialEq,
{
    let decoded = <T as PduDecode>::decode(original_payload).expect("message");

    let mut dst = Vec::new();
    decoded.encode_buf(&mut dst).expect("message payload");
    let round_tripped_payload = dst;

    assert_eq!(original_payload, round_tripped_payload);
}

pub fn assert_encode_decode_round_trip_property<T>(message: T)
where
    T: core::fmt::Debug + Pdu + PduEncode + PduDecodeOwned + PartialEq,
{
    let mut buf = Vec::new();
    message.encode_buf(&mut buf).expect("message payload");

    let expected_length = T::find_frame_length(&buf).expect("frame length");
    assert_eq!(buf.len(), expected_length, "expected length");

    let round_tripped_message = T::decode_owned(&buf).expect("message");

    assert_eq!(message, round_tripped_message, "round tripped message");
}
