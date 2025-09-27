use ironvnc_testsuite_core::{assert_decode_encode_round_trip_property, encode_decode_round_trip_tests, vmrc};
use ironvnc_vmware_pdu::client_messages::{VmrcClientMessage, VmrcClientMessageHint};
use ironvnc_vmware_pdu::server_messages::{
    VmrcCacheUpdate, VmrcCacheUpdateHint, VmrcCursorState, VmrcCursorStateHint, VmrcKeyRepeatInfo,
    VmrcKeyRepeatInfoHint, VmrcLedState, VmrcLedStateHint, VmrcServerMessage, VmrcServerMessageHint, VmrcStampUpdate,
    VmrcStampUpdateHint,
};
use proptest::proptest;

#[test]
fn any_payload() {
    proptest!(|((hint, payload) in vmrc::any_payload())| {
        if ironvnc_core::hint_is::<VmrcClientMessageHint>(hint) {
           assert_decode_encode_round_trip_property::<VmrcClientMessage>(&payload);
        } else if ironvnc_core::hint_is::<VmrcServerMessageHint>(hint) {
            assert_decode_encode_round_trip_property::<VmrcServerMessage<'_>>(&payload);
        } else if ironvnc_core::hint_is::<VmrcCacheUpdateHint>(hint) {
            assert_decode_encode_round_trip_property::<VmrcCacheUpdate<'_>>(&payload);
        } else if ironvnc_core::hint_is::<VmrcStampUpdateHint>(hint) {
            assert_decode_encode_round_trip_property::<VmrcStampUpdate>(&payload);
        } else if ironvnc_core::hint_is::<VmrcKeyRepeatInfoHint>(hint) {
            assert_decode_encode_round_trip_property::<VmrcKeyRepeatInfo>(&payload);
        } else if ironvnc_core::hint_is::<VmrcLedStateHint>(hint) {
            assert_decode_encode_round_trip_property::<VmrcLedState>(&payload);
        } else if ironvnc_core::hint_is::<VmrcCursorStateHint>(hint) {
            assert_decode_encode_round_trip_property::<VmrcCursorState>(&payload);
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}

encode_decode_round_trip_tests! {
    generator_module: vmrc,
    client_message;
    server_message;
    vmrc_cache_update;
    vmrc_stamp_update;
    vmrc_key_repeat_info;
    vmrc_led_state;
    vmrc_cursor_state;
}
