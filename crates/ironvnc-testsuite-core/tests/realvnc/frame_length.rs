use ironrealvnc_pdu::rsa_aes::{
    ChallengeExchange, CredentialsSubtype, HashExchange, PublicKeyExchange, RsaAesMessage, RsaAesMessagePduHint,
    RsaAesPduHint,
};
use ironvnc_testsuite_core::{assert_consumed_equal_frame_length_property, frame_length_tests, realvnc};
use proptest::prelude::*;

frame_length_tests! {
    generator_module: realvnc,
    public_key_exchange;
    challenge_exchange;
    hash_exchange;
    credentials_subtype;
    rsa_aes_message;
}

#[test]
fn consume_as_much_as_advertised() {
    proptest!(|((hint, payload) in realvnc::any_payload())| {
        if let Some(hint) = ironvnc_core::hint_downcast::<RsaAesPduHint>(hint).copied() {
            match hint {
                RsaAesPduHint::PublicKey => assert_consumed_equal_frame_length_property::<PublicKeyExchange<'_>>(&payload),
                RsaAesPduHint::Challenge => assert_consumed_equal_frame_length_property::<ChallengeExchange<'_>>(&payload),
                RsaAesPduHint::Hash => assert_consumed_equal_frame_length_property::<HashExchange>(&payload),
                RsaAesPduHint::Credentials => assert_consumed_equal_frame_length_property::<CredentialsSubtype>(&payload),
            }
        } else if ironvnc_core::hint_is::<RsaAesMessagePduHint>(hint) {
            assert_consumed_equal_frame_length_property::<RsaAesMessage<'_>>(&payload);
        }  else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}
