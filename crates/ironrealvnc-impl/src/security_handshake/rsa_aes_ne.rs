use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};
use core::any::Any;
use core::fmt::{Debug, Formatter};

use aes::Aes128;
use eax::aead::Aead;
use eax::{Eax, KeyInit, aead};
use ironrealvnc_pdu::rsa_aes::{
    ChallengeExchange, CredentialsRequirement, CredentialsSubtype, HASH_SIZE, HashExchange, PublicKeyExchange,
    RsaAesMessage,
};
use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt, ConnectorResult, GenericAuthIdentity, NextFrameInfo, SecurityHandshake,
    Sequence, ServerInitDecoder, State, TransportUpgradeTypeContext, VncRand, expect_next_frame,
};
use ironvnc_core::{Decode, Encode, ErrorContext, Secret, SecurityType, VncSlice, WriteBuf, WriteCursor, cast_length};
use ironvnc_rfc6143_impl::Rfc6143ServerInitDecoder;
use rsa::traits::PublicKeyParts;
use rsa::{BoxedUint, Pkcs1v15Encrypt, RsaPrivateKey, RsaPublicKey};
use sha1::{Digest, Sha1};

use crate::alloc::string::ToString;

const RSA_KEY_SIZE: usize = 2048;
const RANDOM_SIZE: usize = 16;
const SESSION_KEY_SIZE: usize = 16;

pub struct RsaAesNeAuthIdentity {
    username: String,
    password: Secret<String>,
    rand: Box<dyn VncRand>,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for RsaAesNeAuthIdentity {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        use rand_chacha::ChaCha8Rng;
        use rand_chacha::rand_core::SeedableRng;

        let rand = ChaCha8Rng::from_os_rng();
        Ok(RsaAesNeAuthIdentity {
            username: u.arbitrary()?,
            password: u.arbitrary()?,
            rand: Box::new(rand),
        })
    }
}

impl Debug for RsaAesNeAuthIdentity {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RsaAesAuthIdentity")
            .field("username", &self.username)
            .field("password", &self.password)
            .finish()
    }
}

impl TryFrom<&mut GenericAuthIdentity> for RsaAesNeAuthIdentity {
    type Error = ConnectorError;

    fn try_from(value: &mut GenericAuthIdentity) -> Result<Self, Self::Error> {
        let GenericAuthIdentity {
            username,
            password,
            rand,
            ..
        } = value;

        Ok(Self {
            username: username.take().ok_or(ConnectorError::bad_credentials(
                "username is required for RSA-AES authentication",
            ))?,
            password: password.take().ok_or(ConnectorError::bad_credentials(
                "password is required for RSA-AES authentication",
            ))?,
            rand: rand.take().ok_or_else(|| {
                ConnectorError::bad_credentials("random generator is required for RSA-AEX authentication")
            })?,
        })
    }
}

// BigUint has some debug_asserts that their own implementation of Arbitrary will make fail.
// This functions checks if data can trigger these asserts.
#[cfg(feature = "arbitrary")]
fn check_if_data_is_valid_for_big_uint(data: &[u64]) -> arbitrary::Result<()> {
    if data.is_empty() || data.last() == Some(&0) {
        Err(arbitrary::Error::IncorrectFormat)
    } else {
        Ok(())
    }
}

// Copy of `check_if_data_is_valid_for_big_uint` which applies additional checks for a prime value.
#[cfg(feature = "arbitrary")]
fn check_if_data_is_valid_for_big_uint_prime(data: &[u64]) -> arbitrary::Result<()> {
    if check_if_data_is_valid_for_big_uint(data).is_err() || data == vec![1] {
        Err(arbitrary::Error::IncorrectFormat)
    } else {
        Ok(())
    }
}

