use ironrealvnc_pdu::rsa_aes::{
    ChallengeExchange, CredentialsRequirement, CredentialsSubtype, HashExchange, OwnedChallengeExchange,
    OwnedPublicKeyExchange, OwnedRsaAesMessage, PublicKeyExchange, RsaAesMessage,
};
use ironvnc_core::{Hint, StaticHint as _};
use proptest::collection::vec;
use proptest::num;
use proptest::prelude::*;

use crate::rfb::payload;

pub fn any_payload() -> impl Strategy<Value = (&'static dyn Hint, Vec<u8>)> {
    prop_oneof![
        payload(public_key_exchange()).prop_map(|(_, payload)| (PublicKeyExchange::HINT, payload)),
        payload(challenge_exchange()).prop_map(|(_, payload)| (ChallengeExchange::HINT, payload))
    ]
    .no_shrink()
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
            challenge in vec(num::u8::ANY, usize::from(size))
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

pub fn credentials_subtype() -> impl Strategy<Value = CredentialsSubtype> {
    prop_oneof![
        Just(CredentialsRequirement::UsernamePassword),
        Just(CredentialsRequirement::Password)
    ]
    .prop_map(|subtype| CredentialsSubtype { subtype })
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
