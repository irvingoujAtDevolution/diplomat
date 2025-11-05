use ironultravnc_pdu::chat::{UltraChatHint, UltraChatMessage};
use ironultravnc_pdu::file_transfer::{
    Drives, FileData, UltraFileTransfer, UltraFileTransferHeaderResponse, UltraFileTransferHeaderResponseHint,
    UltraFileTransferHint,
};
use ironultravnc_pdu::mslogon2::{MsLogon2AuthenticationPduHint, MsLogon2DhChallenge, MsLogon2Response};
use ironultravnc_pdu::{UltraAuthRepeat, UltraAuthRepeatHint};
use ironvnc_core::{Encode as _, ReadCursor};
use ironvnc_testsuite_core::{assert_consumed_equal_frame_length_property, frame_length_tests, ultra};
use proptest::proptest;

#[test]
fn ultra_file_transfer_drives_consumed_equal_frame_length_property() {
    proptest!(|(message in ultra::drives())| {
        let frame_length = message.frame_length();

        let src = message.encode_vec().expect("message payload");

        let mut cursor = ReadCursor::new(&src);
        let cursor_len_before = cursor.len();

        Drives::decode_cursor(&mut cursor, frame_length).expect("message");

        let cursor_len_after = cursor.len();

        assert_eq!(cursor_len_before - cursor_len_after, frame_length, "frame length");
        assert_eq!(cursor.pos(), frame_length, "cursor position");
    })
}

#[test]
fn ultra_file_transfer_file_data_consumed_equal_frame_length_property() {
    proptest!(|(message in ultra::file_data())| {
        let frame_length = message.frame_length();

        let src = message.encode_vec().expect("message payload");

        let mut cursor = ReadCursor::new(&src);
        let cursor_len_before = cursor.len();

        FileData::decode_cursor(&mut cursor, frame_length).expect("message");

        let cursor_len_after = cursor.len();

        assert_eq!(cursor_len_before - cursor_len_after, frame_length, "frame length");
        assert_eq!(cursor.pos(), frame_length, "cursor position");
    })
}

#[test]
fn consume_as_much_as_advertised() {
    proptest!(|((hint, payload) in ultra::any_payload())| {
        if let Some(hint) = ironvnc_core::hint_downcast::<MsLogon2AuthenticationPduHint>(hint).copied() {
            match hint {
                MsLogon2AuthenticationPduHint::Challenge => assert_consumed_equal_frame_length_property::<MsLogon2DhChallenge>(&payload),
                MsLogon2AuthenticationPduHint::Response => assert_consumed_equal_frame_length_property::<MsLogon2Response>(&payload),
            }
        } else if ironvnc_core::hint_is::<UltraAuthRepeatHint>(hint) {
            assert_consumed_equal_frame_length_property::<UltraAuthRepeat>(&payload);
        } else if ironvnc_core::hint_is::<UltraFileTransferHint>(hint){
            assert_consumed_equal_frame_length_property::<UltraFileTransfer<'_>>(&payload);
        } else if ironvnc_core::hint_is::<UltraFileTransferHeaderResponseHint>(hint) {
            assert_consumed_equal_frame_length_property::<UltraFileTransferHeaderResponse>(&payload);
        } else if ironvnc_core::hint_is::<UltraChatHint>(hint) {
            assert_consumed_equal_frame_length_property::<UltraChatMessage<'_>>(&payload);
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}

frame_length_tests! {
    generator_module: ultra,
    mslogon2_dh_challenge;
    mslogon2_response;
    ultra_auth_repeat;
    ultra_file_transfer;
    file_header_response;
    chat;
    file_data;
    drives;
}