#[cfg(feature = "arbitrary")]
fn arbitrary_public_key(u: &mut arbitrary::Unstructured) -> arbitrary::Result<RsaPublicKey> {
    // NOTE: There is BigUint::arbitrary behind `fuzz` feature, but an arbitrary
    // BigUint can trigger debug_asserts in `num-bigint-dig`.
    // So it easier to just generate Vec<u64> and filter out what is not acceptable.
    let n = u.arbitrary::<Vec<u64>>()?;
    check_if_data_is_valid_for_big_uint(&n)?;

    let e = u.arbitrary::<Vec<u64>>()?;
    check_if_data_is_valid_for_big_uint(&e)?;

    let n = BoxedUint::from(n);
    let e = BoxedUint::from(e);
    RsaPublicKey::new(n, e).map_err(|_| arbitrary::Error::IncorrectFormat)
}

#[cfg(feature = "arbitrary")]
fn arbitrary_private_key(u: &mut arbitrary::Unstructured) -> arbitrary::Result<RsaPrivateKey> {
    let n = u.arbitrary::<Vec<u64>>()?;
    check_if_data_is_valid_for_big_uint(&n)?;

    let e = u.arbitrary::<Vec<u64>>()?;
    check_if_data_is_valid_for_big_uint(&e)?;

    let d = u.arbitrary::<Vec<u64>>()?;
    check_if_data_is_valid_for_big_uint(&d)?;

    let primes = u.arbitrary::<Vec<Vec<u64>>>()?;
    for prime in primes.iter() {
        check_if_data_is_valid_for_big_uint_prime(prime)?;
    }

    let n = BoxedUint::from(n);
    let e = BoxedUint::from(e);
    let d = BoxedUint::from(d);
    let primes = primes.into_iter().map(BoxedUint::from).collect();

    RsaPrivateKey::from_components(n, e, d, primes).map_err(|_| arbitrary::Error::IncorrectFormat)
}

