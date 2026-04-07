use ironultravnc_pdu::mslogon2::{
    MSLOGON_ENCRYPTED_PASSWORD_SIZE, MSLOGON_ENCRYPTED_USERNAME_SIZE, MsLogon2DhChallenge, MsLogon2Response,
};
use proptest::arbitrary::StrategyFor;
use proptest::prelude::any;
use proptest::strategy::Strategy;

pub fn mslogon2_dh_challenge() -> impl Strategy<Value = MsLogon2DhChallenge> {
    (
        proptest::array::uniform8(any::<u8>()),
        proptest::array::uniform8(any::<u8>()),
        proptest::array::uniform8(any::<u8>()),
    )
        .prop_map(|(generator, modulus, public_value)| MsLogon2DhChallenge {
            generator,
            modulus,
            public_value,
        })
}

pub fn mslogon2_response() -> impl Strategy<Value = MsLogon2Response> {
    (
        proptest::array::uniform8(any::<u8>()),
        proptest::array::uniform::<StrategyFor<u8>, MSLOGON_ENCRYPTED_USERNAME_SIZE>(any::<u8>()),
        proptest::array::uniform::<StrategyFor<u8>, MSLOGON_ENCRYPTED_PASSWORD_SIZE>(any::<u8>()),
    )
        .prop_map(
            |(public_value, encrypted_username, encrypted_password)| MsLogon2Response {
                public_value,
                encrypted_username,
                encrypted_password,
            },
        )
}
