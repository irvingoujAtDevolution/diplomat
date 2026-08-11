use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptIdentCredentials, VeNCryptPduHint, VeNCryptPlainCredentials,
    VeNCryptProtocolVersion, VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
};
use ironvnc_testsuite_core::{assert_decode_encode_round_trip_property, encode_decode_round_trip_tests, vencrypt};
use proptest::prelude::*;

encode_decode_round_trip_tests! {
    generator_module: vencrypt,
    vencrypt_protocol_version;
    vencrypt_acknowledgment;
    vencrypt_security_type;
    vencrypt_security_list;
    vencrypt_plain;
    vencrypt_ident;
}

#[test]
fn decode_encode_round_trip() {
    proptest!(|((hint, payload) in vencrypt::any_payload())| {
        if let Some(hint) = ironvnc_core::hint_downcast::<VeNCryptPduHint>(hint).copied() {
            match hint {
                VeNCryptPduHint::ProtocolVersion => assert_decode_encode_round_trip_property::<VeNCryptProtocolVersion>(&payload),
                VeNCryptPduHint::Acknowledgment => assert_decode_encode_round_trip_property::<VeNCryptAcknowledgment>(&payload),
                VeNCryptPduHint::SecuritySubtype => assert_decode_encode_round_trip_property::<VeNCryptSecuritySubtype>(&payload),
                VeNCryptPduHint::SecuritySubtypeList => assert_decode_encode_round_trip_property::<VeNCryptSecuritySubtypeList>(&payload),
                VeNCryptPduHint::VeNCryptPlain => assert_decode_encode_round_trip_property::<VeNCryptPlainCredentials<'_>>(&payload),
                VeNCryptPduHint::VeNCryptIdent => assert_decode_encode_round_trip_property::<VeNCryptIdentCredentials<'_>>(&payload),
            }
        }
        else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}
