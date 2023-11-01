use alloc::vec::Vec;
use core::any::Any;
use core::mem::take;

use des::cipher::block_padding::NoPadding;
use des::cipher::{BlockEncryptMut, KeyInit};
use des::Des;
use ecb::Encryptor as EcbEncryptor;
use ironvnc_pdu::handshake::SecurityType;
use ironvnc_pdu::security::{VncAuthenticationChallenge, VncAuthenticationResponse};
use ironvnc_pdu::{PduDecode, PduEncode};

use super::SecurityHandshake;
use crate::client::GenericAuthIdentity;
use crate::secret::Secret;
use crate::{Error, NextFrameInfo, Sequence, State};

#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VncAuthenticationAuthIdentity {
    password: Secret<Vec<u8>>,
}

impl VncAuthenticationAuthIdentity {
    pub fn new(password: impl Into<Secret<Vec<u8>>>) -> Self {
        Self {
            password: password.into(),
        }
    }
}

impl TryFrom<&mut GenericAuthIdentity> for VncAuthenticationAuthIdentity {
    type Error = Error;

    fn try_from(auth_identity: &mut GenericAuthIdentity) -> Result<Self, Self::Error> {
        if let Some(password) = auth_identity.password.take() {
            Ok(Self {
                password: password.as_ref().clone().into_bytes().into(),
            })
        } else {
            Err(Error::new("Password is not provided"))
        }
    }
}

#[derive(Copy, Clone, Debug, Default)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum VncAuthenticationState {
    #[default]
    WaitForChallenge,
    Final,
}

impl State for VncAuthenticationState {
    fn name(&self) -> &'static str {
        match self {
            VncAuthenticationState::WaitForChallenge => "WaitForChallenge",
            VncAuthenticationState::Final => "Final",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, VncAuthenticationState::Final)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VncAuthenticationHandshake {
    state: VncAuthenticationState,
    auth_identity: VncAuthenticationAuthIdentity,
}

impl VncAuthenticationHandshake {
    const DES_KEY_LENGTH: usize = 8;

    pub fn new(auth_identity: VncAuthenticationAuthIdentity) -> Self {
        Self {
            state: VncAuthenticationState::WaitForChallenge,
            auth_identity,
        }
    }
}

impl Sequence for VncAuthenticationHandshake {
    fn step(&mut self, input: &[u8], output: &mut Vec<u8>) -> Result<usize, Error> {
        match self.state {
            VncAuthenticationState::WaitForChallenge => {
                let challenge = VncAuthenticationChallenge::decode(input)?;
                let frame_len = challenge.frame_length();

                type DesEcbEnc = EcbEncryptor<Des>;

                let mut key = take(&mut self.auth_identity.password);

                //= https://www.rfc-editor.org/rfc/rfc6143#section-7.2.2
                //# To form the key, the password is truncated to eight characters,
                //# or padded with null bytes on the right.
                key.as_mut().resize(Self::DES_KEY_LENGTH, 0);

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vnc-authentication
                // Note: The lowest bit of each byte is considered the first bit and the highest
                // discarded as parity. This is the reverse order of most implementations of DES so
                // the key may require adjustment to give the expected result.
                //
                // https://stackoverflow.com/a/72519134
                // When you make 8-bytes password from source password, you should reverse order of
                // bits in bytes. For example, "00100111" byte should be reversed into "11100100".
                // You can't pass VNC authentication without this transposition.
                for byte in key.as_mut().iter_mut() {
                    *byte = (*byte).reverse_bits();
                }

                let mut response = challenge.challenge;
                let response_len = response.len();
                let _ = DesEcbEnc::new(key.as_ref().as_slice().into())
                    .encrypt_padded_mut::<NoPadding>(&mut response, response_len)
                    .map_err(|_| Error::new("DES padding error"))?;

                let response = VncAuthenticationResponse { response };

                output.resize(response.frame_length(), 0);
                response.encode(output)?;

                self.state = VncAuthenticationState::Final;

                Ok(frame_len)
            }
            VncAuthenticationState::Final => Err(Error::new("VNC authentication is finished")),
        }
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match self.state {
            VncAuthenticationState::WaitForChallenge => Some(expect_next_frame!(VncAuthenticationChallenge)),
            VncAuthenticationState::Final => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake<SecurityType> for VncAuthenticationHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::VNC_AUTHENTICATION
    }
}
