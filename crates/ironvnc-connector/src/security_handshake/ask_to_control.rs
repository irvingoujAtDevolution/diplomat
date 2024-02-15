use ironvnc_core::{SecurityType, WriteBuf};

// TODO(@CBenoit): move to `ironard-impl`
use super::{AuthenticatedData, DhAuthIdentity, DhAuthenticationState, DhSecurityHandshake, SecurityHandshake};
use crate::{Error, NextFrameInfo, Sequence, State};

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

impl SecurityHandshake<SecurityType> for AskToControlSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::ARD_ASK_TO_CONTROL
    }

    fn authenticated_data(&self) -> Option<AuthenticatedData> {
        self.dh.authenticated_data()
    }
}
