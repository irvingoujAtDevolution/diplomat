use alloc::string::String;
use core::any::Any;

use ironvencrypt_pdu::{VeNCryptPlainCredentials, VeNCryptSecuritySubtype};
use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt as _, ConnectorResult, NextFrameInfo, SecurityHandshake, Sequence, State,
};
use ironvnc_core::{Encode as _, Secret, WriteBuf};

use crate::security_handshake::VeNCryptAuthIdentity;

#[derive(Debug, Default)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
enum VeNCryptPlainState {
    #[default]
    Credentials,
    Final,
}

impl State for VeNCryptPlainState {
    fn name(&self) -> &'static str {
        match &self {
            VeNCryptPlainState::Credentials => "Credentials",
            VeNCryptPlainState::Final => "Final",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, VeNCryptPlainState::Final)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VeNCryptPlainSecurityHandshake {
    username: String,
    password: Secret<String>,
    state: VeNCryptPlainState,
}

impl VeNCryptPlainSecurityHandshake {
    pub fn try_new(identity: VeNCryptAuthIdentity) -> ConnectorResult<Self> {
        let VeNCryptAuthIdentity { username, password } = identity;
        let username = username
            .ok_or_else(|| ConnectorError::bad_credentials("username is required for VeNCrypt Plain authentication"))?;
        let password = password
            .ok_or_else(|| ConnectorError::bad_credentials("password is required for VeNCrypt Plain authentication"))?;

        Ok(Self {
            username,
            password,
            state: VeNCryptPlainState::default(),
        })
    }
}

impl Sequence for VeNCryptPlainSecurityHandshake {
    fn step(&mut self, _input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        match &self.state {
            VeNCryptPlainState::Credentials => {
                let written = VeNCryptPlainCredentials {
                    username: self.username.as_str().into(),
                    password: self.password.as_ref().as_str().into(),
                }
                .encode_buf(output)
                .map_err(ConnectorError::payload)?;

                self.state = VeNCryptPlainState::Final;

                Ok(written)
            }
            VeNCryptPlainState::Final => Err(ConnectorError::general("VeNCrypt Plain authentication has finished")),
        }
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match &self.state {
            VeNCryptPlainState::Credentials => None,
            VeNCryptPlainState::Final => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake<VeNCryptSecuritySubtype> for VeNCryptPlainSecurityHandshake {
    fn security_type(&self) -> VeNCryptSecuritySubtype {
        VeNCryptSecuritySubtype::Plain
    }
}
