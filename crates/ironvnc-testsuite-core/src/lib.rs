#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![allow(
    unused_crate_dependencies,
    reason = "false positives because there is both a library and a binary"
)]
#![allow(
    clippy::arithmetic_side_effects,
    reason = "it's not necessary since tests run in debug anyway which enforce panic on integer overflow"
)]

use ironvnc_core::{Decode, DecodeOwned, Encode, FindLength, ReadCursor, WriteCursor};

pub mod ard;
pub mod connector;
pub mod fs;
pub mod graphics;
pub mod idrac;
pub mod macros;
pub mod rand;
pub mod realvnc;
pub mod rfb;
pub mod tight;
pub mod ultra;
pub mod vencrypt;
pub mod vmrc;

/// # Panics
///
/// Panics if the written amount is not equal to the frame length.
pub fn assert_amount_wrote_equal_frame_length_property<T>(message: T)
where
    T: core::fmt::Debug + Encode + PartialEq,
{
    let expected_frame_length = message.frame_length();
    let mut dst = vec![0; expected_frame_length];
    let mut cursor = WriteCursor::new(&mut dst);
    message.encode_cursor(&mut cursor).expect("message payload");
    assert!(cursor.eof());
    assert_eq!(cursor.pos(), expected_frame_length);
}

/// # Panics
///
/// Panics if the consumed amount is not equal to the frame length.
pub fn assert_consumed_equal_frame_length_property<'a, T>(src: &'a [u8])
where
    T: core::fmt::Debug + Decode<'a> + FindLength + PartialEq,
{
    let frame_length = T::find_frame_length(src)
        .expect("find_frame_length failed")
        .expect("required length");
    assert!(src.len() >= frame_length);

    let mut cursor = ReadCursor::new(src);
    let cursor_len_before = cursor.len();
    let _ = T::decode_cursor(&mut cursor).expect("message");
    let cursor_len_after = cursor.len();

    // Make sure we consumed as much bytes as expected
    assert_eq!(cursor_len_before - cursor_len_after, frame_length, "frame length");
    assert_eq!(cursor.pos(), frame_length, "cursor position");
}

/// # Panics
///
/// Panics if decode-encode round trip fails.
pub fn assert_decode_encode_round_trip_property<'a, T>(original_payload: &'a [u8])
where
    T: core::fmt::Debug + Decode<'a> + Encode + PartialEq,
{
    let decoded = T::decode(original_payload).expect("message");
    let round_tripped_payload = decoded.encode_vec().expect("message payload");
    pretty_assertions::assert_eq!(original_payload, round_tripped_payload);
}

/// # Panics
///
/// Panics if the encode-decode round trip fails.
pub fn assert_encode_decode_round_trip_property<T>(message: T)
where
    T: core::fmt::Debug + Encode + DecodeOwned + FindLength + PartialEq,
{
    let buf = message.encode_vec().expect("message payload");

    let expected_length = T::find_frame_length(&buf)
        .expect("find_frame_length failed")
        .expect("frame length");
    assert_eq!(buf.len(), expected_length, "expected length");

    let round_tripped_message = T::decode_owned(&buf).expect("message");

    pretty_assertions::assert_eq!(message, round_tripped_message, "round tripped message");
}
