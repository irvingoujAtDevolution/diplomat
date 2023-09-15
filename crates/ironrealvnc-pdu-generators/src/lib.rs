use ironrealvnc_pdu::rsa_aes::{
    ChallengeExchange, CredentialsRequirement, CredentialsSubtype, HashExchange, OwnedChallengeExchange,
    OwnedPublicKeyExchange, OwnedRsaAesMessage, PublicKeyExchange, RsaAesMessage,
};
use ironvnc_pdu::{Pdu, PduEncode, PduHint};
use proptest::collection::vec;
use proptest::num;
use proptest::prelude::*;

pub fn any_payload() -> impl Strategy<Value = (&'static dyn PduHint, Vec<u8>)> {
    prop_oneof![
        payload(public_key_exchange()).prop_map(|(_, payload)| (PublicKeyExchange::HINT, payload)),
        payload(challenge_exchange()).prop_map(|(_, payload)| (ChallengeExchange::HINT, payload))
    ]
    .no_shrink()
}

fn payload<M>(message: M) -> impl Strategy<Value = (M::Value, Vec<u8>)>
where
    M: Strategy,
    M::Value: PduEncode,
{
    message.prop_map(|message| {
        let mut buf = Vec::new();
        message.encode_buf(&mut buf).expect("message payload");
        (message, buf)
    })
}

pub fn public_key_exchange() -> impl Strategy<Value = OwnedPublicKeyExchange> {
    (1..100u16)
        .no_shrink()
        .prop_flat_map(|key_length| (Just(key_length), (0..key_length).no_shrink())) // encoding length can be less than modulus size
        .prop_flat_map(|(key_length, exponent_length)| {
            (
                vec(num::u8::ANY, usize::from(key_length)),
                vec(num::u8::ANY, usize::from(exponent_length)),
                Just(vec![0u8; usize::from(key_length - exponent_length)]),
            )
        })
        .prop_flat_map(|(modulus, public_exponent, mut exponent_padding)| {
            exponent_padding.extend_from_slice(&public_exponent); // padding goes first
            Just(PublicKeyExchange {
                modulus: modulus.into(),
                public_exponent: exponent_padding.into(),
            })
        })
}

prop_compose! {
    pub fn challenge_exchange()
        (size in 1..256u16)
        (
            challenge in vec(prop::num::u8::ANY, usize::from(size))
        ) -> OwnedChallengeExchange {
        ChallengeExchange {
            challenge: challenge.into(),
        }
    }
}

prop_compose! {
    pub fn hash_exchange()
    (
        hash in prop::array::uniform20(0u8..),
    ) -> HashExchange {
        HashExchange {
            hash,
        }
    }
}

prop_compose! {
    pub fn credentials_subtype()
    (
        subtype in 1..=2u8,
    ) -> CredentialsSubtype {
        CredentialsSubtype {
            subtype: CredentialsRequirement::try_from(subtype).unwrap()
        }
    }
}

prop_compose! {
    pub fn rsa_aes_message()
    (len in 18..100usize)
    (
        data in vec(num::u8::ANY, len),
    ) -> OwnedRsaAesMessage {
        RsaAesMessage {
            encrypted_message: data.into()
        }
    }
}
