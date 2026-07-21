use alloc::boxed::Box;

use ironvnc_connector::{
    ConnectorResult, NextFrameInfo, SecurityHandshake, Sequence, ServerRsaPublicKey, State, TransportUpgrade,
    TransportUpgradeTypeContext,
};
use ironvnc_core::{SecurityType, WriteBuf};

use super::Ra2Context;
use crate::security_handshake::{RsaAesNeAuthIdentity, RsaAesNeSecurityHandshake};

#[derive(Debug)]
pub struct Ra2TransportUpgradeType {
    ra2_context: Option<Ra2Context>,
}

impl TransportUpgrade for Ra2TransportUpgradeType {
    fn security_type(&self) -> SecurityType {
        SecurityType::RSA_AES
    }

    fn context(&mut self) -> Option<Box<dyn TransportUpgradeTypeContext>> {
        // Take (not clone) the context: it holds the session's AES-EAX nonce counters, so handing
        // out two copies would reuse nonces. A second call therefore yields `None`.
        self.ra2_context.take().map(|context| {
            let context: Box<dyn TransportUpgradeTypeContext> = Box::new(context);
            context
        })
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct RsaAesSecurityHandshake {
    pub handshake: RsaAesNeSecurityHandshake,
}

impl RsaAesSecurityHandshake {
    pub fn new(auth: RsaAesNeAuthIdentity) -> ConnectorResult<Self> {
        Ok(Self {
            handshake: RsaAesNeSecurityHandshake::new(auth)?,
        })
    }
}

impl Sequence for RsaAesSecurityHandshake {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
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

    fn transport_upgrade_type(&mut self) -> Option<Box<dyn TransportUpgrade>> {
        if self.handshake.state().is_terminal() {
            Some(Box::new(Ra2TransportUpgradeType {
                ra2_context: self.handshake.take_ra2_context(),
            }))
        } else {
            None
        }
    }

    fn pending_server_key(&self) -> Option<ServerRsaPublicKey> {
        self.handshake.pending_server_key()
    }

    fn approve_server_key(&mut self) {
        self.handshake.approve_server_key();
    }
}
