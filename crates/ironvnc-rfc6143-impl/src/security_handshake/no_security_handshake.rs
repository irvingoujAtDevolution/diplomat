use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt, ConnectorResult, GenericAuthIdentity, NextFrameInfo, SecurityHandshake,
    Sequence, ServerInitDecoder, State,
};
use ironvnc_core::{SecurityType, WriteBuf};

use crate::Rfc6143ServerInitDecoder;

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

    fn server_init_decoder(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(Rfc6143ServerInitDecoder)
    }
}
