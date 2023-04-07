use ironvnc_pdu::security::{VncAuthenticationChallenge, VncAuthenticationResponse};
use proptest::prelude::any;
use proptest::strategy::Strategy;

pub fn vnc_authentication_challenge() -> impl Strategy<Value = VncAuthenticationChallenge> {
    proptest::array::uniform16(any::<u8>()).prop_map(|challenge| VncAuthenticationChallenge { challenge })
}

pub fn vnc_authentication_response() -> impl Strategy<Value = VncAuthenticationResponse> {
    proptest::array::uniform16(any::<u8>()).prop_map(|response| VncAuthenticationResponse { response })
}
