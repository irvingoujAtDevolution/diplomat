use ironrealvnc_pdu::rsa_aes::{
    ChallengeExchange, CredentialsSubtype, HashExchange, PublicKeyExchange, RsaAesMessage, RsaAesMessagePduHint,
    RsaAesPduHint,
};
use ironrealvnc_pdu_generators::any_payload;
use ironvnc_pdu::test_asserts::*;
use proptest::prelude::*;

macro_rules! frame_length_tests {
    ($( $generator_name:ident; )+) => {
        $(
            #[test]
            fn $generator_name() {
                proptest!(|(message in ironrealvnc_pdu_generators::$generator_name())| {
                    assert_amount_wrote_equal_frame_length_property(message);
                })
            }
        )+
    };
}

frame_length_tests! {
    public_key_exchange;
    challenge_exchange;
    hash_exchange;
    credentials_subtype;
    rsa_aes_message;
}

#[test]
fn consume_as_much_as_advertised() {
    proptest!(|((hint, payload) in any_payload())| {
        if let Some(hint) = ironvnc_pdu::hint_downcast::<RsaAesPduHint>(hint).copied() {
            match hint {
                RsaAesPduHint::PublicKey => assert_consumed_equal_frame_length_property::<PublicKeyExchange>(&payload),
                RsaAesPduHint::Challenge => assert_consumed_equal_frame_length_property::<ChallengeExchange>(&payload),
                RsaAesPduHint::Hash => assert_consumed_equal_frame_length_property::<HashExchange>(&payload),
                RsaAesPduHint::Credentials => assert_consumed_equal_frame_length_property::<CredentialsSubtype>(&payload),
            }
        } else if ironvnc_pdu::hint_is::<RsaAesMessagePduHint>(hint) {
            assert_consumed_equal_frame_length_property::<RsaAesMessage>(&payload);
        }  else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}
