use alloc::boxed::Box;
use alloc::vec::Vec;

use ironvnc_pdu::handshake::SecurityType;

use crate::client::{GenericAuthIdentity, SecurityHandshake};
use crate::{Error, NextFrameInfo, Sequence, State};

#[derive(Copy, Clone, Debug)]
pub struct NoSecurityHandshake;

impl NoSecurityHandshake {
    pub fn new(_auth_identity: GenericAuthIdentity) -> Self {
        Self
    }
}

impl Sequence for NoSecurityHandshake {
    fn step(&mut self, _: &[u8], _: &mut Vec<u8>) -> Result<usize, Error> {
        Err(Error::new("no security handshake expected"))
    }

    fn next_frame_info(&self, _: &[u8]) -> NextFrameInfo {
        NextFrameInfo::Unexpected
    }

    fn state(&self) -> &dyn State {
        &()
    }
}

impl SecurityHandshake for NoSecurityHandshake {
    fn boxed_clone(&self) -> Box<dyn SecurityHandshake> {
        Box::new(Self)
    }

    fn security_type(&self) -> SecurityType {
        SecurityType::NONE
    }
}
