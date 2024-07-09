use ironultravnc_pdu::chat::{UltraChatHint, UltraChatMessage};
use ironultravnc_pdu::file_transfer::{
    FileHeaderResponse, FileHeaderResponseHint, UltraFileTransfer, UltraFileTransferHint,
};
use ironultravnc_pdu::mslogon2::{MsLogon2AuthenticationPduHint, MsLogon2DhChallenge, MsLogon2Response};
use ironultravnc_pdu::{UltraAuthRepeat, UltraAuthRepeatHint};
use ironvnc_testsuite_core::{assert_decode_encode_round_trip_property, encode_decode_round_trip_tests, ultra};
use proptest::proptest;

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
            assert_decode_encode_round_trip_property::<UltraFileTransfer>(&payload);
        } else if ironvnc_core::hint_is::<FileHeaderResponseHint>(hint) {
            assert_decode_encode_round_trip_property::<FileHeaderResponse>(&payload);
        } else if ironvnc_core::hint_is::<UltraChatHint>(hint){
            assert_decode_encode_round_trip_property::<UltraChatMessage>(&payload);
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
