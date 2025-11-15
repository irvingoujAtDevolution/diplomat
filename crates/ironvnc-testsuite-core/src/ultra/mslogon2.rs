use ironultravnc_pdu::mslogon2::{
    MSLOGON_ENCRYPTED_PASSWORD_SIZE, MSLOGON_ENCRYPTED_USERNAME_SIZE, MsLogon2DhChallenge, MsLogon2Response,
};
use proptest::arbitrary::StrategyFor;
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
            encrypted_username in proptest::array::uniform::<StrategyFor<u8>, MSLOGON_ENCRYPTED_USERNAME_SIZE>(any::<u8>()),
            encrypted_password in proptest::array::uniform::<StrategyFor<u8>, MSLOGON_ENCRYPTED_PASSWORD_SIZE>(any::<u8>()),
        ) -> MsLogon2Response {
        MsLogon2Response {
            public_value,
            encrypted_username,
            encrypted_password,
        }
    }
}
