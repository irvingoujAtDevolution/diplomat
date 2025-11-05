use ironultravnc_pdu::chat::{UltraChatHint, UltraChatMessage};
use ironultravnc_pdu::file_transfer::{
    Drives, FileData, UltraFileTransfer, UltraFileTransferHeaderResponse, UltraFileTransferHeaderResponseHint,
    UltraFileTransferHint,
};
use ironultravnc_pdu::mslogon2::{MsLogon2AuthenticationPduHint, MsLogon2DhChallenge, MsLogon2Response};
use ironultravnc_pdu::{UltraAuthRepeat, UltraAuthRepeatHint};
use ironvnc_core::Encode as _;
use ironvnc_testsuite_core::rfb::payload;
use ironvnc_testsuite_core::{assert_decode_encode_round_trip_property, encode_decode_round_trip_tests, ultra};
use proptest::prelude::Strategy as _;
use proptest::proptest;

#[test]
fn ultra_file_transfer_drives_encode_decode_round_trip_test() {
    proptest!(|(message in ultra::drives())| {
        let buf = message.encode_vec().expect("message payload");

        let expected_length = message.frame_length();

        assert_eq!(buf.len(), expected_length, "expected length");

        let round_tripped_message = Drives::decode(&buf).expect("message");

        assert_eq!(message, round_tripped_message, "round tripped message");
    })
}

#[test]
fn ultra_file_transfer_file_data_encode_decode_round_trip_test() {
    proptest!(|(message in ultra::file_data())| {
        let buf = message.encode_vec().expect("message payload");
        let expected_length = message.frame_length();

        assert_eq!(buf.len(), expected_length, "expected length");

        let round_tripped_message = FileData::decode(&buf).expect("message");

        assert_eq!(message, round_tripped_message, "round tripped message");
    })
}

#[test]
fn ultra_file_transfer_drives_any_payload() {
    proptest!(|(payload in payload(ultra::drives()).prop_map(|(_, payload)| payload))| {
        let decoded = Drives::decode(&payload).expect("message");
        let round_tripped_payload = decoded.encode_vec().expect("message payload");

        assert_eq!(payload, round_tripped_payload);
    } )
}

#[test]
fn ultra_file_transfer_file_data_any_payload() {
    proptest!(|(payload in payload(ultra::file_data()).prop_map(|(_, payload)| payload))| {
        let decoded = FileData::decode(&payload).expect("message");
        let round_tripped_payload = decoded.encode_vec().expect("message payload");

        assert_eq!(payload, round_tripped_payload);
    } )
}

#[test]
fn any_payload() {
    proptest!(|((hint, payload) in ultra::any_payload())| {
        if let Some(hint) = ironvnc_core::hint_downcast::<MsLogon2AuthenticationPduHint>(hint).copied() {
            match hint {
                MsLogon2AuthenticationPduHint::Challenge => assert_decode_encode_round_trip_property::<MsLogon2DhChallenge>(&payload),
                MsLogon2AuthenticationPduHint::Response => assert_decode_encode_round_trip_property::<MsLogon2Response>(&payload),
            }
        } else if ironvnc_core::hint_is::<UltraAuthRepeatHint>(hint) {
            assert_decode_encode_round_trip_property::<UltraAuthRepeat>(&payload);
        } else if ironvnc_core::hint_is::<UltraFileTransferHint>(hint){
            assert_decode_encode_round_trip_property::<UltraFileTransfer<'_>>(&payload);
        } else if ironvnc_core::hint_is::<UltraFileTransferHeaderResponseHint>(hint) {
            assert_decode_encode_round_trip_property::<UltraFileTransferHeaderResponse>(&payload);
        } else if ironvnc_core::hint_is::<UltraChatHint>(hint){
            assert_decode_encode_round_trip_property::<UltraChatMessage<'_>>(&payload);
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}

encode_decode_round_trip_tests! {
    generator_module: ultra,
    mslogon2_dh_challenge;
    mslogon2_response;
    ultra_auth_repeat;
    ultra_file_transfer;
    file_header_response;
    chat;
}
