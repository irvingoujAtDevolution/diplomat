use alloc::vec::Vec;
use core::any::Any;

use ironvencrypt_pdu::{VeNCryptPlainCredentials, VeNCryptSecuritySubtype};
use ironvnc_pdu::PduEncode;

use crate::security_handshake::vencrypt::VeNCryptSubtypeSecurityHandshake;
use crate::security_handshake::VeNCryptAuthIdentity;
use crate::{Error, NextFrameInfo, Sequence, State};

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
    identity: VeNCryptAuthIdentity,
    state: VeNCryptPlainState,
}

impl VeNCryptPlainSecurityHandshake {
    pub fn new(identity: VeNCryptAuthIdentity) -> Self {
        Self {
            identity,
            state: VeNCryptPlainState::default(),
        }
    }
}

impl Sequence for VeNCryptPlainSecurityHandshake {
    fn step(&mut self, _: &[u8], output: &mut Vec<u8>) -> Result<usize, Error> {
        match &self.state {
            VeNCryptPlainState::Credentials => {
                let credentials = VeNCryptPlainCredentials {
                    username: self.identity.username.as_str().into(),
                    password: self.identity.password.as_ref().as_str().into(),
                };

                output.resize(credentials.frame_length(), 0);
                credentials.encode(output)?;

                self.state = VeNCryptPlainState::Final;
                Ok(credentials.frame_length())
            }
            VeNCryptPlainState::Final => Err(Error::new("VeNCrypt Plain authentication has finished")),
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

impl VeNCryptSubtypeSecurityHandshake for VeNCryptPlainSecurityHandshake {
    fn security_type(&self) -> VeNCryptSecuritySubtype {
        VeNCryptSecuritySubtype::Plain
    }
}
