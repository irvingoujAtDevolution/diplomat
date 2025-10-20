use ironvnc_connector::{
    AuthenticatedData, ConnectorResult, NextFrameInfo, SecurityHandshake, Sequence, ServerInitDecoder, State,
};
use ironvnc_core::{SecurityType, WriteBuf};
use ironvnc_rfbext_impl::{DhAuthIdentity, DhAuthenticationState, DhSecurityHandshake};

use crate::security_handshake::server_init::ArdServerInitDecoder;

pub type AskToControlState = DhAuthenticationState;
pub type AskToControlAuthIdentity = DhAuthIdentity;

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct AskToControlSecurityHandshake {
    dh: DhSecurityHandshake,
}

impl AskToControlSecurityHandshake {
    pub fn new(auth_identity: AskToControlAuthIdentity) -> Self {
        Self {
            dh: DhSecurityHandshake::new(auth_identity),
        }
    }
}

impl Sequence for AskToControlSecurityHandshake {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        self.dh.step(input, output)
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        self.dh.next_frame_info()
    }

    fn state(&self) -> &dyn State {
        self.dh.state()
    }
}

impl SecurityHandshake<SecurityType> for AskToControlSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::ARD_ASK_TO_CONTROL
    }

    fn authenticated_data(&self) -> Option<AuthenticatedData> {
        self.dh.authenticated_data()
    }

    fn server_init_decoder(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(ArdServerInitDecoder)
    }
}
