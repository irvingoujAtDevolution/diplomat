mod frame_length;
mod padding;
mod round_trip;

use ironvnc_pdu::encoding::EncodingType;
use ironvnc_pdu::{assert_obj_safe, PduEncode, PduHint, TypedPduEncode};

#[test]
fn encoding_type_is_object_safe() {
    assert_obj_safe!(EncodingType);
}

#[test]
fn pdu_hint_is_object_safe() {
    assert_obj_safe!(PduHint);
}

#[test]
fn typed_pdu_encode_is_object_safe() {
    assert_obj_safe!(TypedPduEncode);
}

#[test]
fn pdu_encode_is_object_safe() {
    assert_obj_safe!(PduEncode);
}
