use core::any::Any;

use ironvencrypt_pdu::{VeNCryptPlainCredentials, VeNCryptSecuritySubtype};
use ironvnc_pdu::write_buf::WriteBuf;
use ironvnc_pdu::PduEncode;

use crate::security_handshake::{SecurityHandshake, VeNCryptAuthIdentity};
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
    fn step(&mut self, _input: &[u8], output: &mut WriteBuf) -> Result<usize, Error> {
        match &self.state {
            VeNCryptPlainState::Credentials => {
                let written = VeNCryptPlainCredentials {
                    username: self.identity.username.as_str().into(),
                    password: self.identity.password.as_ref().as_str().into(),
                }
                .encode_buf(output)?;

                self.state = VeNCryptPlainState::Final;

                Ok(written)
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

impl SecurityHandshake<VeNCryptSecuritySubtype> for VeNCryptPlainSecurityHandshake {
    fn security_type(&self) -> VeNCryptSecuritySubtype {
        VeNCryptSecuritySubtype::Plain
    }
}
