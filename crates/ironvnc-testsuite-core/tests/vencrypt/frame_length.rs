use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptIdentCredentials, VeNCryptPduHint, VeNCryptPlainCredentials,
    VeNCryptProtocolVersion, VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
};
use ironvnc_testsuite_core::{assert_consumed_equal_frame_length_property, frame_length_tests, vencrypt};
use proptest::prelude::*;

frame_length_tests! {
    generator_module: vencrypt,
    vencrypt_protocol_version;
    vencrypt_acknowledgment;
    vencrypt_security_type;
    vencrypt_security_list;
    vencrypt_plain;
    vencrypt_ident;
}

#[test]
fn consume_as_much_as_advertised() {
    proptest!(|((hint, payload) in vencrypt::any_payload())| {
        if let Some(hint) = ironvnc_core::hint_downcast::<VeNCryptPduHint>(hint).copied() {
            match hint {
                VeNCryptPduHint::ProtocolVersion => assert_consumed_equal_frame_length_property::<VeNCryptProtocolVersion>(&payload),
                VeNCryptPduHint::Acknowledgment => assert_consumed_equal_frame_length_property::<VeNCryptAcknowledgment>(&payload),
                VeNCryptPduHint::SecuritySubtype => assert_consumed_equal_frame_length_property::<VeNCryptSecuritySubtype>(&payload),
                VeNCryptPduHint::SecuritySubtypeList => assert_consumed_equal_frame_length_property::<VeNCryptSecuritySubtypeList>(&payload),
                VeNCryptPduHint::VeNCryptPlain => assert_consumed_equal_frame_length_property::<VeNCryptPlainCredentials<'_>>(&payload),
                VeNCryptPduHint::VeNCryptIdent => assert_consumed_equal_frame_length_property::<VeNCryptIdentCredentials<'_>>(&payload),
            }
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}
