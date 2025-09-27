use ironvnc_testsuite_core::{assert_consumed_equal_frame_length_property, frame_length_tests, vmrc};
use ironvnc_vmware_pdu::client_messages::{VmrcClientMessage, VmrcClientMessageHint};
use ironvnc_vmware_pdu::server_messages::{
    VmrcCacheUpdate, VmrcCacheUpdateHint, VmrcCursorState, VmrcCursorStateHint, VmrcKeyRepeatInfo,
    VmrcKeyRepeatInfoHint, VmrcLedState, VmrcLedStateHint, VmrcServerMessage, VmrcServerMessageHint, VmrcStampUpdate,
    VmrcStampUpdateHint,
};
use proptest::proptest;

#[test]
fn consume_as_much_as_advertised() {
    proptest!(|((hint, payload) in vmrc::any_payload())| {
        if ironvnc_core::hint_is::<VmrcClientMessageHint>(hint) {
            assert_consumed_equal_frame_length_property::<VmrcClientMessage>(&payload);
        } else if ironvnc_core::hint_is::<VmrcServerMessageHint>(hint) {
            assert_consumed_equal_frame_length_property::<VmrcServerMessage<'_>>(&payload);
        } else if ironvnc_core::hint_is::<VmrcCacheUpdateHint>(hint) {
            assert_consumed_equal_frame_length_property::<VmrcCacheUpdate<'_>>(&payload);
        } else if ironvnc_core::hint_is::<VmrcStampUpdateHint>(hint) {
            assert_consumed_equal_frame_length_property::<VmrcStampUpdate>(&payload);
        } else if ironvnc_core::hint_is::<VmrcKeyRepeatInfoHint>(hint) {
            assert_consumed_equal_frame_length_property::<VmrcKeyRepeatInfo>(&payload);
        } else if ironvnc_core::hint_is::<VmrcLedStateHint>(hint) {
            assert_consumed_equal_frame_length_property::<VmrcLedState>(&payload);
        } else if ironvnc_core::hint_is::<VmrcCursorStateHint>(hint) {
            assert_consumed_equal_frame_length_property::<VmrcCursorState>(&payload);
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}

frame_length_tests! {
    generator_module: vmrc,
    client_message;
    server_message;
    vmrc_cache_update;
    vmrc_stamp_update;
    vmrc_key_repeat_info;
    vmrc_led_state;
    vmrc_cursor_state;
}
