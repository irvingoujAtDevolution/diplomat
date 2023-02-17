//! Messages specific to a certain security type

pub struct VncAuthenticationChallenge {
    pub challenge: [u8; 16],
}

pub struct VncAuthenticationResponse {
    pub response: [u8; 16],
}

// TODO: other security types…
// NOTE: "exotic" security types should go into a separate "extension" crate
