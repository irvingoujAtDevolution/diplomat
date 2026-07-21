use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::any::Any;
use core::fmt::{Debug, Formatter};

use cbc::Encryptor as CbcEncryptor;
use cipher::block_padding::NoPadding;
use cipher::inout::InOutBufReserved;
use cipher::{Array, BlockModeEncrypt as _, KeyIvInit as _};
use des::Des;
use ironultravnc_pdu::mslogon2::{
    MSLOGON_DH_KEY_SIZE, MSLOGON_ENCRYPTED_PASSWORD_SIZE, MSLOGON_ENCRYPTED_USERNAME_SIZE, MsLogon2DhChallenge,
    MsLogon2Response,
};
use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt as _, ConnectorResult, GenericAuthIdentity, NextFrameInfo, SecurityHandshake,
    Sequence, State, expect_next_frame,
};
use ironvnc_core::{Decode as _, Encode as _, Secret, SecurityType, VncRand, WriteBuf, WriteCursor};
use ironvnc_rfbext_impl::dh_authenticate;

type DesCbcEncryptor = CbcEncryptor<Des>;

pub struct MsLogon2AuthIdentity {
    username: String,
    password: Secret<String>,
    rand: Box<dyn VncRand>,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for MsLogon2AuthIdentity {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        use rand::SeedableRng as _;
        use rand::rngs::{ChaCha8Rng, SysRng};

        let rand = ChaCha8Rng::try_from_rng(&mut SysRng).map_err(|_| arbitrary::Error::IncorrectFormat)?;
        Ok(MsLogon2AuthIdentity {
            username: u.arbitrary()?,
            password: u.arbitrary()?,
            rand: Box::new(rand),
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
    type Error = ConnectorError;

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
                .ok_or_else(|| ConnectorError::bad_credentials("username is required for MSLogon2 authentication"))?,
            password: password
                .take()
                .ok_or_else(|| ConnectorError::bad_credentials("password is required for MSLogon2 authentication"))?,
            rand: rand.take().ok_or_else(|| {
                ConnectorError::bad_credentials("random generator is required for MSLogon2 authentication")
            })?,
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
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        match &self.state {
            MsLogon2AuthState::WaitForChallenge => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id45
                // After the MSLogonII security type is selected the server sends the Diffie-Hellman parameters. The key size is fixed at 64 bit,
                let MsLogon2DhChallenge {
                    generator,
                    public_value,
                    modulus,
                } = MsLogon2DhChallenge::decode(input).map_err(ConnectorError::payload)?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id45
                // The client can then generate a shared secret from these values using the Diffie-Hellman algorithm.
                let (mut client_public_value, mut shared_secret) = dh_authenticate(
                    &mut self.identity.rand,
                    &generator,
                    MSLOGON_DH_KEY_SIZE,
                    &modulus,
                    &public_value,
                )?;

                // INVARIANT: `data.len()` <= `MSLOGON_DH_KEY_SIZE`.
                let prepend_padding = |data: &[u8]| -> Vec<u8> {
                    #[expect(
                        clippy::arithmetic_side_effects,
                        reason = "`data.len()` <= `MSLOGON_DH_KEY_SIZE` per invariant, so it can't underflow"
                    )]
                    let mut tmp = vec![0u8; MSLOGON_DH_KEY_SIZE - data.len()];
                    tmp.extend_from_slice(data);
                    tmp
                };

                // `shared_secret` <= `MSLOGON_DH_KEY_SIZE` because we called `dh_authenticate` with key size of `MSLOGON_DH_KEY_SIZE`.
                shared_secret = prepend_padding(&shared_secret);
                // `client_public_value` <= `MSLOGON_DH_KEY_SIZE` because we called `dh_authenticate` with key size of `MSLOGON_DH_KEY_SIZE`.
                client_public_value = prepend_padding(&client_public_value);

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id45
                // The client should encrypt the username and password using DES in CBC mode, respectively.
                // Both fields should be encoded using UTF-8, NULL terminated and
                // padded with random data so the length of each is 256 and 64 bytes respectively.

                // The username is limited to `MSLOGON_ENCRYPTED_USERNAME_SIZE` bytes plus NULL terminator.
                if self.identity.username.len() > MSLOGON_ENCRYPTED_USERNAME_SIZE - 1 {
                    return Err(ConnectorError::general("username is too big"));
                }

                // The password is limited to `MSLOGON_ENCRYPTED_PASSWORD_SIZE` bytes plus NULL terminator.
                if self.identity.password.as_ref().len() > MSLOGON_ENCRYPTED_PASSWORD_SIZE - 1 {
                    return Err(ConnectorError::general("password is too big"));
                }

                // `self.identity.username.len()` + 1 is checked to be less or equal to `MSLOGON_ENCRYPTED_USERNAME_SIZE`.
                let mut padded_username = make_padded_null_terminated_array::<MSLOGON_ENCRYPTED_USERNAME_SIZE>(
                    self.identity.username.as_bytes(),
                    self.identity.rand.as_mut(),
                );
                // `self.identity.password.as_ref().len()` + 1 is checked to be less or equal to `MSLOGON_ENCRYPTED_PASSWORD_SIZE`.
                let mut padded_password = make_padded_null_terminated_array::<MSLOGON_ENCRYPTED_PASSWORD_SIZE>(
                    self.identity.password.as_ref().as_bytes(),
                    self.identity.rand.as_mut(),
                );
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id45
                // The client then uses the shared secret as the key for DES encryption.
                // The DES algorithm used here is the same as the one for VNC authentication, which uses the reverse bit order compared with most implementations.
                // The shared secret is also used as the IV.
                let mut des_key = shared_secret.clone();
                for byte in des_key.iter_mut() {
                    *byte = (*byte).reverse_bits();
                }

                let iv = Array::try_from(shared_secret.as_slice())
                    .map_err(|_| ConnectorError::general("failed to create IV"))?;
                let des_key = Array::try_from(des_key.as_slice())
                    .map_err(|_| ConnectorError::general("failed to create DES key"))?;

                let username_inout =
                    InOutBufReserved::from_mut_slice(&mut padded_username, MSLOGON_ENCRYPTED_USERNAME_SIZE)
                        .map_err(|_| ConnectorError::general("username is too big"))?;
                let encrypted_username = DesCbcEncryptor::new(&des_key, &iv)
                    .encrypt_padded_inout::<NoPadding>(username_inout)
                    .map_err(|_| ConnectorError::general("failed to encrypt username in DES-CBC mode"))?;

                let password_inout =
                    InOutBufReserved::from_mut_slice(&mut padded_password, MSLOGON_ENCRYPTED_PASSWORD_SIZE)
                        .map_err(|_| ConnectorError::general("password is too big"))?;
                let encrypted_password = DesCbcEncryptor::new(&des_key, &iv)
                    .encrypt_padded_inout::<NoPadding>(password_inout)
                    .map_err(|_| ConnectorError::general("failed to encrypt password in DES-CBC mode"))?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id45
                // The client then sends the encrypted data, and its public value to the server.
                let client_public_value_length = client_public_value.len();
                let written = MsLogon2Response {
                    public_value: client_public_value.try_into().map_err(|_| {
                        ConnectorError::reason(
                            "client public value too big in MsLogon2 authentication",
                            format!("(expected: {MSLOGON_DH_KEY_SIZE}, but got {client_public_value_length})",),
                        )
                    })?,
                    encrypted_username: encrypted_username
                        .try_into()
                        .expect("`username` is known to be `MSLOGON_ENCRYPTED_USERNAME_SIZE` bytes long"),
                    encrypted_password: encrypted_password
                        .try_into()
                        .expect("`password` is known to be `MSLOGON_ENCRYPTED_PASSWORD_SIZE` bytes long"),
                }
                .encode_buf(output)
                .map_err(ConnectorError::payload)?;

                self.state = MsLogon2AuthState::Final;

                return Ok(written);

                /// INVARIANT: `data.len()` + 1 <= `N`.
                fn make_padded_null_terminated_array<const N: usize>(data: &[u8], rand: &mut dyn VncRand) -> [u8; N] {
                    let mut out = [0; N];
                    out[..data.len()].copy_from_slice(data);
                    out[data.len()] = 0;

                    #[expect(
                        clippy::arithmetic_side_effects,
                        reason = "`data.len()` + 1 <= `N` per invariant, so it can't underflow"
                    )]
                    let to_pad = N - data.len() - 1;
                    #[expect(
                        clippy::arithmetic_side_effects,
                        reason = "`data.len()` + 1 can't overflow per invariant"
                    )]
                    rand.write_random_bytes(to_pad, &mut WriteCursor::new(&mut out[data.len() + 1..]));

                    out
                }
            }
            MsLogon2AuthState::Final => Err(ConnectorError::general("MSLogon2 authentication is finished")),
        }
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match &self.state {
            MsLogon2AuthState::WaitForChallenge => Some(expect_next_frame!(MsLogon2DhChallenge)),
            MsLogon2AuthState::Final => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake<SecurityType> for MsLogon2SecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::MSLOGONII_AUTHENTICATION
    }
}
