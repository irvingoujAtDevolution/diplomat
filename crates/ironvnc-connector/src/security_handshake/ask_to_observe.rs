use ironvnc_core::{SecurityType, WriteBuf};

use super::{AuthenticatedData, DhAuthIdentity, DhAuthenticationState, DhSecurityHandshake, SecurityHandshake};
use crate::{Error, NextFrameInfo, Sequence, State};

// TODO(@CBenoit): move to `ironard-impl`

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
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> Result<usize, Error> {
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
}
