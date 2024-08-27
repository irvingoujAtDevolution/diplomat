use ironvnc_testsuite_core::{assert_decode_encode_round_trip_property, encode_decode_round_trip_tests, vmrc};
use ironvnc_vmware_pdu::client_messages::{VmrcClientMessage, VmrcClientMessageHint};
use ironvnc_vmware_pdu::server_messages::{VmrcServerMessage, VmrcServerMessageHint};
use proptest::proptest;

#[test]
fn any_payload() {
    proptest!(|((hint, payload) in vmrc::any_payload())| {
        if ironvnc_core::hint_is::<VmrcClientMessageHint>(hint) {
           assert_decode_encode_round_trip_property::<VmrcClientMessage>(&payload);
        } else if ironvnc_core::hint_is::<VmrcServerMessageHint>(hint) {
            assert_decode_encode_round_trip_property::<VmrcServerMessage>(&payload);
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}

encode_decode_round_trip_tests! {
    generator_module: vmrc,
    client_message;
    server_message;
}
