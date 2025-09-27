use ironvnc_idrac_pdu::client_messages::{
    IDracClientMessage, IDracClientMessageHint, IDracKey2Message, IDracKey2MessageHint, IDracKeyEvent,
    IDracKeyEventHint,
};
use ironvnc_idrac_pdu::server_messages::{IDracServerMessage, IDracServerMessageHint};
use ironvnc_testsuite_core::{assert_decode_encode_round_trip_property, encode_decode_round_trip_tests, idrac};
use proptest::proptest;

#[test]
fn any_payload() {
    proptest!(|((hint, payload) in idrac::any_payload())| {
        if ironvnc_core::hint_is::<IDracServerMessageHint>(hint) {
            assert_decode_encode_round_trip_property::<IDracServerMessage>(&payload);
        } else if ironvnc_core::hint_is::<IDracClientMessageHint>(hint) {
            assert_decode_encode_round_trip_property::<IDracClientMessage<'_>>(&payload);
        } else if ironvnc_core::hint_is::<IDracKey2MessageHint>(hint) {
            assert_decode_encode_round_trip_property::<IDracKey2Message>(&payload);
        } else if ironvnc_core::hint_is::<IDracKeyEventHint>(hint) {
            assert_decode_encode_round_trip_property::<IDracKeyEvent>(&payload);
        } else {
            panic!("Unexpected PDU hint type: {hint:?}")
        }
    })
}

encode_decode_round_trip_tests! {
    generator_module: idrac,
    server_message;
    client_message;
    key2_message;
    key_event;
}
