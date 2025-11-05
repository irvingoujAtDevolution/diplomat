use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt as _, ConnectorResult, GenericAuthIdentity, NextFrameInfo, SecurityHandshake,
    Sequence, State,
};
use ironvnc_core::{SecurityType, WriteBuf};

#[derive(Copy, Clone, Debug)]
pub struct NoSecurityHandshake;

impl NoSecurityHandshake {
    pub fn new(_auth_identity: &mut GenericAuthIdentity) -> Self {
        Self
    }
}

impl Sequence for NoSecurityHandshake {
    fn step(&mut self, _: &[u8], _: &mut WriteBuf) -> ConnectorResult<usize> {
        Err(ConnectorError::general("no security handshake expected"))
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
