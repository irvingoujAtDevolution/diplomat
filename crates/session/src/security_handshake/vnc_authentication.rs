use alloc::boxed::Box;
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
use crate::decryptor::{Decryptor, NoneDecryptor};
use crate::encryptor::{Encryptor, NoneEncryptor};
use crate::secret::Secret;
use crate::{Error, NextFrameInfo, Sequence, State};

#[derive(Clone, Debug, Default)]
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

impl TryFrom<GenericAuthIdentity> for VncAuthenticationAuthIdentity {
    type Error = Error;

    fn try_from(auth_identity: GenericAuthIdentity) -> Result<Self, Self::Error> {
        if let Some(password) = auth_identity.password {
            Ok(Self {
                password: password.as_ref().clone().into_bytes().into(),
            })
        } else {
            Err(Error::new("Password is not provided"))
        }
    }
}

#[derive(Copy, Clone, Debug, Default)]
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

    fn boxed_clone(&self) -> Box<dyn State> {
        Box::new(*self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Clone, Debug, Default)]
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
                    .map_err(|_| Error::new("DES padding error").with_state(&self.state))?;

                let response = VncAuthenticationResponse { response };

                output.resize(response.frame_length(), 0);
                response.encode(output)?;

                self.state = VncAuthenticationState::Final;

                Ok(frame_len)
            }
            VncAuthenticationState::Final => Err(Error::new("VNC authentication is finished")),
        }
    }

    fn next_frame_info(&self, bytes: &[u8]) -> NextFrameInfo {
        match self.state {
            VncAuthenticationState::WaitForChallenge => expect_next_frame!(VncAuthenticationChallenge, bytes),
            VncAuthenticationState::Final => NextFrameInfo::Unexpected,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake for VncAuthenticationHandshake {
    fn boxed_clone(&self) -> Box<dyn SecurityHandshake> {
        Box::new(self.clone())
    }

    fn security_type(&self) -> SecurityType {
        SecurityType::VNC_AUTHENTICATION
    }

    fn encryptor(&self) -> Result<Box<dyn Encryptor>, Error> {
        Ok(Box::<NoneEncryptor>::default())
    }

    fn decryptor(&self) -> Result<Box<dyn Decryptor>, Error> {
        Ok(Box::<NoneDecryptor>::default())
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::{VncAuthenticationAuthIdentity, VncAuthenticationHandshake};
    use crate::Sequence;

    macro_rules! vnc_authentication_step {
        ($($name:ident, pass: $passwd:expr, challenge: $challenge:expr, response: $expected_response:expr;)+) => {
            $(
                #[test]
                fn $name() {
                    let auth_identity = VncAuthenticationAuthIdentity {
                        password: $passwd,
                    };
                    let mut handshake = VncAuthenticationHandshake::new(auth_identity);

                    let mut response = Vec::from([0; 16]);
                    handshake.step(&$challenge, &mut response).unwrap();

                    assert_eq!(response, $expected_response);
                }
            )+
        };
    }

    vnc_authentication_step!(
        short_password,
        pass: b"passwd".to_vec().into(),
        challenge: [23, 48, 64, 248, 31, 51, 160, 212, 186, 29, 44, 139, 240, 242, 158, 21],
        response: [160, 206, 184, 156, 134, 16, 208, 127, 226, 173, 175, 19, 32, 130, 158, 1];

        eight_char_len_password,
        pass: b"password".to_vec().into(),
        challenge: [96, 195, 117, 117, 123, 180, 203, 216, 185, 8, 142, 55, 218, 149, 250, 14],
        response: [100, 247, 202, 78, 26, 76, 180, 123, 102, 2, 215, 99, 52, 116, 242, 29];

        long_password,
        pass: b"passqqqQQQ111!!!".to_vec().into(),
        challenge: [246, 45, 59, 1, 47, 108, 192, 77, 84, 101, 63, 191, 108, 63, 248, 46],
        response: [184, 206, 228, 44, 134, 244, 143, 237, 72, 150, 199, 0, 227, 106, 234, 175];
    );
}
