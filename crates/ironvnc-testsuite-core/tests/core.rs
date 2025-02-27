use ironvnc_core::{Encode, EncodeBody, EncodingSet, EncodingType, Hint, assert_obj_safe};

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
    assert_obj_safe!(EncodeBody);
}

#[test]
fn pdu_encode_is_object_safe() {
    assert_obj_safe!(Encode);
}
