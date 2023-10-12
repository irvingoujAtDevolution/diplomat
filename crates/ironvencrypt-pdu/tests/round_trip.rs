use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptPduHint, VeNCryptPlainCredentials, VeNCryptProtocolVersion,
    VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
};
use ironvencrypt_pdu_generators::any_payload;
use ironvnc_pdu::test_asserts::{assert_decode_encode_round_trip_property, assert_encode_decode_round_trip_property};
use proptest::prelude::*;

macro_rules! encode_decode_round_trip_tests {
    ($( $generator_name:ident ; )+) => {
        $(
            #[test]
            fn $generator_name() {
                proptest!(|(message in ironvencrypt_pdu_generators::$generator_name())| {
                    assert_encode_decode_round_trip_property(message);
                })
            }
        )+
    };
}

encode_decode_round_trip_tests! {
    vencrypt_protocol_version;
    vencrypt_acknowledgment;
    vencrypt_security_type;
    vencrypt_security_list;
    vencrypt_plain;
}

#[test]
fn decode_encode_round_trip() {
    proptest!(|((hint, payload) in any_payload())| {
        if let Some(hint) = ironvnc_pdu::hint_downcast::<VeNCryptPduHint>(hint).copied() {
            match hint {
                VeNCryptPduHint::ProtocolVersion => assert_decode_encode_round_trip_property::<VeNCryptProtocolVersion>(&payload),
                VeNCryptPduHint::Acknowledgment => assert_decode_encode_round_trip_property::<VeNCryptAcknowledgment>(&payload),
                VeNCryptPduHint::SecuritySubtype => assert_decode_encode_round_trip_property::<VeNCryptSecuritySubtype>(&payload),
                VeNCryptPduHint::SecuritySubtypeList => assert_decode_encode_round_trip_property::<VeNCryptSecuritySubtypeList>(&payload),
                VeNCryptPduHint::VeNCryptPlain => assert_decode_encode_round_trip_property::<VeNCryptPlainCredentials>(&payload),
            }
        }
        else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}
