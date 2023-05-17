use alloc::boxed::Box;
use alloc::vec::Vec;

use ironvnc_pdu::handshake::SecurityType;

use super::{DhAuthIdentity, DhAuthenticationState, DhSecurityHandshake, SecurityHandshake};
use crate::decryptor::Decryptor;
use crate::encryptor::Encryptor;
use crate::{Error, NextFrameInfo, Sequence, State};

pub type AskToControlState = DhAuthenticationState;
pub type AskToControlAuthIdentity = DhAuthIdentity;

#[derive(Clone, Debug)]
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

impl SecurityHandshake for AskToControlSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::ASK_TO_CONTROL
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
