use ironrealvnc_pdu::rsa_aes::{
    ChallengeExchange, CredentialsSubtype, HashExchange, PublicKeyExchange, RsaAesMessage, RsaAesMessagePduHint,
    RsaAesPduHint,
};
use ironrealvnc_pdu_generators::any_payload;
use ironvnc_pdu::test_asserts::{assert_decode_encode_round_trip_property, assert_encode_decode_round_trip_property};
use proptest::prelude::*;

macro_rules! encode_decode_round_trip_tests {
    ($( $generator_name:ident ; )+) => {
        $(
            #[test]
            fn $generator_name() {
                proptest!(|(message in ironrealvnc_pdu_generators::$generator_name())| {
                    assert_encode_decode_round_trip_property(message);
                })
            }
        )+
    };
}

encode_decode_round_trip_tests! {
    public_key_exchange;
    challenge_exchange;
    hash_exchange;
    credentials_subtype;
    rsa_aes_message;
}

#[test]
fn decode_encode_round_trip() {
    proptest!(|((hint, payload) in any_payload())| {
        if let Some(hint) = ironvnc_pdu::hint_downcast::<RsaAesPduHint>(hint).copied() {
            match hint {
                RsaAesPduHint::PublicKey => assert_decode_encode_round_trip_property::<PublicKeyExchange>(&payload),
                RsaAesPduHint::Challenge => assert_decode_encode_round_trip_property::<ChallengeExchange>(&payload),
                RsaAesPduHint::Hash => assert_decode_encode_round_trip_property::<HashExchange>(&payload),
                RsaAesPduHint::Credentials => assert_decode_encode_round_trip_property::<CredentialsSubtype>(&payload),
            }
        } else if ironvnc_pdu::hint_is::<RsaAesMessagePduHint>(hint) {
            assert_decode_encode_round_trip_property::<RsaAesMessage>(&payload);
        }  else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}
