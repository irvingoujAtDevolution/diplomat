use core::any::Any;

use irontightvnc_pdu::{TightSecuritySubtype, TightUnixLoginCredentials};
use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt, ConnectorResult, NextFrameInfo, SecurityHandshake, Sequence, ServerInitDecoder,
    State,
};
use ironvnc_core::{Encode, WriteBuf};

use crate::{TightAuthIdentity, TightServerInitDecoder};

#[derive(Debug, Default)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub(super) enum TightUnixLoginAuthState {
    #[default]
    Credentials,
    Final,
}

impl State for TightUnixLoginAuthState {
    fn name(&self) -> &'static str {
        match self {
            TightUnixLoginAuthState::Credentials => "Credentials",
            TightUnixLoginAuthState::Final => "Final",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, TightUnixLoginAuthState::Final)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub(super) struct TightUnixLoginSecurityHandshake {
    auth_identity: TightAuthIdentity,
    state: TightUnixLoginAuthState,
}

impl TightUnixLoginSecurityHandshake {
    pub(super) fn new(auth_identity: TightAuthIdentity) -> Self {
        Self {
            auth_identity,
            state: TightUnixLoginAuthState::default(),
        }
    }
}

impl Sequence for TightUnixLoginSecurityHandshake {
    fn step(&mut self, _input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        match &self.state {
            TightUnixLoginAuthState::Credentials => {
                let written = TightUnixLoginCredentials {
                    username: self.auth_identity.username.as_str().into(),
                    password: self.auth_identity.password.as_ref().as_str().into(),
                }
                .encode_buf(output)
                .map_err(ConnectorError::payload)?;

                self.state = TightUnixLoginAuthState::Final;

                Ok(written)
            }
            TightUnixLoginAuthState::Final => {
                Err(ConnectorError::general("Tight Unix Login Authentication has finished"))
            }
        }
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match self.state {
            TightUnixLoginAuthState::Credentials => None,
            TightUnixLoginAuthState::Final => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake<TightSecuritySubtype> for TightUnixLoginSecurityHandshake {
    fn security_type(&self) -> TightSecuritySubtype {
        TightSecuritySubtype::UNIX_LOGIN_AUTHENTICATION
    }

    fn server_init_decoder(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(TightServerInitDecoder)
    }
}
