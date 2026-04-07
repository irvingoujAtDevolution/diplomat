use ironvnc_rfc6143_pdu::security::{
    DH_CREDENTIALS_LEN, DhChallenge, DhResponse, VncAuthenticationChallenge, VncAuthenticationResponse,
};
use proptest::collection::vec;
use proptest::prelude::{any, prop};
use proptest::strategy::Strategy;

pub fn vnc_authentication_challenge() -> impl Strategy<Value = VncAuthenticationChallenge> {
    proptest::array::uniform16(any::<u8>()).prop_map(|challenge| VncAuthenticationChallenge { challenge })
}

pub fn vnc_authentication_response() -> impl Strategy<Value = VncAuthenticationResponse> {
    proptest::array::uniform16(any::<u8>()).prop_map(|response| VncAuthenticationResponse { response })
}

pub fn dh_challenge() -> impl Strategy<Value = DhChallenge<'static>> {
    (0..128usize)
        .prop_flat_map(|key_size| {
            (
                prop::num::u16::ANY.no_shrink(),
                vec(any::<u8>(), key_size),
                vec(any::<u8>(), key_size),
            )
        })
        .prop_map(|(generator, prime_modulus, public_value)| DhChallenge {
            generator,
            prime_modulus: prime_modulus.into(),
            public_value: public_value.into(),
        })
}

pub fn dh_response() -> impl Strategy<Value = DhResponse<'static>> {
    (0..128usize)
        .prop_flat_map(|key_size| (vec(any::<u8>(), DH_CREDENTIALS_LEN), vec(any::<u8>(), key_size)))
        .prop_map(|(encrypted_credentials, client_public_key)| DhResponse {
            encrypted_credentials: encrypted_credentials.into(),
            client_public_key: client_public_key.into(),
        })
}