#[derive(Debug)]
struct PublicKeyExchangeStateData {
    client_key: RsaPrivateKey,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for PublicKeyExchangeStateData {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let client_key = arbitrary_private_key(u)?;
        Ok(Self { client_key })
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
struct ChallengeExchangeStateData {
    #[cfg_attr(feature = "arbitrary", arbitrary(with = arbitrary_public_key))]
    server_key: RsaPublicKey,
    #[cfg_attr(feature = "arbitrary", arbitrary(with = arbitrary_private_key))]
    client_key: RsaPrivateKey,
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
struct HashExchangeStateData {
    client_random: [u8; RANDOM_SIZE],
    server_random: [u8; RANDOM_SIZE],
    #[cfg_attr(feature = "arbitrary", arbitrary(with = arbitrary_public_key))]
    server_key: RsaPublicKey,
    #[cfg_attr(feature = "arbitrary", arbitrary(with = arbitrary_private_key))]
    client_key: RsaPrivateKey,
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
enum RsaAesNeAuthState {
    PublicKeyExchange(Box<Option<PublicKeyExchangeStateData>>),
    ChallengeExchange(Box<Option<ChallengeExchangeStateData>>),
    HashExchange(Box<Option<HashExchangeStateData>>),
    CredentialsExchange,
    Final,
}

impl State for RsaAesNeAuthState {
    fn name(&self) -> &'static str {
        match self {
            RsaAesNeAuthState::PublicKeyExchange { .. } => "PublicKeyExchange",
            RsaAesNeAuthState::ChallengeExchange { .. } => "ChallengeExchange",
            RsaAesNeAuthState::HashExchange { .. } => "HashExchange",
            RsaAesNeAuthState::CredentialsExchange => "CredentialsExchange",
            RsaAesNeAuthState::Final => "Final",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, RsaAesNeAuthState::Final)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct RsaAesNeSecurityHandshake {
    identity: RsaAesNeAuthIdentity,
    context: Option<Ra2Context>,
    state: RsaAesNeAuthState,
}

impl RsaAesNeSecurityHandshake {
    pub fn new(mut identity: RsaAesNeAuthIdentity) -> ConnectorResult<Self> {
        let client_key = RsaPrivateKey::new(&mut identity.rand.as_mut(), RSA_KEY_SIZE)
            .map_err(|err| ConnectorError::reason("failed to generate client RSA private key", err.to_string()))?;

        Self::new_with_client_key(identity, client_key)
    }

    pub fn new_with_client_key(identity: RsaAesNeAuthIdentity, client_key: RsaPrivateKey) -> ConnectorResult<Self> {
        Ok(Self {
            identity,
            context: None,
            state: RsaAesNeAuthState::PublicKeyExchange(Box::new(Some(PublicKeyExchangeStateData { client_key }))),
        })
    }

    pub fn take_ra2_context(&mut self) -> Option<Ra2Context> {
        self.context.take()
    }
}

impl Sequence for RsaAesNeSecurityHandshake {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        match &mut self.state {
            RsaAesNeAuthState::PublicKeyExchange(client_key) => {
                let PublicKeyExchangeStateData { client_key } = client_key.take().ok_or(ConnectorError::reason(
                    "RSA-AES authentication failed",
                    "state is PublicKeyExchange, but state related data is missing",
                ))?;

                let PublicKeyExchange {
                    modulus,
                    public_exponent,
                } = PublicKeyExchange::decode(input).map_err(ConnectorError::payload)?;
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // After this security type is selected, the server sends its RSA public key. The public key, i.e.,
                // the modulus and the public exponent, are big-endian unsigned integers.
                // If the key length is too small or too big, the client will disconnect.
                let server_key = RsaPublicKey::new(
                    BoxedUint::from_be_slice_vartime(modulus.as_bytes()),
                    BoxedUint::from_be_slice_vartime(public_exponent.as_bytes()),
                )
                .map_err(|err| {
                    ConnectorError::reason("failed to create server RSA public key from parts", err.to_string())
                })?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // The client should verify the server's public key to ensure that it is trustworthy.
                // Then the client also sends its public key.

                let modulus = client_key.n().as_ref();
                let written = PublicKeyExchange {
                    modulus: VncSlice::from_slice(modulus.to_be_bytes().as_ref()),
                    public_exponent: calculate_public_exponent(&client_key).into(),
                }
                .encode_buf(output)
                .map_err(ConnectorError::payload)?;

                self.state = RsaAesNeAuthState::ChallengeExchange(Box::new(Some(ChallengeExchangeStateData {
                    server_key,
                    client_key,
                })));

                Ok(written)
            }
            RsaAesNeAuthState::ChallengeExchange(challenge_exchange) => {
                let ChallengeExchangeStateData { client_key, server_key } =
                    challenge_exchange.take().ok_or(ConnectorError::reason(
                        "RSA-AES authentication failed",
                        "state is ChallengeExchange, but state related data is missed",
                    ))?;
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // The server generates a random number of 16 bytes and encrypts it with the client's public key.
                // The EME-PKCS1-v1_5 padding algorithm is used.
                // Then the server sends the encrypted random number.
                // The server's random number is decrypted with the client's private key.
                let ChallengeExchange { challenge } =
                    ChallengeExchange::decode(input).map_err(ConnectorError::payload)?;
                let server_random = client_key
                    .decrypt(Pkcs1v15Encrypt, challenge.as_bytes())
                    .map_err(|err| ConnectorError::reason("failed to decrypt server challenge", err.to_string()))?;

                if server_random.len() != RANDOM_SIZE {
                    return Err(ConnectorError::reason(
                        "invalid server challenge",
                        format!(
                            "server challenge have to be 16 bytes, but got challenge with {} bytes",
                            server_random.len()
                        ),
                    ));
                }

                let server_random: [u8; RANDOM_SIZE] =
                    server_random.try_into().expect("we check above if we can do this cast");

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // The client also generates a random number of 16 bytes,
                // encrypts it with the server's public key and then sends it.
                // The client's random number is decrypted with the server's private key.
                let mut client_random = [0; RANDOM_SIZE];
                self.identity
                    .rand
                    .write_random_bytes(client_random.len(), &mut WriteCursor::new(&mut client_random));

                let client_challenge = server_key
                    .encrypt(&mut self.identity.rand.as_mut(), Pkcs1v15Encrypt, &client_random)
                    .map_err(|_| ConnectorError::general("failed to encrypt client random with server public key"))?;

                let written = ChallengeExchange {
                    challenge: VncSlice::from_slice(&client_challenge),
                }
                .encode_buf(output)
                .map_err(ConnectorError::payload)?;

                self.state = RsaAesNeAuthState::HashExchange(Box::new(Some(HashExchangeStateData {
                    client_random,
                    server_random,
                    server_key,
                    client_key,
                })));

                Ok(written)
            }
            RsaAesNeAuthState::HashExchange(hash_exchange) => {
                let HashExchangeStateData {
                    client_random,
                    server_random,
                    server_key,
                    client_key,
                } = hash_exchange.take().ok_or(ConnectorError::reason(
                    "RSA-AES authentication failed",
                    "state is HashExchange, but state related data is missed",
                ))?;
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // Now both random numbers are known by both sides.
                // The client session key and server session key can be derived as follows:
                // ```
                //  ClientSessionKey = the first 16 bytes of SHA1(ServerRandom || ClientRandom)
                //  ServerSessionKey = the first 16 bytes of SHA1(ClientRandom || ServerRandom)
                // ```
                // where || means concatenation.
                // The client session key is used to encrypted the messages from the client to the server.
                // The server session key is used to encrypted the messages from the server to the client.
                let mut context = Ra2Context::new(
                    make_session_key(&server_random, &client_random),
                    make_session_key(&client_random, &server_random),
                );
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // After that, all the messages will be encrypted with the AES-EAX mode, which involves AES-CTR and CMAC.
                // For each message, there is a message header of a 2-byte big-endian integer,
                // which stands for the length of the message and is also the associated data of the AES-EAX mode.
                // Also, a 16-byte little-endian message index increments from zero as the nonce of the AES-EAX mode.
                // The size of MAC is 16 bytes.

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // The server computes and sends the encrypted server hash:
                // ```
                //  ServerHash = SHA1(ServerPublicKey || ClientPublicKey)
                // ```
                // Note that ServerPublicKey is of ceil(server-key-length / 8) * 2 + 4 bytes and ClientPublicKey is of ceil(client-key-length / 8) * 2 + 4 bytes.

                let message = RsaAesMessage::decode(input).map_err(ConnectorError::payload)?;
                let decoded_hash = context.decrypt(message).map_err(ConnectorError::payload)?;

                let HashExchange { hash: server_hash } =
                    HashExchange::decode(&decoded_hash).map_err(ConnectorError::payload)?;

                //  https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                //  After decrypting the client hash, the server should compare the received client hash with the one it computes itself.
                //  Vice versa.
                let server_hash_precompute: [u8; HASH_SIZE] =
                    compute_hash(&server_key, &client_key).map_err(ConnectorError::payload)?;

                if server_hash_precompute != server_hash {
                    return Err(ConnectorError::reason(
                        "server hash verification failed",
                        format!(
                            "precomputed server hash doesn't match server's one(precomputed: {server_hash_precompute:02X?}, actual: {server_hash:02X?})",
                        ),
                    ));
                }

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // The client computes and sends the encrypted client hash:
                // ```
                //  ClientHash = SHA1(ClientPublicKey || ServerPublicKey)
                // ```
                let client_hash = compute_hash(&client_key, &server_key).map_err(ConnectorError::payload)?;

                let encrypted_client_hash = context
                    .encrypt(&client_hash)
                    .map_err(|err| ConnectorError::reason("failed to encrypt client hash", err.to_string()))?;

                let written = RsaAesMessage {
                    encrypted_message: encrypted_client_hash.into(),
                }
                .encode_buf(output)
                .map_err(ConnectorError::payload)?;

                self.state = RsaAesNeAuthState::CredentialsExchange;
                self.context = Some(context);

                Ok(written)
            }
            RsaAesNeAuthState::CredentialsExchange => {
                let context = self.context.as_mut().ok_or(ConnectorError::reason(
                    "RSA-AES authentication failed",
                    "state is CredentialsExchange, but state related data is missed",
                ))?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // The server sends the subtype to let client know what credentials are needed.
                let message = RsaAesMessage::decode(input).map_err(ConnectorError::payload)?;
                let message = context.decrypt(message).map_err(ConnectorError::payload)?;
                let credentials_subtype = CredentialsSubtype::decode(&message).map_err(ConnectorError::payload)?;

                let mut credentials = Vec::with_capacity(
                    1 /* length-username */ + self.identity.username.len() + 1 /* length-password */ + self.identity.password.as_ref().len(),
                );

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // If the subtype is 1, both username and password are needed.
                // If the subtype is 2, only password is needed. Other values are invalid.
                // The username and password should be UTF-8 encoded.
                match credentials_subtype.subtype {
                    CredentialsRequirement::UsernamePassword => {
                        let username_size: u8 = cast_length!(
                            self.identity.username.len().min(usize::from(u8::MAX)),
                            "Credentials",
                            "password size"
                        )
                        .map_err(ConnectorError::payload)?;

                        credentials.push(username_size);

                        let (username, _) = self.identity.username.as_bytes().split_at(usize::from(username_size));

                        credentials.extend_from_slice(username);
                    }
                    CredentialsRequirement::Password => {
                        credentials.push(0); // no username
                    }
                };

                let password_size: u8 = cast_length!(
                    self.identity.password.as_ref().len().min(usize::from(u8::MAX)),
                    "Credentials",
                    "password size"
                )
                .map_err(ConnectorError::payload)?;
                credentials.push(password_size);

                let (password, _) = self
                    .identity
                    .password
                    .as_ref()
                    .as_bytes()
                    .split_at(usize::from(password_size));
                credentials.extend_from_slice(password);

                let encrypted_credentials = context.encrypt(&credentials).map_err(ConnectorError::payload)?;

                let written = RsaAesMessage {
                    encrypted_message: encrypted_credentials.into(),
                }
                .encode_buf(output)
                .map_err(ConnectorError::payload)?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // After that the server continues with the encrypted SecurityResult message.
                self.state = RsaAesNeAuthState::Final;

                Ok(written)
            }
            RsaAesNeAuthState::Final => Err(ConnectorError::general("RSA-AES authentication is finished")),
        }
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match self.state {
            RsaAesNeAuthState::PublicKeyExchange { .. } => Some(expect_next_frame!(PublicKeyExchange)),
            RsaAesNeAuthState::ChallengeExchange { .. } => Some(expect_next_frame!(ChallengeExchange)),
            RsaAesNeAuthState::HashExchange { .. } => Some(expect_next_frame!(RsaAesMessage)),
            RsaAesNeAuthState::CredentialsExchange => Some(expect_next_frame!(RsaAesMessage)),
            RsaAesNeAuthState::Final => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

fn make_session_key(first_random: &[u8; RANDOM_SIZE], second_random: &[u8; RANDOM_SIZE]) -> [u8; SESSION_KEY_SIZE] {
    let mut hasher = Sha1::new();
    hasher.update(first_random);
    hasher.update(second_random);

    let digest = hasher.finalize();
    digest
        .iter()
        .take(SESSION_KEY_SIZE)
        .copied()
        .collect::<Vec<u8>>()
        .try_into()
        .expect("we collect 16 elements so we mustn’t fail here")
}

fn compute_hash(
    first_key: &dyn PublicKeyParts,
    second_key: &dyn PublicKeyParts,
) -> Result<[u8; HASH_SIZE], ironvnc_core::Error> {
    let modulus = first_key.n().to_be_bytes();
    let first_key = PublicKeyExchange {
        modulus: modulus.as_ref().into(),
        public_exponent: calculate_public_exponent(first_key).into(),
    };

    let modulus = second_key.n().to_be_bytes();
    let second_key = PublicKeyExchange {
        modulus: modulus.as_ref().into(),
        public_exponent: calculate_public_exponent(second_key).into(),
    };

    let mut first_key_raw = vec![0u8; first_key.frame_length()];
    first_key.encode(&mut first_key_raw)?;

    let mut second_key_raw = vec![0u8; second_key.frame_length()];
    second_key.encode(&mut second_key_raw)?;

    let mut hasher = Sha1::new();

    hasher.update(&first_key_raw);

    hasher.update(&second_key_raw);

    Ok(hasher.finalize().into())
}

impl SecurityHandshake<SecurityType> for RsaAesNeSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::RSA_AES_UNENCRYPTED
    }

    fn server_init_decoder(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(Rfc6143ServerInitDecoder)
    }
}

#[derive(Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Ra2Context {
    #[cfg_attr(feature = "arbitrary", arbitrary(with = arbitrary_cipher))]
    client_cipher: Eax<Aes128>,
    client_nonce: Secret<[u8; 16]>,
    #[cfg_attr(feature = "arbitrary", arbitrary(with = arbitrary_cipher))]
    server_cipher: Eax<Aes128>,
    server_nonce: Secret<[u8; 16]>,
}

impl TransportUpgradeTypeContext for Ra2Context {}

#[cfg(feature = "arbitrary")]
fn arbitrary_cipher(u: &mut arbitrary::Unstructured) -> arbitrary::Result<Eax<Aes128>> {
    Ok(Eax::<Aes128>::new(
        &TryInto::<[u8; 16]>::try_into(u.bytes(16)?).unwrap().into(),
    ))
}

impl Ra2Context {
    fn new(client_session_key: [u8; SESSION_KEY_SIZE], server_session_key: [u8; SESSION_KEY_SIZE]) -> Self {
        Self {
            client_cipher: Eax::<Aes128>::new(&client_session_key.into()),
            client_nonce: Secret::new([0; 16]),
            server_cipher: Eax::<Aes128>::new(&server_session_key.into()),
            server_nonce: Secret::new([0; 16]),
        }
    }

    pub fn decrypt(&mut self, message: RsaAesMessage) -> Result<Vec<u8>, ironvnc_core::Error> {
        let msg_size: u16 = cast_length!(message.body_length(), "RsaAex decrypt", "message size")?;
        let payload = aead::Payload {
            msg: &message.encrypted_message,
            aad: &msg_size.to_be_bytes(),
        };

        let decrypted = self
            .server_cipher
            .decrypt(self.server_nonce.as_ref().into(), payload)
            .map_err(|err| ironvnc_core::Error::Other {
                context: ErrorContext::new("AES-EAX decryption failed").with_reason(err.to_string()),
            })?;

        for item in self.server_nonce.as_mut().iter_mut() {
            let (new_val, was_overflowed) = item.overflowing_add(1);
            *item = new_val;

            if was_overflowed {
                continue;
            } else {
                break;
            }
        }

        Ok(decrypted)
    }

    pub fn encrypt(&mut self, payload: &[u8]) -> Result<Vec<u8>, ironvnc_core::Error> {
        let payload_length: u16 = cast_length!(payload.len(), "RA2Context encrypt", "payload length")?;

        let encrypted = self
            .client_cipher
            .encrypt(
                self.client_nonce.as_ref().into(),
                aead::Payload {
                    msg: payload,
                    aad: &payload_length.to_be_bytes(),
                },
            )
            .map_err(|err| ironvnc_core::Error::Other {
                context: ErrorContext::new("AES-EAX encryption failed").with_reason(err.to_string()),
            })?;

        for item in self.client_nonce.as_mut().iter_mut() {
            let (new_val, was_overflowed) = item.overflowing_add(1);
            *item = new_val;

            if was_overflowed {
                continue;
            } else {
                break;
            }
        }

        Ok(encrypted)
    }
}

impl Debug for Ra2Context {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RA2Context")
            .field("client-nonce", &self.client_nonce)
            .field("server-nonce", &self.client_nonce)
            .finish()
    }
}

impl PartialEq for Ra2Context {
    fn eq(&self, other: &Self) -> bool {
        self.server_nonce.eq(&other.server_nonce) && self.client_nonce.eq(&other.client_nonce)
    }
}

fn calculate_public_exponent(key: &dyn PublicKeyParts) -> Vec<u8> {
    let modulus = key.n().as_ref().to_be_bytes();
    let mut public_exponent = key.e().to_be_bytes().to_vec();
    if public_exponent.len() < modulus.len() {
        // add padding to public exponent if needed
        let mut padding = vec![0u8; modulus.len() - public_exponent.len()];
        padding.extend_from_slice(&public_exponent);
        public_exponent = padding;
    }

    public_exponent
}
