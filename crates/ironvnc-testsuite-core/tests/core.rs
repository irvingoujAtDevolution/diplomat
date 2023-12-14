use ironvnc_core::{assert_obj_safe, EncodingSet, EncodingType, Hint, PduEncode, TypedPduEncode};

#[test]
fn encoding_type_is_object_safe() {
    assert_obj_safe!(EncodingType);
}

#[test]
fn encoding_set_is_object_safe() {
    assert_obj_safe!(EncodingSet);
}

#[test]
fn hint_is_object_safe() {
    assert_obj_safe!(Hint);
}

#[test]
fn typed_pdu_encode_is_object_safe() {
    assert_obj_safe!(TypedPduEncode);
}

#[test]
fn pdu_encode_is_object_safe() {
    assert_obj_safe!(PduEncode);
}
