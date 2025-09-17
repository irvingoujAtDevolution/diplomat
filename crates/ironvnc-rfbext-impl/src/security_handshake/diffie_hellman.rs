//! The [Diffie-Hellman Authentication][src1] security handshake
//!
//! This security scheme is also commonly referred to as the ["ARD authentication" or "Mac authentication"][src2].
//! It is not a proprietary Apple thing, but rarely, if ever, shows up outside of ARD servers.
//!
//! [src1]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#diffie-hellman-authentication
//! [src2]: https://cafbit.com/post/apple_remote_desktop_quirks/

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use core::any::Any;
use core::fmt::Debug;

use aes::Aes128;
use aes::cipher::{Array, InOutBuf, KeyInit};
use crypto_bigint::modular::{BoxedMontyForm, BoxedMontyParams};
use crypto_bigint::{BoxedUint, Odd, Resize};
use cts::{EcbCs2, Encrypt};
use ironvnc_connector::{
    AuthenticatedData, ConnectorError, ConnectorErrorExt, ConnectorResult, GenericAuthIdentity, NextFrameInfo,
    SecurityHandshake, Sequence, ServerInitDecoder, State, VncRand, expect_next_frame,
};
use ironvnc_core::{Decode, Encode, Secret, SecurityType, WriteBuf, WriteCursor};
use ironvnc_rfc6143_impl::Rfc6143ServerInitDecoder;
use ironvnc_rfc6143_pdu::security::{DH_CREDENTIALS_LEN, DhChallenge, DhResponse};

// Credentials are packed in plaintext into a 128-byte structure: { char[64] username, char[64] password }
// Each field is null-terminated, and thus the username or password will be 63 bytes long at most.
pub const MAX_USERNAME_LEN: usize = 63;
pub const MAX_PASSWORD_LEN: usize = 63;

pub const AES128_KEY_LEN: usize = 128 / 8;

pub struct DhAuthIdentity {
    pub username: Vec<u8>,
    pub password: Vec<u8>,
    pub rand: Box<dyn VncRand>,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for DhAuthIdentity {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        use rand_chacha::ChaCha8Rng;
        use rand_chacha::rand_core::SeedableRng;

        let rand = ChaCha8Rng::from_os_rng();
        Ok(DhAuthIdentity {
            username: u.arbitrary()?,
            password: u.arbitrary()?,
            rand: Box::new(rand),
        })
    }
}

impl DhAuthIdentity {
    pub fn new(
        username: impl Into<Vec<u8>>,
        password: impl Into<Vec<u8>>,
        rand: Box<dyn VncRand>,
    ) -> ConnectorResult<Self> {
        let username = username.into();
        if username.len() > MAX_USERNAME_LEN {
            return Err(ConnectorError::bad_credentials(
                "username length can not be greater than 63 bytes",
            ));
        }

        let password = password.into();
        if password.len() > MAX_PASSWORD_LEN {
            return Err(ConnectorError::bad_credentials(
                "password length can not be greater than 63 bytes",
            ));
        }

        Ok(Self {
            username,
            password,
            rand,
        })
    }

    pub fn write(&mut self, dst: &mut WriteCursor<'_>) {
        // https://cafbit.com/post/apple_remote_desktop_quirks/
        dst.write_slice(&self.username[..usize::min(MAX_USERNAME_LEN, self.username.len())]);
        // username should be null-terminated
        dst.write_u8(0);
        // Fill the unused bytes with random characters so that the encryption output is less predictable.
        self.rand
            .write_random_bytes(MAX_USERNAME_LEN.saturating_sub(self.username.len()), dst);

        dst.write_slice(&self.password[..usize::min(MAX_PASSWORD_LEN, self.password.len())]);
        // password should be null-terminated
        dst.write_u8(0);
        // Fill the unused bytes with random characters so that the encryption output is less predictable.
        self.rand
            .write_random_bytes(MAX_PASSWORD_LEN.saturating_sub(self.password.len()), dst);
    }
}

impl Debug for DhAuthIdentity {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("DhAuthIdentity")
            .field("username", &self.username)
            .field("password", &self.password)
            .field("rand", &"Rand")
            .finish()
    }
}

impl TryFrom<&mut GenericAuthIdentity> for DhAuthIdentity {
    type Error = ConnectorError;

    fn try_from(auth_identity: &mut GenericAuthIdentity) -> Result<Self, Self::Error> {
        let GenericAuthIdentity {
            password,
            username,
            rand,
        } = auth_identity;

        match (password.take(), username.take()) {
            (Some(password), Some(username)) => Ok(Self::new(
                username.into_bytes(),
                password.as_ref().as_bytes(),
                rand.take()
                    .ok_or_else(|| ConnectorError::bad_credentials("random number generator is not provided"))?,
            )?),
            (Some(_), None) => Err(ConnectorError::bad_credentials("username is not provided")),
            (None, Some(_)) => Err(ConnectorError::bad_credentials("password is not provided")),
            (None, None) => Err(ConnectorError::bad_credentials(
                "username and password are not provided",
            )),
        }
    }
}

#[derive(Copy, Clone, Debug, Default)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum DhAuthenticationState {
    #[default]
    WaitForChallenge,
    Final,
}

impl State for DhAuthenticationState {
    fn name(&self) -> &'static str {
        match self {
            DhAuthenticationState::WaitForChallenge => "WaitForChallenge",
            DhAuthenticationState::Final => "Final",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, DhAuthenticationState::Final)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[doc(alias("ARD authentication", "Mac authentication"))]
pub struct DhSecurityHandshake {
    session_key: Option<Secret<[u8; AES128_KEY_LEN]>>,
    auth_identity: DhAuthIdentity,
    state: DhAuthenticationState,
}

impl DhSecurityHandshake {
    pub fn new(auth_identity: DhAuthIdentity) -> Self {
        Self {
            session_key: None,
            auth_identity,
            state: DhAuthenticationState::WaitForChallenge,
        }
    }

