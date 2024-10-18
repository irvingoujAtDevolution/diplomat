use ironvnc_testsuite_core::{assert_consumed_equal_frame_length_property, frame_length_tests, vmrc};
use ironvnc_vmware_pdu::client_messages::{VmrcClientMessage, VmrcClientMessageHint};
use ironvnc_vmware_pdu::server_messages::{
    VmrcCacheUpdate, VmrcCacheUpdateHint, VmrcServerMessage, VmrcServerMessageHint, VmrcStampUpdate,
    VmrcStampUpdateHint,
};
use proptest::proptest;

#[test]
fn consume_as_much_as_advertised() {
    proptest!(|((hint, payload) in vmrc::any_payload())| {
        if ironvnc_core::hint_is::<VmrcClientMessageHint>(hint) {
            assert_consumed_equal_frame_length_property::<VmrcClientMessage>(&payload);
        } else if ironvnc_core::hint_is::<VmrcServerMessageHint>(hint) {
            assert_consumed_equal_frame_length_property::<VmrcServerMessage>(&payload);
        } else if ironvnc_core::hint_is::<VmrcCacheUpdateHint>(hint) {
            assert_consumed_equal_frame_length_property::<VmrcCacheUpdate>(&payload);
        } else if ironvnc_core::hint_is::<VmrcStampUpdateHint>(hint) {
            assert_consumed_equal_frame_length_property::<VmrcStampUpdate>(&payload);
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
}
