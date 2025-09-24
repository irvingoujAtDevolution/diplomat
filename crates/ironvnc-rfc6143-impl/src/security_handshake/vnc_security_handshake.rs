use alloc::vec::Vec;
use core::any::Any;
use core::mem::take;

use cts::cipher::InOutBuf;
use cts::{EcbCs2, Encrypt, KeyInit};
use des::Des;
use des::cipher::Array;
use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt, ConnectorResult, GenericAuthIdentity, NextFrameInfo, SecurityHandshake,
    Sequence, ServerInitDecoder, State, expect_next_frame,
};
use ironvnc_core::{Decode, Encode, Secret, SecurityType, WriteBuf};
use ironvnc_rfc6143_pdu::security::{VncAuthenticationChallenge, VncAuthenticationResponse};

use crate::Rfc6143ServerInitDecoder;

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
    type Error = ConnectorError;

    fn try_from(auth_identity: &mut GenericAuthIdentity) -> Result<Self, Self::Error> {
        if let Some(password) = auth_identity.password.take() {
            Ok(Self {
                password: password.as_ref().clone().into_bytes().into(),
            })
        } else {
            Err(ConnectorError::bad_credentials("password is not provided"))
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
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        match self.state {
            VncAuthenticationState::WaitForChallenge => {
                let challenge = VncAuthenticationChallenge::decode(input).map_err(ConnectorError::payload)?;

                type DesEcbEnc = EcbCs2<Des>;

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
                let key = Array::try_from(key.as_ref().as_slice())
                    .map_err(|_| ConnectorError::general("failed to create DES key"))?;
                let response_inout = InOutBuf::from(response.as_mut_slice());
                DesEcbEnc::new(&key)
                    .encrypt_inout(response_inout)
                    .map_err(|_| ConnectorError::general("DesEcbEnc encryption failed"))?;

                let written = VncAuthenticationResponse { response }
                    .encode_buf(output)
                    .map_err(ConnectorError::payload)?;

                self.state = VncAuthenticationState::Final;

                Ok(written)
            }
            VncAuthenticationState::Final => Err(ConnectorError::general("VNC authentication is finished")),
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

    fn server_init_decoder(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(Rfc6143ServerInitDecoder)
    }
}
