use ironvnc_pdu::security::{
    DhChallenge, DhResponse, MsLogon2DhChallenge, MsLogon2Response, VncAuthenticationChallenge,
    VncAuthenticationResponse, DH_CREDENTIALS_LEN, MSLOGON_ENCRYPTED_PASSWORD_SIZE, MSLOGON_ENCRYPTED_USERNAME_SIZE,
};
use proptest::collection::vec;
use proptest::prelude::{any, prop};
use proptest::prop_compose;
use proptest::strategy::Strategy;

pub fn vnc_authentication_challenge() -> impl Strategy<Value = VncAuthenticationChallenge> {
    proptest::array::uniform16(any::<u8>()).prop_map(|challenge| VncAuthenticationChallenge { challenge })
}

pub fn vnc_authentication_response() -> impl Strategy<Value = VncAuthenticationResponse> {
    proptest::array::uniform16(any::<u8>()).prop_map(|response| VncAuthenticationResponse { response })
}

prop_compose! {
    pub fn dh_challenge()
        (key_size in 0..16_384_usize)
        (
            generator in prop::num::u16::ANY.no_shrink(),
            prime_modulus in vec(any::<u8>(), key_size),
            public_value in vec(any::<u8>(), key_size),
        ) -> DhChallenge<'static> {
        DhChallenge {
            generator,
            prime_modulus: prime_modulus.into(),
            public_value: public_value.into(),
        }
    }
}

prop_compose! {
    pub fn dh_response()
        (key_size in 0..16_384_usize)
        (
            encrypted_credentials in vec(any::<u8>(), DH_CREDENTIALS_LEN),
            client_public_key in vec(any::<u8>(), key_size),
        ) -> DhResponse<'static> {
        DhResponse {
            encrypted_credentials: encrypted_credentials.into(),
            client_public_key: client_public_key.into(),
        }
    }
}

prop_compose! {
    pub fn mslogon2_dh_challenge()
        (
            generator in proptest::array::uniform8(any::<u8>()),
            modulus in proptest::array::uniform8(any::<u8>()),
            public_value in proptest::array::uniform8(any::<u8>()),
        ) -> MsLogon2DhChallenge {
        MsLogon2DhChallenge {
            generator,
            modulus,
            public_value,
        }
    }
}

prop_compose! {
    pub fn mslogon2_response()
        (
            public_value in proptest::array::uniform8(any::<u8>()),
            encrypted_username in vec(any::<u8>(), MSLOGON_ENCRYPTED_USERNAME_SIZE),
            encrypted_password in  vec(any::<u8>(), MSLOGON_ENCRYPTED_PASSWORD_SIZE),
        ) -> MsLogon2Response {
        MsLogon2Response {
            public_value,
            encrypted_username: encrypted_username.try_into().unwrap(),
            encrypted_password: encrypted_password.try_into().unwrap(),
        }
    }
}
