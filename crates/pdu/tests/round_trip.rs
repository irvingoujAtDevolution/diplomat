use bytes::{Bytes, BytesMut};
use ironvnc_pdu::client::{MandatoryClientMessage, MandatoryClientMessageHint};
use ironvnc_pdu::handshake::{
    HandshakePduHint, ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37, SecurityResultV33,
    SecurityResultV38,
};
use ironvnc_pdu::initialisation::{ClientInit, ServerInit};
use ironvnc_pdu::{PduDecode, PduEncode};
use proptest::prelude::*;

fn assert_encode_decode_round_trip_property<T>(message: T)
where
    T: core::fmt::Debug + PduDecode + PduEncode + PartialEq,
{
    let mut dst = BytesMut::new();
    message.encode(&mut dst).expect("message payload");
    let mut src = dst.freeze();

    let expected_length = T::find_frame_length(&src).expect("frame length");
    assert_eq!(src.len(), expected_length);

    let round_tripped_message = T::decode(&mut src).expect("message");

    assert_eq!(message, round_tripped_message);
}

macro_rules! encode_decode_round_trip_tests {
    ($( $generator_name:ident; )+) => {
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
}

fn assert_decode_encode_round_trip_property<T>(original_payload: Bytes)
where
    T: core::fmt::Debug + PduDecode + PduEncode + PartialEq,
{
    dbg!(&original_payload);

    let mut src = original_payload.clone();
    let decoded = T::decode(&mut src).expect("message");

    dbg!(&decoded);

    let mut dst = BytesMut::new();
    decoded.encode(&mut dst).expect("message payload");
    let round_tripped_payload = dst.freeze();

    dbg!(&round_tripped_payload);

    assert_eq!(original_payload, round_tripped_payload);
}

#[test]
fn any_payload() {
    proptest!(|((hint, payload) in ironvnc_pdu_generators::any_payload())| {
        if let Some(hint) = ironvnc_pdu::hint_downcast::<HandshakePduHint>(hint).copied() {
            match hint {
                HandshakePduHint::ProtocolVersion => assert_decode_encode_round_trip_property::<ProtocolVersion>(payload),
                HandshakePduHint::SecurityListV37 => assert_decode_encode_round_trip_property::<SecurityListV37>(payload),
                HandshakePduHint::SecurityChoiceV37 => assert_decode_encode_round_trip_property::<SecurityChoiceV37>(payload),
                HandshakePduHint::SecurityChoiceV33 => assert_decode_encode_round_trip_property::<SecurityChoiceV33>(payload),
                HandshakePduHint::SecurityResultV38 => assert_decode_encode_round_trip_property::<SecurityResultV38>(payload),
                HandshakePduHint::SecurityResultV33 => assert_decode_encode_round_trip_property::<SecurityResultV33>(payload),
                HandshakePduHint::ClientInit => assert_decode_encode_round_trip_property::<ClientInit>(payload),
                HandshakePduHint::ServerInit => assert_decode_encode_round_trip_property::<ServerInit>(payload),
            }
        } else if ironvnc_pdu::hint_is::<MandatoryClientMessageHint>(hint) {
            assert_decode_encode_round_trip_property::<MandatoryClientMessage>(payload);
        } else {
            panic!("Unexpected PDU hint type ({})", hint.as_str());
        }
    })
}
