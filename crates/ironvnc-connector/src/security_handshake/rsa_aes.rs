use ironvnc_core::{SecurityType, WriteBuf};

use crate::security_handshake::{
    RsaAesNeAuthIdentity, RsaAesNeSecurityHandshake, SecurityHandshake, TransportUpgradeType,
};
use crate::{Error, NextFrameInfo, Sequence, State};

// TODO(@CBenoit): move to ironrealvnc-impl

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct RsaAesSecurityHandshake {
    handshake: RsaAesNeSecurityHandshake,
}

impl RsaAesSecurityHandshake {
    pub fn new(auth: RsaAesNeAuthIdentity) -> Result<Self, Error> {
        Ok(Self {
            handshake: RsaAesNeSecurityHandshake::new(auth)?,
        })
    }
}

impl Sequence for RsaAesSecurityHandshake {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> Result<usize, Error> {
        self.handshake.step(input, output)
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        self.handshake.next_frame_info()
    }

    fn state(&self) -> &dyn State {
        self.handshake.state()
    }
}

impl SecurityHandshake<SecurityType> for RsaAesSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::RSA_AES
    }

    fn transport_upgrade_type(&mut self) -> Option<TransportUpgradeType> {
        if self.handshake.state().is_terminal() {
            Some(TransportUpgradeType::RA2(self.handshake.take_ra2_context()))
        } else {
            None
        }
    }
}
