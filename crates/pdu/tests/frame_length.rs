use ironard_pdu::{ArdClientMessage, ArdClientMessageHint};
use ironvnc_pdu::client::{MandatoryClientMessage, MandatoryClientMessageHint};
use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::handshake::{
    HandshakePduHint, ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37, SecurityResultV33,
    SecurityResultV38,
};
use ironvnc_pdu::initialisation::{ClientInit, InitPduHint, ServerInit};
use ironvnc_pdu::security::{
    DhAuthenticationPduHint, DhChallenge, DhResponse, VncAuthenticationChallenge, VncAuthenticationPduHint,
    VncAuthenticationResponse,
};
use ironvnc_pdu::server::{ServerPduHint, SetColorMapEntries};
use ironvnc_pdu::{Pdu, PduDecode, PduEncode};
use ironvnc_pdu_generators::any_payload;
use proptest::prelude::*;

fn assert_consumed_equal_frame_length_property<'a, T>(src: &'a [u8])
where
    T: core::fmt::Debug + PduDecode<'a> + Pdu + PartialEq,
{
    let frame_length = T::find_frame_length(src).expect("required length");
    assert!(src.len() >= frame_length);

    let mut cursor = ReadCursor::new(src);
    let cursor_len_before = cursor.len();
    let _ = T::decode_cursor(&mut cursor).expect("message");
    let cursor_len_after = cursor.len();

    // Make sure we consumed as much bytes as expected
    assert_eq!(cursor_len_before - cursor_len_after, frame_length, "frame length");
    assert_eq!(cursor.pos(), frame_length, "cursor position");
}

#[test]
fn assert_consumed_equal_frame_length_property_dh_response() {
    proptest!(|(message in ironvnc_pdu_generators::dh_response())| {
        let key_size = message.client_public_key.len();
        let frame_length = message.frame_length();

        let mut src = Vec::new();
        message.encode_buf(&mut src).expect("message payload");

        let mut cursor = ReadCursor::new(src.as_slice());
        let cursor_len_before = cursor.len();
        DhResponse::read(key_size, &mut cursor).expect("message");
        let cursor_len_after = cursor.len();

        // Make sure we consumed as much bytes as expected
        assert_eq!(cursor_len_before - cursor_len_after, frame_length, "frame length");
        assert_eq!(cursor.pos(), frame_length, "cursor position");
    })
}

#[test]
fn consume_as_much_as_advertised() {
    proptest!(|((hint, payload) in any_payload())| {
        if let Some(hint) = ironvnc_pdu::hint_downcast::<HandshakePduHint>(hint).copied() {
            match hint {
                HandshakePduHint::ProtocolVersion => assert_consumed_equal_frame_length_property::<ProtocolVersion>(&payload),
                HandshakePduHint::SecurityListV37 => assert_consumed_equal_frame_length_property::<SecurityListV37>(&payload),
                HandshakePduHint::SecurityChoiceV37 => assert_consumed_equal_frame_length_property::<SecurityChoiceV37>(&payload),
                HandshakePduHint::SecurityChoiceV33 => assert_consumed_equal_frame_length_property::<SecurityChoiceV33>(&payload),
                HandshakePduHint::SecurityResultV38 => assert_consumed_equal_frame_length_property::<SecurityResultV38>(&payload),
                HandshakePduHint::SecurityResultV33 => assert_consumed_equal_frame_length_property::<SecurityResultV33>(&payload),
            }
        } else if let Some(hint) = ironvnc_pdu::hint_downcast::<InitPduHint>(hint).copied() {
            match hint {
                InitPduHint::ClientInit => assert_consumed_equal_frame_length_property::<ClientInit>(&payload),
                InitPduHint::ServerInit => assert_consumed_equal_frame_length_property::<ServerInit>(&payload),
            }
        } else if let Some(hint) = ironvnc_pdu::hint_downcast::<ServerPduHint>(hint).copied() {
            match hint {
                ServerPduHint::SetColorMapEntries => assert_consumed_equal_frame_length_property::<SetColorMapEntries>(&payload),
                _ => panic!("Unexpected PDU hint type: {hint:?}"),
            }
        } else if ironvnc_pdu::hint_is::<MandatoryClientMessageHint>(hint) {
            assert_consumed_equal_frame_length_property::<MandatoryClientMessage>(&payload);
        } else if ironvnc_pdu::hint_is::<ArdClientMessageHint>(hint) {
            assert_consumed_equal_frame_length_property::<ArdClientMessage>(&payload);
        } else if let Some(hint) = ironvnc_pdu::hint_downcast::<VncAuthenticationPduHint>(hint).copied() {
            match hint {
                VncAuthenticationPduHint::Challenge => assert_consumed_equal_frame_length_property::<VncAuthenticationChallenge>(&payload),
                VncAuthenticationPduHint::Response => assert_consumed_equal_frame_length_property::<VncAuthenticationResponse>(&payload),
            }
        } else if let Some(hint) = ironvnc_pdu::hint_downcast::<DhAuthenticationPduHint>(hint).copied() {
            match hint {
                DhAuthenticationPduHint::Challenge => assert_consumed_equal_frame_length_property::<DhChallenge>(&payload),
                _ => panic!("Unexpected PDU hint type: {hint:?}"),
            }
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}

fn assert_amount_wrote_equal_frame_length_property<T>(message: T)
where
    T: core::fmt::Debug + PduEncode + PartialEq,
{
    let expected_frame_length = message.frame_length();
    let mut dst = vec![0; expected_frame_length];
    let mut cursor = WriteCursor::new(&mut dst);
    message.encode_cursor(&mut cursor).expect("message payload");
    assert!(cursor.eof());
    assert_eq!(cursor.pos(), expected_frame_length);
}

macro_rules! frame_length_tests {
    ($( $generator_name:ident; )+) => {
        $(
            #[test]
            fn $generator_name() {
                proptest!(|(message in ironvnc_pdu_generators::$generator_name())| {
                    assert_amount_wrote_equal_frame_length_property(message);
                })
            }
        )+
    };
}

frame_length_tests! {
    protocol_version;
    security_list_v37;
    security_choice_v37;
    security_choice_v33;
    security_result_v38;
    security_result_v33;
    client_init;
    server_init;
    mandatory_client_message;
    ard_client_message;
    mandatory_server_message;
    vnc_authentication_challenge;
    vnc_authentication_response;
    dh_challenge;
    dh_response;
    ard_display_info;
    ard_display_info2;
    ard_auto_frame_update;
}
