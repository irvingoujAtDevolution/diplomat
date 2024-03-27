mod mslogon2;

use ironultravnc_pdu::mslogon2::{MsLogon2DhChallenge, MsLogon2Response};
use ironultravnc_pdu::UltraAuthRepeat;
use ironvnc_core::{Hint, StaticHint as _};
use proptest::prelude::{Just, Strategy};
use proptest::prop_oneof;

use crate::rfb::payload;

#[rustfmt::skip]
pub use mslogon2::{mslogon2_dh_challenge, mslogon2_response};

pub fn any_payload() -> impl Strategy<Value = (&'static dyn Hint, Vec<u8>)> {
    prop_oneof![
        payload(mslogon2_dh_challenge()).prop_map(|(_, payload)| (MsLogon2DhChallenge::HINT, payload)),
        payload(mslogon2_response()).prop_map(|(_, payload)| (MsLogon2Response::HINT, payload)),
        payload(ultra_auth_repeat()).prop_map(|(_, payload)| (UltraAuthRepeat::HINT, payload)),
    ]
    .no_shrink()
}

pub fn ultra_auth_repeat() -> impl Strategy<Value = UltraAuthRepeat> {
    Just(UltraAuthRepeat)
}
