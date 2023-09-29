use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::any::Any;
use core::fmt::{Debug, Formatter};

use aes::cipher::KeyIvInit;
use cbc::Encryptor as CbcEncryptor;
use des::cipher::block_padding::NoPadding;
use des::cipher::BlockEncryptMut;
use des::Des;
use ironvnc_pdu::cursor::WriteCursor;
use ironvnc_pdu::handshake::SecurityType;
use ironvnc_pdu::security::{
    MsLogon2DhChallenge, MsLogon2Response, MSLOGON_DH_KEY_SIZE, MSLOGON_ENCRYPTED_PASSWORD_SIZE,
    MSLOGON_ENCRYPTED_USERNAME_SIZE,
};
use ironvnc_pdu::{PduDecode, PduEncode};

use crate::client::GenericAuthIdentity;
use crate::rand::write_random_bytes;
use crate::secret::Secret;
use crate::security_handshake::diffie_hellman::dh_authenticate;
use crate::security_handshake::{SecurityHandshake, VncRand};
use crate::{Error, NextFrameInfo, Sequence, State};

type DesCbcEncryptor = CbcEncryptor<Des>;

pub struct MsLogon2AuthIdentity {
    username: String,
    password: Secret<String>,
    rand: Box<dyn VncRand>,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for MsLogon2AuthIdentity {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        use rand_core::OsRng;

        Ok(MsLogon2AuthIdentity {
            username: u.arbitrary()?,
            password: u.arbitrary()?,
            rand: Box::<OsRng>::default(),
        })
    }
}

impl Debug for MsLogon2AuthIdentity {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MsLogon2AuthIdentity")
            .field("username", &self.username)
            .field("password", &self.password)
            .finish()
    }
}

impl TryFrom<&mut GenericAuthIdentity> for MsLogon2AuthIdentity {
    type Error = Error;

    fn try_from(value: &mut GenericAuthIdentity) -> Result<Self, Self::Error> {
        let GenericAuthIdentity {
            username,
            password,
            rand,
            ..
        } = value;

        Ok(Self {
            username: username
                .take()
                .ok_or(Error::new("username is required for MSLogon2 authentication"))?,
            password: password
                .take()
                .ok_or(Error::new("password is required for MSLogon2 authentication"))?,
            rand: rand
                .take()
                .ok_or_else(|| Error::new("random generator is required for MSLogon2 authentication"))?,
        })
    }
}

#[derive(Debug, Default)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
enum MsLogon2AuthState {
    #[default]
    WaitForChallenge,
    Final,
}

impl State for MsLogon2AuthState {
    fn name(&self) -> &'static str {
        match self {
            MsLogon2AuthState::WaitForChallenge => "WaitForChallenge",
            MsLogon2AuthState::Final => "Final",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, MsLogon2AuthState::Final)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct MsLogon2SecurityHandshake {
    identity: MsLogon2AuthIdentity,
    state: MsLogon2AuthState,
}

impl MsLogon2SecurityHandshake {
    pub fn new(identity: MsLogon2AuthIdentity) -> Self {
        Self {
            identity,
            state: MsLogon2AuthState::default(),
        }
    }
}

impl Sequence for MsLogon2SecurityHandshake {
    fn step(&mut self, input: &[u8], output: &mut Vec<u8>) -> Result<usize, Error> {
        match &self.state {
            MsLogon2AuthState::WaitForChallenge => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id45
                // After the MSLogonII security type is selected the server sends the Diffie-Hellman parameters. The key size is fixed at 64 bit,
                let MsLogon2DhChallenge {
                    generator,
                    public_value,
                    modulus,
                } = MsLogon2DhChallenge::decode(input)?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id45
                // The client can then generate a shared secret from these values using the Diffie-Hellman algorithm.
                let (mut client_public_value, mut shared_secret) = dh_authenticate(
                    &mut self.identity.rand,
                    &generator,
                    MSLOGON_DH_KEY_SIZE,
                    &modulus,
                    &public_value,
                )?;

                let prepend_padding = |data: &[u8]| -> Vec<u8> {
                    let mut tmp = vec![0u8; MSLOGON_DH_KEY_SIZE - data.len()];
                    tmp.extend_from_slice(data);
                    tmp
                };

                shared_secret = prepend_padding(&shared_secret);
                client_public_value = prepend_padding(&client_public_value);

                let mut write_random_padding = |data: &mut Vec<u8>, final_length: usize| {
                    if final_length <= data.len() {
                        return;
                    }

                    let mut random = vec![0; final_length - data.len()];
                    write_random_bytes(
                        final_length - data.len(),
                        self.identity.rand.as_mut(),
                        &mut WriteCursor::new(&mut random),
                    );
                    data.extend_from_slice(&random);
                };

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id45
                // The client should encrypt the username and password using DES in CBC mode, respectively.
                // Both fields should be encoded using UTF-8, NULL terminated and
                // padded with random data so the length of each is 256 and 64 bytes respectively.
                let mut username = self.identity.username.as_bytes().to_vec();
                username.push(0); // username is NULL terminated
                write_random_padding(&mut username, MSLOGON_ENCRYPTED_USERNAME_SIZE);

                let mut password = self.identity.password.as_ref().as_bytes().to_vec();
                password.push(0); // password is NULL terminated
                write_random_padding(&mut password, MSLOGON_ENCRYPTED_PASSWORD_SIZE);

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id45
                // The client then uses the shared secret as the key for DES encryption.
                // The DES algorithm used here is the same as the one for VNC authentication, which uses the reverse bit order compared with most implementations.
                // The shared secret is also used as the IV.
                let mut des_key = shared_secret.clone();
                for byte in des_key.iter_mut() {
                    *byte = (*byte).reverse_bits();
                }

                let encrypted_username =
                    DesCbcEncryptor::new(des_key.as_slice().into(), shared_secret.as_slice().into())
                        .encrypt_padded_mut::<NoPadding>(&mut username, MSLOGON_ENCRYPTED_USERNAME_SIZE)
                        .map_err(|_| Error::new("Failed to encrypt password in DES-CBC mode"))?;

                let encrypted_password =
                    DesCbcEncryptor::new(des_key.as_slice().into(), shared_secret.as_slice().into())
                        .encrypt_padded_mut::<NoPadding>(&mut password, MSLOGON_ENCRYPTED_PASSWORD_SIZE)
                        .map_err(|_| Error::new("Failed to encrypt password in DES-CBC mode"))?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id45
                // The client then sends the encrypted data, and its public value to the server.
                let response = MsLogon2Response {
                    public_value: client_public_value.try_into().unwrap(),
                    encrypted_username: encrypted_username.try_into().unwrap(),
                    encrypted_password: encrypted_password.try_into().unwrap(),
                };

                let frame_length = response.frame_length();
                output.resize(frame_length, 0);

                response.encode(output)?;
                assert_eq!(output.len(), 328);
                self.state = MsLogon2AuthState::Final;

                Ok(frame_length)
            }
            MsLogon2AuthState::Final => Err(Error::new("MSLogon2 authentication is finished")),
        }
    }

    fn next_frame_info(&self, bytes: &[u8]) -> NextFrameInfo {
        match &self.state {
            MsLogon2AuthState::WaitForChallenge => expect_next_frame!(MsLogon2DhChallenge, bytes),
            MsLogon2AuthState::Final => NextFrameInfo::Unexpected,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake for MsLogon2SecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::MSLOGONII_AUTHENTICATION
    }
}
