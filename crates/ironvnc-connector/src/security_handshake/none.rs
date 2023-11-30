use ironvnc_pdu::handshake::SecurityType;
use ironvnc_pdu::write_buf::WriteBuf;

use super::SecurityHandshake;
use crate::client::GenericAuthIdentity;
use crate::{Error, NextFrameInfo, Sequence, State};

#[derive(Copy, Clone, Debug)]
pub struct NoSecurityHandshake;

impl NoSecurityHandshake {
    pub fn new(_auth_identity: &mut GenericAuthIdentity) -> Self {
        Self
    }
}

impl Sequence for NoSecurityHandshake {
    fn step(&mut self, _: &[u8], _: &mut WriteBuf) -> Result<usize, Error> {
        Err(Error::new("no security handshake expected"))
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        None
    }

    fn state(&self) -> &dyn State {
        &()
    }
}

impl SecurityHandshake<SecurityType> for NoSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::NONE
    }
}
