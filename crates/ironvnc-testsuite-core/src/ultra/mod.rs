mod mslogon2;

use ironultravnc_pdu::mslogon2::{MsLogon2DhChallenge, MsLogon2Response};
use ironvnc_core::{Hint, StaticHint as _};
use proptest::prelude::Strategy;
use proptest::prop_oneof;

use crate::rfb::payload;

#[rustfmt::skip]
pub use mslogon2::{mslogon2_dh_challenge, mslogon2_response};

pub fn any_payload() -> impl Strategy<Value = (&'static dyn Hint, Vec<u8>)> {
    prop_oneof![
        payload(mslogon2_dh_challenge()).prop_map(|(_, payload)| (MsLogon2DhChallenge::HINT, payload)),
        payload(mslogon2_response()).prop_map(|(_, payload)| (MsLogon2Response::HINT, payload)),
    ]
    .no_shrink()
}
