use ironvnc_idrac_pdu::client_messages::{
    IDracClientMessage, IDracClientMessageHint, IDracKey2Message, IDracKey2MessageHint, IDracKeyEvent,
    IDracKeyEventHint,
};
use ironvnc_idrac_pdu::server_messages::{IDracServerMessage, IDracServerMessageHint};
use ironvnc_testsuite_core::{assert_consumed_equal_frame_length_property, frame_length_tests, idrac};
use proptest::proptest;

#[test]
fn consumed_as_much_as_advertised() {
    proptest!(|((hint, payload) in idrac::any_payload())| {
        if ironvnc_core::hint_is::<IDracServerMessageHint>(hint) {
            assert_consumed_equal_frame_length_property::<IDracServerMessage>(&payload);
        } else if ironvnc_core::hint_is::<IDracClientMessageHint>(hint) {
            assert_consumed_equal_frame_length_property::<IDracClientMessage<'_>>(&payload);
        } else if ironvnc_core::hint_is::<IDracKey2MessageHint>(hint) {
            assert_consumed_equal_frame_length_property::<IDracKey2Message>(&payload);
        } else if ironvnc_core::hint_is::<IDracKeyEventHint>(hint) {
            assert_consumed_equal_frame_length_property::<IDracKeyEvent>(&payload);
        } else {
            panic!("Unexpected PDU hint type: {hint:?}")
        }
    })
}

frame_length_tests! {
    generator_module: idrac,
    server_message;
    client_message;
    key2_message;
    key_event;
}
