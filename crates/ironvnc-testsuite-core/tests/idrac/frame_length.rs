use ironvnc_idrac_pdu::server_messages::{IDracServerMessage, IDracServerMessageHint};
use ironvnc_testsuite_core::{assert_consumed_equal_frame_length_property, frame_length_tests, idrac};
use proptest::proptest;

#[test]
fn consumed_as_much_as_advertised() {
    proptest!(|((hint, payload) in idrac::any_payload())| {
        if ironvnc_core::hint_is::<IDracServerMessageHint>(hint) {
            assert_consumed_equal_frame_length_property::<IDracServerMessage>(&payload);
        } else {
            panic!("Unexpected PDU hint type: {hint:?}")
        }
    })
}

frame_length_tests! {
    generator_module: idrac,
    server_message;
}
