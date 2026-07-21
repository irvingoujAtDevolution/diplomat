use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};
use core::any::Any;
use core::fmt::{Debug, Formatter};

use aes::Aes128;
use eax::aead::Aead as _;
use eax::{Eax, KeyInit as _, aead};
use ironrealvnc_pdu::rsa_aes::{
    ChallengeExchange, CredentialsRequirement, CredentialsSubtype, HASH_SIZE, HashExchange, PublicKeyExchange,
    RsaAesMessage,
};
use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt as _, ConnectorResult, GenericAuthIdentity, NextFrameInfo, SecurityHandshake,
    Sequence, ServerRsaPublicKey, State, TransportUpgradeTypeContext, expect_next_frame,
};
use ironvnc_core::{
    Decode as _, Encode as _, ErrorContext, Secret, SecurityType, VncRand, VncSlice, WriteBuf, WriteCursor, cast_length,
};
use rsa::traits::PublicKeyParts;
use rsa::{BoxedUint, Pkcs1v15Encrypt, RsaPrivateKey, RsaPublicKey};
use sha1::{Digest as _, Sha1};

use crate::alloc::string::ToString as _;

const RSA_KEY_SIZE: usize = 2048;
const RANDOM_SIZE: usize = 16;
const SESSION_KEY_SIZE: usize = 16;

