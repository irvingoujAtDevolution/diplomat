use ironard_pdu::{ArdClientMessage, ArdClientMessageHint};
use ironvnc_pdu::client::{MandatoryClientMessage, MandatoryClientMessageHint};
use ironvnc_pdu::cursor::ReadCursor;
use ironvnc_pdu::handshake::{
    HandshakePduHint, ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37, SecurityResultV33,
    SecurityResultV38,
};
use ironvnc_pdu::initialisation::{ClientInit, InitPduHint, ServerInit};
use ironvnc_pdu::security::{
    DhAuthenticationPduHint, DhChallenge, DhResponse, VncAuthenticationChallenge, VncAuthenticationPduHint,
    VncAuthenticationResponse,
};
use ironvnc_pdu::server::{FramebufferUpdate, ServerPduHint, SetColorMapEntries};
use ironvnc_pdu::{Pdu, PduDecode, PduDecodeOwned, PduDecodeWithContext, PduEncode, PduWithContext};
use proptest::prelude::*;

fn assert_encode_decode_round_trip_property<T>(message: T)
where
    T: core::fmt::Debug + Pdu + PduEncode + PduDecodeOwned + PartialEq,
{
    let mut buf = Vec::new();
    message.encode_buf(&mut buf).expect("message payload");

    let expected_length = T::find_frame_length(&buf).expect("frame length");
    assert_eq!(buf.len(), expected_length, "expected length");

    let round_tripped_message = T::decode_owned(&buf).expect("message");

    assert_eq!(message, round_tripped_message, "round tripped message");
}

#[test]
fn framebuffer_update() {
    proptest!(|((pixel_format, message) in ironvnc_pdu_generators::framebuffer_update())| {
        let mut buf = Vec::new();
        message.encode_buf(&mut buf).expect("message payload");
        let expected_length = <FramebufferUpdate<ironvnc_pdu_generators::EncodingSetPduTests> as PduWithContext>::find_frame_length(&pixel_format, &buf).expect("frame length");
        assert_eq!(buf.len(), expected_length, "expected length");

        let round_tripped_message = FramebufferUpdate::decode_cursor_with_context(&pixel_format, &mut ReadCursor::new(&buf)).expect("message");

        assert_eq!(message, round_tripped_message, "round tripped message");
    })
}

#[test]
fn dh_response() {
    proptest!(|(message in ironvnc_pdu_generators::dh_response())| {
        let key_size = message.client_public_key.len();

        let mut buf = Vec::new();
        message.encode_buf(&mut buf).expect("message payload");

        let mut cursor = ReadCursor::new(buf.as_slice());
        let round_tripped_message = DhResponse::read(key_size, &mut cursor).expect("message");

        assert_eq!(message, round_tripped_message, "round tripped message");
    })
}

macro_rules! encode_decode_round_trip_tests {
    ($( $generator_name:ident ; )+) => {
        $(
            #[test]
            fn $generator_name() {
                proptest!(|(message in ironvnc_pdu_generators::$generator_name())| {
                    assert_encode_decode_round_trip_property(message);
                })
            }
        )+
    };
}

encode_decode_round_trip_tests! {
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
    vnc_authentication_challenge;
    vnc_authentication_response;
    dh_challenge;
    set_color_map_entries;
    ard_display_info;
    ard_display_info2;
    ard_auto_frame_update;
}

fn assert_decode_encode_round_trip_property<'a, T>(original_payload: &'a [u8])
where
    T: core::fmt::Debug + PduDecode<'a> + PduEncode + PartialEq,
{
    let decoded = T::decode(original_payload).expect("message");

    let mut dst = Vec::new();
    decoded.encode_buf(&mut dst).expect("message payload");
    let round_tripped_payload = dst;

    assert_eq!(original_payload, round_tripped_payload);
}

#[test]
fn any_payload() {
    proptest!(|((hint, payload) in ironvnc_pdu_generators::any_payload())| {
        if let Some(hint) = ironvnc_pdu::hint_downcast::<HandshakePduHint>(hint).copied() {
            match hint {
                HandshakePduHint::ProtocolVersion => assert_decode_encode_round_trip_property::<ProtocolVersion>(&payload),
                HandshakePduHint::SecurityListV37 => assert_decode_encode_round_trip_property::<SecurityListV37>(&payload),
                HandshakePduHint::SecurityChoiceV37 => assert_decode_encode_round_trip_property::<SecurityChoiceV37>(&payload),
                HandshakePduHint::SecurityChoiceV33 => assert_decode_encode_round_trip_property::<SecurityChoiceV33>(&payload),
                HandshakePduHint::SecurityResultV38 => assert_decode_encode_round_trip_property::<SecurityResultV38>(&payload),
                HandshakePduHint::SecurityResultV33 => assert_decode_encode_round_trip_property::<SecurityResultV33>(&payload),
            }
        } else if let Some(hint) = ironvnc_pdu::hint_downcast::<InitPduHint>(hint).copied() {
            match hint {
                InitPduHint::ClientInit => assert_decode_encode_round_trip_property::<ClientInit>(&payload),
                InitPduHint::ServerInit => assert_decode_encode_round_trip_property::<ServerInit>(&payload),
            }
        } else if let Some(hint) = ironvnc_pdu::hint_downcast::<ServerPduHint>(hint).copied() {
            match hint {
                ServerPduHint::SetColorMapEntries => assert_decode_encode_round_trip_property::<SetColorMapEntries>(&payload),
                _ => panic!("Unexpected PDU hint type: {hint:?}"),
            }
        } else if ironvnc_pdu::hint_is::<MandatoryClientMessageHint>(hint) {
            assert_decode_encode_round_trip_property::<MandatoryClientMessage>(&payload);
        } else if ironvnc_pdu::hint_is::<ArdClientMessageHint>(hint) {
            assert_decode_encode_round_trip_property::<ArdClientMessage>(&payload);
        } else if let Some(hint) = ironvnc_pdu::hint_downcast::<VncAuthenticationPduHint>(hint).copied() {
            match hint {
                VncAuthenticationPduHint::Challenge => assert_decode_encode_round_trip_property::<VncAuthenticationChallenge>(&payload),
                VncAuthenticationPduHint::Response => assert_decode_encode_round_trip_property::<VncAuthenticationResponse>(&payload),
            }
        } else if let Some(hint) = ironvnc_pdu::hint_downcast::<DhAuthenticationPduHint>(hint).copied() {
            match hint {
                DhAuthenticationPduHint::Challenge => assert_decode_encode_round_trip_property::<DhChallenge>(&payload),
                _ => panic!("Unexpected PDU hint type: {hint:?}"),
            }
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}
