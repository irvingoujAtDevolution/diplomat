use alloc::boxed::Box;
use alloc::vec::Vec;

use ironvnc_pdu::handshake::SecurityType;

use super::{DhAuthIdentity, DhAuthenticationState, DhSecurityHandshake, SecurityHandshake};
use crate::decryptor::Decryptor;
use crate::encryptor::Encryptor;
use crate::{Error, NextFrameInfo, Sequence, State};

pub type AskToObserveState = DhAuthenticationState;
pub type AskToObserveAuthIdentity = DhAuthIdentity;

#[derive(Clone, Debug)]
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
    fn step(&mut self, input: &[u8], output: &mut Vec<u8>) -> Result<usize, Error> {
        self.dh.step(input, output)
    }

    fn next_frame_info(&self, bytes: &[u8]) -> NextFrameInfo {
        self.dh.next_frame_info(bytes)
    }

    fn state(&self) -> &dyn State {
        self.dh.state()
    }
}

impl SecurityHandshake for AskToObserveSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::ASK_TO_OBSERVE
    }

    fn boxed_clone(&self) -> Box<dyn SecurityHandshake> {
        Box::new(self.clone())
    }

    fn encryptor(&self) -> Result<Box<dyn Encryptor>, Error> {
        self.dh.encryptor()
    }

    fn decryptor(&self) -> Result<Box<dyn Decryptor>, Error> {
        self.dh.decryptor()
    }
}
