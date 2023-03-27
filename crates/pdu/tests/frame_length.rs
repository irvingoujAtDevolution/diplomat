use bytes::{Bytes, BytesMut};
use ironvnc_pdu::client::{MandatoryClientMessage, MandatoryClientMessageHint};
use ironvnc_pdu::handshake::{
    HandshakePduHint, ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37, SecurityResultV33,
    SecurityResultV38,
};
use ironvnc_pdu::initialisation::{ClientInit, ServerInit};
use ironvnc_pdu::{PduDecode, PduEncode};
use ironvnc_pdu_generators::any_payload;
use proptest::prelude::*;

fn assert_consumed_equal_frame_length_property<T>(mut src: Bytes)
where
    T: core::fmt::Debug + PduDecode + PartialEq,
{
    let frame_length = T::find_frame_length(&src).expect("required length");
    assert!(src.len() >= frame_length);

    let src_len_before = src.len();
    let _ = T::decode(&mut src).expect("message");
    let src_len_after = src.len();

    // Make sure we consumed as much bytes as expected
    assert_eq!(src_len_before - src_len_after, frame_length);
}

#[test]
fn consume_as_much_as_advertised() {
    proptest!(|((hint, payload) in any_payload())| {
        if let Some(hint) = ironvnc_pdu::hint_downcast::<HandshakePduHint>(hint).copied() {
            match hint {
                HandshakePduHint::ProtocolVersion => assert_consumed_equal_frame_length_property::<ProtocolVersion>(payload),
                HandshakePduHint::SecurityListV37 => assert_consumed_equal_frame_length_property::<SecurityListV37>(payload),
                HandshakePduHint::SecurityChoiceV37 => assert_consumed_equal_frame_length_property::<SecurityChoiceV37>(payload),
                HandshakePduHint::SecurityChoiceV33 => assert_consumed_equal_frame_length_property::<SecurityChoiceV33>(payload),
                HandshakePduHint::SecurityResultV38 => assert_consumed_equal_frame_length_property::<SecurityResultV38>(payload),
                HandshakePduHint::SecurityResultV33 => assert_consumed_equal_frame_length_property::<SecurityResultV33>(payload),
                HandshakePduHint::ClientInit => assert_consumed_equal_frame_length_property::<ClientInit>(payload),
                HandshakePduHint::ServerInit => assert_consumed_equal_frame_length_property::<ServerInit>(payload),
            }
        } else if ironvnc_pdu::hint_is::<MandatoryClientMessageHint>(hint) {
            assert_consumed_equal_frame_length_property::<MandatoryClientMessage>(payload);
        } else {
            panic!("Unexpected PDU hint type ({hint:?})");
        }
    })
}

fn assert_amount_wrote_equal_frame_length_property<T>(message: T)
where
    T: core::fmt::Debug + PduEncode + PartialEq,
{
    let expected_frame_length = message.frame_length();

    let mut dst = BytesMut::new();
    message.encode(&mut dst).expect("message payload");

    assert_eq!(dst.len(), expected_frame_length);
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
}
