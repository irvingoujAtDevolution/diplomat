use ironrealvnc_pdu::rsa_aes::{
    ChallengeExchange, CredentialsSubtype, HashExchange, PublicKeyExchange, RsaAesMessage, RsaAesMessagePduHint,
    RsaAesPduHint,
};
use ironvnc_testsuite_core::{assert_decode_encode_round_trip_property, encode_decode_round_trip_tests, realvnc};
use proptest::prelude::*;

encode_decode_round_trip_tests! {
    generator_module: realvnc,
    public_key_exchange;
    challenge_exchange;
    hash_exchange;
    credentials_subtype;
    rsa_aes_message;
}

#[test]
fn decode_encode_round_trip() {
    proptest!(|((hint, payload) in realvnc::any_payload())| {
        if let Some(hint) = ironvnc_core::hint_downcast::<RsaAesPduHint>(hint).copied() {
            match hint {
                RsaAesPduHint::PublicKey => assert_decode_encode_round_trip_property::<PublicKeyExchange<'_>>(&payload),
                RsaAesPduHint::Challenge => assert_decode_encode_round_trip_property::<ChallengeExchange<'_>>(&payload),
                RsaAesPduHint::Hash => assert_decode_encode_round_trip_property::<HashExchange>(&payload),
                RsaAesPduHint::Credentials => assert_decode_encode_round_trip_property::<CredentialsSubtype>(&payload),
            }
        } else if ironvnc_core::hint_is::<RsaAesMessagePduHint>(hint) {
            assert_decode_encode_round_trip_property::<RsaAesMessage<'_>>(&payload);
        }  else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}
