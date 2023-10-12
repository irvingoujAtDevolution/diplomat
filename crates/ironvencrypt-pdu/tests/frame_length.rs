use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptPduHint, VeNCryptPlainCredentials, VeNCryptProtocolVersion,
    VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
};
use ironvencrypt_pdu_generators::any_payload;
use ironvnc_pdu::test_asserts::{
    assert_amount_wrote_equal_frame_length_property, assert_consumed_equal_frame_length_property,
};
use proptest::prelude::*;

macro_rules! frame_length_tests {
    ($( $generator_name:ident; )+) => {
        $(
            #[test]
            fn $generator_name() {
                proptest!(|(message in ironvencrypt_pdu_generators::$generator_name())| {
                    assert_amount_wrote_equal_frame_length_property(message);
                })
            }
        )+
    };
}

frame_length_tests! {
    vencrypt_protocol_version;
    vencrypt_acknowledgment;
    vencrypt_security_type;
    vencrypt_security_list;
    vencrypt_plain;
}

#[test]
fn consume_as_much_as_advertised() {
    proptest!(|((hint, payload) in any_payload())| {
        if let Some(hint) = ironvnc_pdu::hint_downcast::<VeNCryptPduHint>(hint).copied() {
            match hint {
                VeNCryptPduHint::ProtocolVersion => assert_consumed_equal_frame_length_property::<VeNCryptProtocolVersion>(&payload),
                VeNCryptPduHint::Acknowledgment => assert_consumed_equal_frame_length_property::<VeNCryptAcknowledgment>(&payload),
                VeNCryptPduHint::SecuritySubtype => assert_consumed_equal_frame_length_property::<VeNCryptSecuritySubtype>(&payload),
                VeNCryptPduHint::SecuritySubtypeList => assert_consumed_equal_frame_length_property::<VeNCryptSecuritySubtypeList>(&payload),
                VeNCryptPduHint::VeNCryptPlain => assert_consumed_equal_frame_length_property::<VeNCryptPlainCredentials>(&payload),
            }
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}