    pub fn session_key(&self) -> Option<Secret<[u8; AES128_KEY_LEN]>> {
        self.session_key.clone()
    }
}

pub fn dh_authenticate(
    rand: &mut Box<dyn VncRand>,
    generator: &[u8],
    key_len: usize,
    modulus: &[u8],
    server_public_key: &[u8],
) -> ConnectorResult<(Vec<u8>, Vec<u8>)> {
    if modulus.is_empty() || modulus.iter().all(|item| *item == 0) {
        return Err(ConnectorError::general("modulus is empty"));
    }

    let mut client_private_key = vec![0; key_len];
    rand.write_random_bytes(key_len, &mut WriteCursor::new(&mut client_private_key));

    let client_private_key = BoxedUint::from_be_slice_vartime(&client_private_key);
    let modulus = Odd::new(BoxedUint::from_be_slice_vartime(modulus))
        .into_option()
        .ok_or_else(|| ConnectorError::general("modulus is not odd"))?;

    //= https://www.rfc-editor.org/rfc/rfc2631#section-2.2
    //= type=implication
    //# y is then
    //# computed by calculating g^x mod p.
    let client_public_key = modpow(
        &BoxedUint::from_be_slice_vartime(generator),
        &client_private_key,
        modulus.clone(),
    )
    .to_be_bytes_trimmed_vartime()
    .into_vec();

    //= https://www.rfc-editor.org/rfc/rfc2631#section-2.1.1
    //= type=implication
    //# X9.42 defines that the shared secret ZZ is generated as follows:
    //#
    //#   ZZ = g ^ (xb * xa) mod p
    let shared_secret = modpow(
        &BoxedUint::from_be_slice_vartime(server_public_key),
        &client_private_key,
        modulus,
    )
    .to_be_bytes_trimmed_vartime()
    .into_vec();
    Ok((client_public_key, shared_secret))
}

impl Sequence for DhSecurityHandshake {
    // http://cafbit.com/entry/apple_remote_desktop_quirks
    // ARD Authentication
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        match self.state {
            DhAuthenticationState::WaitForChallenge => {
                let challenge = DhChallenge::decode(input).map_err(ConnectorError::payload)?;
                let DhChallenge {
                    generator,
                    prime_modulus,
                    public_value: server_public_key,
                } = challenge;

                let (client_public_key, dh_shared_secret) = dh_authenticate(
                    &mut self.auth_identity.rand,
                    &generator.to_be_bytes(),
                    prime_modulus.len(),
                    prime_modulus.as_ref(),
                    server_public_key.as_ref(),
                )?;

                let mut credentials = [0; DH_CREDENTIALS_LEN];
                self.auth_identity.write(&mut WriteCursor::new(&mut credentials));

                let aes_key = md5::compute(dh_shared_secret).to_vec();

                type Aes128EcbEnc = EcbCs2<Aes128>;
                let key = Array::try_from(aes_key.as_slice())
                    .map_err(|_| ConnectorError::general("AES128 key length is not 16 bytes"))?;
                let inout = InOutBuf::from(credentials.as_mut_slice());
                Aes128EcbEnc::new(&key)
                    .encrypt_inout(inout)
                    .map_err(|_| ConnectorError::general("AES128 padding error"))?;

                self.session_key = Some(Secret::new(
                    aes_key.try_into().expect("MD5 checksum should be 16 bytes"),
                ));

                let written = DhResponse {
                    encrypted_credentials: credentials.as_slice().into(),
                    client_public_key: client_public_key.as_slice().into(),
                }
                .encode_buf(output)
                .map_err(ConnectorError::payload)?;

                self.state = DhAuthenticationState::Final;

                Ok(written)
            }
            DhAuthenticationState::Final => Err(ConnectorError::general("DH authentication is finished")),
        }
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match self.state {
            DhAuthenticationState::WaitForChallenge => Some(expect_next_frame!(DhChallenge)),
            DhAuthenticationState::Final => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake<SecurityType> for DhSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::DIFFIE_HELLMAN_AUTHENTICATION
    }

    fn authenticated_data(&self) -> Option<AuthenticatedData> {
        self.session_key.clone().map(AuthenticatedData::ArdSessionKey)
    }

    fn server_init_decoder(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(Rfc6143ServerInitDecoder)
    }
}

fn modpow(public_key: &BoxedUint, private_key: &BoxedUint, p: Odd<BoxedUint>) -> BoxedUint {
    let p = BoxedMontyParams::new_vartime(p);
    pow_mod_params(public_key, private_key, &p)
}

// Copied from `rsa` crate: https://github.com/RustCrypto/RSA/blob/eb1cca7b7ea42445dc874c1c1ce38873e4adade7/src/algorithms/rsa.rs#L232-L241
fn pow_mod_params(base: &BoxedUint, exp: &BoxedUint, n_params: &BoxedMontyParams) -> BoxedUint {
    let base = reduce_vartime(base, n_params);
    base.pow(exp).retrieve()
}

fn reduce_vartime(n: &BoxedUint, p: &BoxedMontyParams) -> BoxedMontyForm {
    let modulus = p.modulus().as_nz_ref().clone();
    let n_reduced = n.rem_vartime(&modulus).resize_unchecked(p.bits_precision());
    BoxedMontyForm::new(n_reduced, p.clone())
}
