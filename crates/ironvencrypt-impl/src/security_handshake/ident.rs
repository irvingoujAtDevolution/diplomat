use alloc::string::String;
use core::any::Any;

use ironvencrypt_pdu::{VeNCryptIdentCredentials, VeNCryptSecuritySubtype};
use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt as _, ConnectorResult, NextFrameInfo, SecurityHandshake, Sequence, State,
};
use ironvnc_core::{Encode as _, WriteBuf};

use crate::security_handshake::VeNCryptAuthIdentity;

#[derive(Debug, Default)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
enum VeNCryptIdentState {
    #[default]
    Credentials,
    Final,
}

impl State for VeNCryptIdentState {
    fn name(&self) -> &'static str {
        match &self {
            VeNCryptIdentState::Credentials => "Credentials",
            VeNCryptIdentState::Final => "Final",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, VeNCryptIdentState::Final)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VeNCryptIdentSecurityHandshake {
    username: String,
    state: VeNCryptIdentState,
}

impl VeNCryptIdentSecurityHandshake {
    pub fn try_new(identity: VeNCryptAuthIdentity) -> ConnectorResult<Self> {
        let username = identity
            .username
            .ok_or_else(|| ConnectorError::bad_credentials("username is required for VeNCrypt Ident authentication"))?;

        Ok(Self {
            username,
            state: VeNCryptIdentState::default(),
        })
    }
}

impl Sequence for VeNCryptIdentSecurityHandshake {
    fn step(&mut self, _input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        match &self.state {
            VeNCryptIdentState::Credentials => {
                let written = VeNCryptIdentCredentials {
                    username: self.username.as_str().into(),
                }
                .encode_buf(output)
                .map_err(ConnectorError::payload)?;

                self.state = VeNCryptIdentState::Final;

                Ok(written)
            }
            VeNCryptIdentState::Final => Err(ConnectorError::general("ident authentication has finished")),
        }
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        None
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake<VeNCryptSecuritySubtype> for VeNCryptIdentSecurityHandshake {
    fn security_type(&self) -> VeNCryptSecuritySubtype {
        VeNCryptSecuritySubtype::Ident
    }
}
