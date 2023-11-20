use ironultravnc_pdu::mslogon2::{
    MsLogon2DhChallenge, MsLogon2Response, MSLOGON_ENCRYPTED_PASSWORD_SIZE, MSLOGON_ENCRYPTED_USERNAME_SIZE,
};
use proptest::collection::vec;
use proptest::prelude::any;
use proptest::prop_compose;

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