pub struct RsaAesNeAuthIdentity {
    username: Option<String>,
    password: Secret<String>,
    rand: Box<dyn VncRand>,
    verify_server_key: bool,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for RsaAesNeAuthIdentity {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        use rand::SeedableRng as _;
        use rand::rngs::{ChaCha8Rng, SysRng};

        let rand = ChaCha8Rng::try_from_rng(&mut SysRng).map_err(|_| arbitrary::Error::IncorrectFormat)?;
        Ok(RsaAesNeAuthIdentity {
            username: u.arbitrary()?,
            password: u.arbitrary()?,
            rand: Box::new(rand),
            verify_server_key: u.arbitrary()?,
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
            verify_server_key,
        } = value;

        Ok(Self {
            // The username is only needed if the server requests the username/password subtype
            // (RA2 subtype 1); the password-only subtype (2) does not use it. Defer the requirement
            // to the credentials-exchange step, once the server has told us which subtype it wants.
            username: username.take(),
            password: password
                .take()
                .ok_or_else(|| ConnectorError::bad_credentials("password is required for RSA-AES authentication"))?,
            rand: rand.take().ok_or_else(|| {
                ConnectorError::bad_credentials("random generator is required for RSA-AEX authentication")
            })?,
            verify_server_key: *verify_server_key,
        })
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
struct PublicKeyExchangeStateData {
    #[cfg_attr(feature = "arbitrary", arbitrary(with = arbitrary_impl::arbitrary_private_key))]
    client_key: RsaPrivateKey,
}

#[derive(Debug)]
struct ChallengeExchangeStateData {
    server_key: RsaPublicKey,
    client_key: RsaPrivateKey,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for ChallengeExchangeStateData {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        Ok(Self {
            server_key: arbitrary_impl::arbitrary_public_key(u)?,
            client_key: arbitrary_impl::arbitrary_private_key(u)?,
        })
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
struct HashExchangeStateData {
    client_random: [u8; RANDOM_SIZE],
    server_random: [u8; RANDOM_SIZE],
    #[cfg_attr(feature = "arbitrary", arbitrary(with = arbitrary_impl::arbitrary_public_key))]
    server_key: RsaPublicKey,
    #[cfg_attr(feature = "arbitrary", arbitrary(with = arbitrary_impl::arbitrary_private_key))]
    client_key: RsaPrivateKey,
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
struct AwaitingServerKeyApprovalStateData {
    #[cfg_attr(feature = "arbitrary", arbitrary(with = arbitrary_impl::arbitrary_public_key))]
    server_key: RsaPublicKey,
    #[cfg_attr(feature = "arbitrary", arbitrary(with = arbitrary_impl::arbitrary_private_key))]
    client_key: RsaPrivateKey,
    approved: bool,
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
enum RsaAesNeAuthState {
    PublicKeyExchange(Box<Option<PublicKeyExchangeStateData>>),
    /// Server key received; the handshake is paused (opt-in) until the client approves it. Holds
    /// the keys needed to resume, and whether approval has been granted.
    AwaitingServerKeyApproval(Box<Option<AwaitingServerKeyApprovalStateData>>),
    ChallengeExchange(Box<Option<ChallengeExchangeStateData>>),
    HashExchange(Box<Option<HashExchangeStateData>>),
    CredentialsExchange,
    Final,
}

impl State for RsaAesNeAuthState {
    fn name(&self) -> &'static str {
        match self {
            RsaAesNeAuthState::PublicKeyExchange { .. } => "PublicKeyExchange",
            RsaAesNeAuthState::AwaitingServerKeyApproval { .. } => "AwaitingServerKeyApproval",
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
    verify_server_key: bool,
}

impl RsaAesNeSecurityHandshake {
    pub fn new(mut identity: RsaAesNeAuthIdentity) -> ConnectorResult<Self> {
        let client_key = RsaPrivateKey::new(&mut identity.rand.as_mut(), RSA_KEY_SIZE)
            .map_err(|err| ConnectorError::reason("failed to generate client RSA private key", err.to_string()))?;

        Self::new_with_client_key(identity, client_key)
    }

    pub fn new_with_client_key(identity: RsaAesNeAuthIdentity, client_key: RsaPrivateKey) -> ConnectorResult<Self> {
        let verify_server_key = identity.verify_server_key;
        Ok(Self {
            identity,
            context: None,
            state: RsaAesNeAuthState::PublicKeyExchange(Box::new(Some(PublicKeyExchangeStateData { client_key }))),
            verify_server_key,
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
                let PublicKeyExchangeStateData { client_key } = client_key.take().ok_or_else(|| {
                    ConnectorError::reason(
                        "RSA-AES authentication failed",
                        "state is PublicKeyExchange, but state related data is missing",
                    )
                })?;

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
                if self.verify_server_key {
                    // Opt-in: pause here so the client can verify/pin the server key before we send
                    // anything (in particular before credentials are exchanged later). We resume
                    // once `approve_server_key` has been called and the connector is stepped again.
                    self.state = RsaAesNeAuthState::AwaitingServerKeyApproval(Box::new(Some(
                        AwaitingServerKeyApprovalStateData {
                            server_key,
                            client_key,
                            approved: false,
                        },
                    )));

                    Ok(0)
                } else {
                    let written = encode_client_public_key(&client_key, output)?;

                    self.state = RsaAesNeAuthState::ChallengeExchange(Box::new(Some(ChallengeExchangeStateData {
                        server_key,
                        client_key,
                    })));

                    Ok(written)
                }
            }
            RsaAesNeAuthState::AwaitingServerKeyApproval(data) => {
                let AwaitingServerKeyApprovalStateData {
                    server_key,
                    client_key,
                    approved,
                } = data.take().ok_or_else(|| {
                    ConnectorError::reason(
                        "RSA-AES authentication failed",
                        "state is AwaitingServerKeyApproval, but state related data is missing",
                    )
                })?;

                if !approved {
                    // Not approved yet: restore the state and refuse to proceed. The driver is
                    // expected to call `approve_server_key` (or drop the connection) before stepping.
                    self.state = RsaAesNeAuthState::AwaitingServerKeyApproval(Box::new(Some(
                        AwaitingServerKeyApprovalStateData {
                            server_key,
                            client_key,
                            approved,
                        },
                    )));

                    return Err(ConnectorError::general("RSA-AES server key has not been approved yet"));
                }

                let written = encode_client_public_key(&client_key, output)?;

                self.state = RsaAesNeAuthState::ChallengeExchange(Box::new(Some(ChallengeExchangeStateData {
                    server_key,
                    client_key,
                })));

                Ok(written)
            }
            RsaAesNeAuthState::ChallengeExchange(challenge_exchange) => {
                let ChallengeExchangeStateData { client_key, server_key } =
                    challenge_exchange.take().ok_or_else(|| {
                        ConnectorError::reason(
                            "RSA-AES authentication failed",
                            "state is ChallengeExchange, but state related data is missed",
                        )
                    })?;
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
                } = hash_exchange.take().ok_or_else(|| {
                    ConnectorError::reason(
                        "RSA-AES authentication failed",
                        "state is HashExchange, but state related data is missed",
                    )
                })?;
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
                let context = self.context.as_mut().ok_or_else(|| {
                    ConnectorError::reason(
                        "RSA-AES authentication failed",
                        "state is CredentialsExchange, but state related data is missed",
                    )
                })?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // The server sends the subtype to let client know what credentials are needed.
                let message = RsaAesMessage::decode(input).map_err(ConnectorError::payload)?;
                let message = context.decrypt(message).map_err(ConnectorError::payload)?;
                let credentials_subtype = CredentialsSubtype::decode(&message).map_err(ConnectorError::payload)?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // If the subtype is 1, both username and password are needed.
                // If the subtype is 2, only password is needed. Other values are invalid.
                // The username is therefore only required once we know the server asked for it.
                let username = match credentials_subtype.subtype {
                    CredentialsRequirement::UsernamePassword => {
                        Some(self.identity.username.as_deref().ok_or_else(|| {
                            ConnectorError::bad_credentials(
                                "username is required for RSA-AES username/password authentication",
                            )
                        })?)
                    }
                    CredentialsRequirement::Password => None,
                };

                let username_size = username.map_or(0, |username| username.len().min(usize::from(u8::MAX)));
                let password_size = self.identity.password.as_ref().len().min(usize::from(u8::MAX));

                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "1 + u8::MAX + 1 + u8::MAX = 513, which can't overflow usize"
                )]
                let mut credentials = Vec::with_capacity(
                    1 /* length-username */ + username_size + 1 /* length-password */ + password_size,
                );

                // The username and password should be UTF-8 encoded.
                if let Some(username) = username {
                    let username_size = u8::try_from(username_size).expect("`username_size` <= u8::MAX");
                    credentials.push(username_size);

                    let (username, _) = username.as_bytes().split_at(usize::from(username_size));

                    credentials.extend_from_slice(username);
                } else {
                    credentials.push(0); // no username
                }

                let password_size = u8::try_from(password_size).expect("`password_size` <= u8::MAX");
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
            // Paused for approval: read nothing. The driver resumes by approving then stepping.
            RsaAesNeAuthState::AwaitingServerKeyApproval { .. } => None,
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
        .expect("we collect 16 elements so we mustn't fail here")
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

    fn pending_server_key(&self) -> Option<ServerRsaPublicKey> {
        if let RsaAesNeAuthState::AwaitingServerKeyApproval(data) = &self.state
            && let Some(data) = &**data
            && !data.approved
        {
            return Some(server_rsa_public_key(&data.server_key));
        }

        None
    }

    fn approve_server_key(&mut self) {
        if let RsaAesNeAuthState::AwaitingServerKeyApproval(data) = &mut self.state
            && let Some(data) = &mut **data
        {
            data.approved = true;
        }
    }
}

/// Encodes the client's RSA public key as a `PublicKeyExchange` message into `output`.
fn encode_client_public_key(client_key: &RsaPrivateKey, output: &mut WriteBuf) -> ConnectorResult<usize> {
    let modulus = client_key.n().as_ref();
    PublicKeyExchange {
        modulus: VncSlice::from_slice(modulus.to_be_bytes().as_ref()),
        public_exponent: calculate_public_exponent(client_key).into(),
    }
    .encode_buf(output)
    .map_err(ConnectorError::payload)
}

/// Extracts a server's RSA public key into the transport-agnostic [`ServerRsaPublicKey`] surfaced
/// to the client for verification.
fn server_rsa_public_key(server_key: &RsaPublicKey) -> ServerRsaPublicKey {
    // Both components are minimally encoded (canonical big-endian, no leading zero padding), so
    // equivalent keys always produce the same value the client verifies/pins — rather than the
    // modulus-width-padded form `calculate_public_exponent` produces for the RA2 wire.
    ServerRsaPublicKey {
        modulus: server_key.n().as_ref().to_be_bytes_trimmed_vartime().into_vec(),
        public_exponent: server_key.e().to_be_bytes_trimmed_vartime().into_vec(),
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
fn arbitrary_cipher(u: &mut arbitrary::Unstructured<'_>) -> arbitrary::Result<Eax<Aes128>> {
    let key: [u8; 16] = u.arbitrary()?;
    Ok(Eax::<Aes128>::new(&key.into()))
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

    pub fn decrypt(&mut self, message: RsaAesMessage<'_>) -> Result<Vec<u8>, ironvnc_core::Error> {
        let msg_size = message.body_length()?;
        let msg_size: u16 = cast_length!(msg_size, "RsaAex decrypt", "message size")?;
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
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`modulus.len()` >= `public_exponent.len()`, so it can't overflow"
        )]
        let mut padding = vec![0u8; modulus.len() - public_exponent.len()];
        padding.extend_from_slice(&public_exponent);
        public_exponent = padding;
    }

    public_exponent
}

#[cfg(feature = "arbitrary")]
mod arbitrary_impl {
    use rsa::{BoxedUint, RsaPrivateKey, RsaPublicKey};

    const COMMON_E: [u8; 8] = [0, 0, 0, 0, 0, 1, 0, 1];
    const KEY_1_N: [u8; 256] = [
        212, 75, 184, 78, 163, 168, 113, 27, 178, 178, 76, 213, 102, 174, 124, 19, 73, 219, 245, 28, 237, 100, 220,
        208, 157, 189, 86, 65, 174, 221, 153, 248, 63, 2, 167, 178, 244, 104, 225, 175, 189, 28, 233, 83, 23, 165, 64,
        221, 42, 211, 254, 8, 209, 210, 177, 18, 77, 201, 103, 13, 65, 26, 125, 58, 193, 72, 47, 36, 182, 20, 150, 130,
        42, 248, 8, 194, 158, 62, 85, 17, 17, 174, 64, 163, 107, 139, 28, 90, 121, 96, 8, 157, 1, 55, 88, 95, 47, 191,
        139, 86, 234, 89, 218, 28, 119, 8, 20, 233, 35, 201, 57, 173, 119, 117, 61, 82, 150, 217, 178, 202, 215, 215,
        101, 208, 142, 111, 243, 221, 109, 201, 220, 173, 245, 72, 217, 212, 80, 227, 167, 191, 168, 146, 69, 62, 136,
        61, 14, 214, 172, 251, 143, 54, 137, 164, 143, 11, 143, 41, 220, 94, 236, 66, 223, 88, 28, 70, 151, 169, 170,
        214, 38, 61, 81, 181, 249, 124, 103, 202, 224, 68, 12, 123, 116, 79, 210, 253, 7, 21, 85, 243, 92, 143, 61, 67,
        233, 165, 71, 90, 99, 79, 22, 30, 201, 199, 30, 199, 46, 0, 168, 154, 133, 170, 167, 221, 158, 139, 137, 68,
        183, 125, 119, 132, 40, 210, 182, 124, 74, 129, 169, 16, 73, 23, 116, 127, 180, 48, 100, 198, 186, 219, 231,
        24, 131, 58, 64, 124, 124, 3, 170, 148, 160, 19, 182, 122, 181, 125,
    ];
    const KEY_1_D: [u8; 384] = [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 101, 85, 39, 74, 82, 15, 234, 189, 95, 212, 127, 156, 53, 1,
        0, 52, 108, 194, 211, 2, 213, 197, 153, 40, 242, 194, 23, 84, 14, 213, 179, 210, 172, 176, 229, 191, 35, 174,
        148, 91, 64, 23, 118, 191, 180, 191, 170, 112, 103, 42, 253, 76, 212, 106, 143, 30, 191, 134, 108, 236, 4, 177,
        82, 41, 35, 109, 3, 35, 176, 205, 174, 241, 190, 244, 217, 169, 155, 195, 0, 243, 190, 206, 192, 7, 193, 35,
        139, 139, 27, 248, 92, 228, 36, 90, 120, 146, 38, 198, 117, 10, 45, 158, 105, 223, 192, 105, 89, 33, 215, 117,
        11, 84, 227, 122, 80, 165, 5, 96, 48, 89, 102, 33, 104, 117, 222, 39, 77, 236, 250, 184, 144, 161, 158, 51,
        227, 136, 167, 97, 242, 165, 74, 86, 237, 59, 0, 151, 98, 242, 78, 45, 177, 99, 91, 108, 61, 209, 252, 119, 80,
        195, 73, 220, 181, 220, 196, 40, 37, 24, 187, 95, 129, 17, 227, 195, 175, 109, 106, 26, 231, 150, 29, 22, 90,
        74, 55, 103, 48, 251, 205, 99, 203, 130, 111, 16, 186, 252, 121, 227, 166, 248, 71, 164, 180, 52, 83, 123, 213,
        229, 105, 208, 198, 112, 117, 23, 86, 36, 136, 163, 34, 220, 9, 247, 20, 22, 155, 251, 109, 95, 242, 162, 210,
        255, 194, 251, 93, 237, 35, 229, 140, 252, 222, 215, 91, 83, 99, 194, 76, 168, 221, 99, 140, 168, 242, 125,
        242, 57,
    ];
    const KEY_2_N: [u8; 256] = [
        233, 13, 146, 18, 113, 239, 213, 85, 108, 192, 234, 158, 180, 19, 249, 101, 162, 58, 97, 48, 33, 65, 190, 19,
        23, 55, 118, 133, 121, 105, 1, 197, 128, 107, 220, 213, 162, 96, 92, 176, 182, 7, 112, 89, 190, 159, 20, 126,
        197, 178, 209, 227, 88, 46, 60, 32, 41, 84, 219, 52, 2, 137, 11, 180, 241, 171, 149, 241, 144, 133, 195, 154,
        58, 141, 69, 194, 145, 83, 15, 174, 94, 215, 234, 24, 130, 53, 2, 96, 30, 34, 128, 169, 87, 22, 224, 84, 210,
        223, 250, 90, 246, 28, 112, 120, 209, 163, 10, 235, 153, 58, 157, 72, 158, 14, 169, 36, 193, 91, 150, 77, 58,
        138, 80, 74, 54, 215, 112, 242, 237, 206, 5, 145, 253, 55, 74, 27, 79, 220, 102, 96, 14, 172, 217, 202, 248,
        136, 71, 237, 223, 137, 242, 227, 100, 228, 193, 106, 135, 175, 76, 235, 81, 146, 120, 255, 43, 151, 104, 58,
        49, 117, 168, 71, 63, 56, 128, 179, 7, 9, 162, 232, 119, 197, 38, 131, 115, 216, 215, 223, 123, 77, 95, 101,
        67, 31, 178, 123, 229, 201, 118, 169, 207, 78, 48, 31, 11, 97, 189, 171, 148, 102, 225, 4, 87, 219, 116, 24,
        235, 225, 79, 81, 19, 77, 37, 115, 146, 141, 125, 103, 49, 86, 82, 190, 9, 239, 101, 8, 65, 201, 54, 124, 226,
        81, 2, 145, 103, 209, 103, 150, 8, 36, 220, 1, 102, 191, 147, 125,
    ];
    const KEY_2_D: [u8; 384] = [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 51, 129, 128, 74, 251, 75, 90, 6, 171, 38, 103, 179, 243,
        112, 134, 169, 227, 148, 171, 110, 11, 171, 143, 234, 128, 51, 13, 202, 169, 238, 127, 41, 187, 28, 27, 142,
        75, 120, 168, 131, 149, 119, 71, 105, 78, 43, 178, 71, 226, 65, 135, 9, 139, 175, 140, 50, 63, 112, 53, 145,
        229, 13, 140, 188, 204, 188, 115, 67, 20, 1, 188, 29, 21, 219, 171, 19, 57, 50, 246, 64, 63, 77, 208, 186, 225,
        235, 253, 62, 104, 234, 143, 44, 221, 198, 124, 133, 194, 165, 37, 155, 124, 209, 4, 58, 111, 122, 109, 43,
        108, 141, 251, 188, 212, 209, 192, 168, 18, 227, 190, 240, 10, 132, 15, 2, 151, 228, 61, 93, 199, 33, 123, 192,
        211, 173, 3, 198, 236, 91, 73, 0, 32, 79, 187, 215, 36, 233, 17, 214, 149, 93, 209, 138, 160, 72, 227, 196, 88,
        80, 10, 93, 129, 115, 191, 146, 2, 226, 98, 193, 201, 13, 253, 246, 125, 200, 39, 132, 160, 46, 250, 248, 39,
        90, 126, 203, 145, 175, 183, 130, 229, 149, 176, 217, 190, 100, 240, 173, 143, 12, 104, 148, 230, 8, 90, 244,
        190, 45, 76, 105, 20, 134, 54, 212, 113, 239, 105, 92, 91, 16, 226, 192, 133, 197, 252, 5, 251, 190, 18, 1,
        228, 92, 132, 215, 116, 209, 57, 244, 74, 188, 63, 51, 68, 206, 190, 29, 173, 112, 215, 186, 91, 65, 115, 195,
        217, 92, 211, 129,
    ];

    pub(super) fn arbitrary_public_key(u: &mut arbitrary::Unstructured<'_>) -> arbitrary::Result<RsaPublicKey> {
        let (n, e) = if u.arbitrary::<bool>()? {
            (KEY_1_N, COMMON_E)
        } else {
            (KEY_2_N, COMMON_E)
        };

        let n = BoxedUint::from_be_slice_vartime(&n);
        let e = BoxedUint::from_be_slice_vartime(&e);

        Ok(RsaPublicKey::new(n, e).expect("the provided RSA components are valid"))
    }

    pub(super) fn arbitrary_private_key(u: &mut arbitrary::Unstructured<'_>) -> arbitrary::Result<RsaPrivateKey> {
        let (n, d, e) = if u.arbitrary::<bool>()? {
            (KEY_1_N, KEY_1_D, COMMON_E)
        } else {
            (KEY_2_N, KEY_2_D, COMMON_E)
        };

        let n = BoxedUint::from_be_slice_vartime(&n);
        let e = BoxedUint::from_be_slice_vartime(&e);
        let d = BoxedUint::from_be_slice_vartime(&d);

        Ok(RsaPrivateKey::from_components(n, e, d, Vec::new()).expect("the provided RSA components are valid"))
    }
}
