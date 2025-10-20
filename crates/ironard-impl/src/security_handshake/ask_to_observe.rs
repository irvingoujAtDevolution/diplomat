use ironvnc_connector::{
    AuthenticatedData, ConnectorResult, NextFrameInfo, SecurityHandshake, Sequence, ServerInitDecoder, State,
};
use ironvnc_core::{SecurityType, WriteBuf};
use ironvnc_rfbext_impl::{DhAuthIdentity, DhAuthenticationState, DhSecurityHandshake};

use crate::security_handshake::server_init::ArdServerInitDecoder;

pub type AskToObserveState = DhAuthenticationState;
pub type AskToObserveAuthIdentity = DhAuthIdentity;

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct AskToObserveSecurityHandshake {
    dh: DhSecurityHandshake,
}

impl AskToObserveSecurityHandshake {
    pub fn new(auth_identity: AskToObserveAuthIdentity) -> Self {
        Self {
            dh: DhSecurityHandshake::new(auth_identity),
        }
    }
}

impl Sequence for AskToObserveSecurityHandshake {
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

impl SecurityHandshake<SecurityType> for AskToObserveSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::ARD_ASK_TO_OBSERVE
    }

    fn authenticated_data(&self) -> Option<AuthenticatedData> {
        self.dh.authenticated_data()
    }

    fn server_init_decoder(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(ArdServerInitDecoder)
    }
}
