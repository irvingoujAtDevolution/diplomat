use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::any::Any;
use core::fmt::{Debug, Formatter};

use aes::Aes128;
use eax::aead::Aead;
use eax::{aead, Eax, KeyInit};
use ironreal_pdu::rsa_aes::{
    ChallengeExchange, CredentialsRequirement, CredentialsSubtype, HashExchange, PublicKeyExchange, RsaAesMessage,
    HASH_SIZE,
};
use ironvnc_pdu::cursor::WriteCursor;
use ironvnc_pdu::handshake::SecurityType;
use ironvnc_pdu::vec::VncSlice;
use ironvnc_pdu::{cast_length, PduDecode, PduEncode};
use num_bigint_dig::BigUint;
use rsa::traits::PublicKeyParts;
use rsa::{Pkcs1v15Encrypt, RsaPrivateKey, RsaPublicKey};
use sha1::Digest;
use sha1::Sha1;

use crate::alloc::string::ToString;
use crate::client::GenericAuthIdentity;
use crate::decryptor::{Decryptor, NoneDecryptor};
use crate::encryptor::{Encryptor, NoneEncryptor};
use crate::rand::VncRand;
use crate::secret::Secret;
use crate::security_handshake::SecurityHandshake;
use crate::{Error, NextFrameInfo, Sequence, SessionResultExt, State};

const RSA_KEY_SIZE: usize = 2048;
const RANDOM_SIZE: usize = 16;
const SESSION_KEY_SIZE: usize = 16;

pub struct RsaAesNeAuthIdentity {
    username: String,
    password: Secret<String>,
    rand: Box<dyn VncRand>,
}

impl Debug for RsaAesNeAuthIdentity {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RsaAesAuthIdentity")
            .field("username", &self.username)
            .field("password", &self.password)
            .finish()
    }
}

impl Clone for RsaAesNeAuthIdentity {
    fn clone(&self) -> Self {
        Self {
            username: self.username.clone(),
            password: self.password.clone(),
            rand: self.rand.boxed_clone(),
        }
    }
}

impl TryFrom<GenericAuthIdentity> for RsaAesNeAuthIdentity {
    type Error = Error;

    fn try_from(value: GenericAuthIdentity) -> Result<Self, Self::Error> {
        let GenericAuthIdentity {
            username,
            password,
            rand,
            ..
        } = value;

        Ok(Self {
            username: username.ok_or(Error::new("Username is required for RSA-AES authentication"))?,
            password: password.ok_or(Error::new("Password is required for RSA-AES authentication"))?,
            rand: rand.ok_or(Error::new("Rand is required for RSA-AEX authentication"))?,
        })
    }
}

#[derive(Debug, Clone)]
struct ChallengeExchangeStateData {
    server_key: RsaPublicKey,
    client_key: RsaPrivateKey,
}

#[derive(Debug, Clone)]
struct HashExchangeStateData {
    client_random: [u8; RANDOM_SIZE],
    server_random: [u8; RANDOM_SIZE],
    server_key: RsaPublicKey,
    client_key: RsaPrivateKey,
}

#[derive(Default, Clone, Debug)]
enum RsaAesNeAuthState {
    #[default]
    PublicKeyExchange,
    ChallengeExchange(Box<Option<ChallengeExchangeStateData>>),
    HashExchange(Box<Option<HashExchangeStateData>>),
    CredentialsExchange,
    Final,
}

impl State for RsaAesNeAuthState {
    fn name(&self) -> &'static str {
        match self {
            RsaAesNeAuthState::PublicKeyExchange => "PublicKeyExchange",
            RsaAesNeAuthState::ChallengeExchange { .. } => "ChallengeExchange",
            RsaAesNeAuthState::HashExchange { .. } => "HashExchange",
            RsaAesNeAuthState::CredentialsExchange => "CredentialsExchange",
            RsaAesNeAuthState::Final => "Final",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, RsaAesNeAuthState::Final)
    }

    fn boxed_clone(&self) -> Box<dyn State> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Clone, Debug)]
pub struct RsaAesNeSecurityHandshake {
    identity: RsaAesNeAuthIdentity,
    context: Option<RA2Context>,
    state: RsaAesNeAuthState,
}

impl RsaAesNeSecurityHandshake {
    pub fn new(identity: RsaAesNeAuthIdentity) -> Self {
        Self {
            identity,
            context: None,
            state: Default::default(),
        }
    }
}

impl Sequence for RsaAesNeSecurityHandshake {
    fn step(&mut self, input: &[u8], output: &mut Vec<u8>) -> Result<usize, Error> {
        match &mut self.state {
            RsaAesNeAuthState::PublicKeyExchange => {
                let PublicKeyExchange {
                    modulus,
                    public_exponent,
                } = PublicKeyExchange::decode(input)?;
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // After this security type is selected, the server sends its RSA public key. The public key, i.e.,
                // the modulus and the public exponent, are big-endian unsigned integers.
                // If the key length is too small or too big, the client will disconnect.
                let server_key = RsaPublicKey::new(
                    BigUint::from_bytes_be(modulus.as_bytes()),
                    BigUint::from_bytes_be(public_exponent.as_bytes()),
                )
                .map_err(|err| {
                    Error::new("Failed to create server RSA public key from parts")
                        .with_reason(err.to_string().into())
                        .with_state(&self.state)
                })?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // The client should verify the server's public key to ensure that it is trustworthy.
                // Then the client also sends its public key.
                let client_key = RsaPrivateKey::new(&mut self.identity.rand.as_mut(), RSA_KEY_SIZE).map_err(|err| {
                    Error::new("Failed to generate RSA private key")
                        .with_reason(err.to_string().into())
                        .with_state(&self.state)
                })?;

                let modulus = client_key.n().to_bytes_be();
                // add padding to public exponent if needed
                let mut public_exponent = vec![0u8; modulus.len() - client_key.e().bits() / 8];
                public_exponent.extend_from_slice(&client_key.e().to_bytes_be());
                let key_exchange = PublicKeyExchange {
                    modulus: modulus.into(),
                    public_exponent: public_exponent.into(),
                };

                output.resize(key_exchange.frame_length(), 0);
                key_exchange.encode(output)?;

                self.state = RsaAesNeAuthState::ChallengeExchange(Box::new(Some(ChallengeExchangeStateData {
                    server_key,
                    client_key,
                })));

                Ok(key_exchange.frame_length())
            }
            RsaAesNeAuthState::ChallengeExchange(challenge_exchange) => {
                let ChallengeExchangeStateData { client_key, server_key } = challenge_exchange
                    .take()
                    .expect("This state is not expected to be reentrant");
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // The server generates a random number of 16 bytes and encrypts it with the client's public key.
                // The EME-PKCS1-v1_5 padding algorithm is used. Th
                // Then the server sends the encrypted random number.
                // The server's random number is decrypted with the client's private key.
                let ChallengeExchange { challenge } = ChallengeExchange::decode(input)?;
                let server_random = client_key
                    .decrypt(Pkcs1v15Encrypt, challenge.as_bytes())
                    .map_err(|err| {
                        Error::new("Failed to decrypt server challenge")
                            .with_reason(err.to_string().into())
                            .with_state(&self.state)
                    })?;

                if server_random.len() != RANDOM_SIZE {
                    return Err(Error::new("Invalid server challenge")
                        .with_reason(
                            format!(
                                "server challenge have to be 16 bytes, but got challenge with {} bytes",
                                server_random.len()
                            )
                            .into(),
                        )
                        .with_state(&self.state));
                }

                let server_random: [u8; RANDOM_SIZE] =
                    server_random.try_into().expect("We check above if we can do this cast");

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // The client also generates a random number of 16 bytes,
                // encrypts it with the server's public key and then sends it.
                // The client's random number is decrypted with the server's private key.
                let mut client_random = [0; RANDOM_SIZE];
                self.identity.rand.fill_bytes(&mut client_random);

                let client_challenge = server_key
                    .encrypt(&mut self.identity.rand.as_mut(), Pkcs1v15Encrypt, &client_random)
                    .map_err(|_| {
                        Error::new("Failed to encrypt client random with server public key").with_state(&self.state)
                    })?;

                let client_challenge_msg = ChallengeExchange {
                    challenge: VncSlice::from_slice(&client_challenge),
                };

                output.resize(client_challenge_msg.frame_length(), 0);
                client_challenge_msg.encode(output)?;

                self.state = RsaAesNeAuthState::HashExchange(Box::new(Some(HashExchangeStateData {
                    client_random,
                    server_random,
                    server_key,
                    client_key,
                })));

                Ok(client_challenge_msg.frame_length())
            }
            RsaAesNeAuthState::HashExchange(hash_exchange) => {
                let HashExchangeStateData {
                    client_random,
                    server_random,
                    server_key,
                    client_key,
                } = hash_exchange
                    .take()
                    .expect("This state is not expected to be reentrant");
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
                let mut context = RA2Context::new(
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

                let message = RsaAesMessage::decode(input).map_err(|err| Error::from(err).with_state(&self.state))?;
                let decoded_hash = context.decrypt(&message.encrypted_message)?;

                let HashExchange { hash: server_hash } =
                    HashExchange::decode(&decoded_hash).map_err(|err| Error::from(err).with_state(&self.state))?;

                //  https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                //  After decrypting the client hash, the server should compare the received client hash with the one it computes itself.
                //  Vice versa.
                let server_hash_precompute: [u8; HASH_SIZE] =
                    compute_hash(&server_key, &client_key).map_err(|err| Error::from(err).with_state(&self.state))?;

                if server_hash_precompute != server_hash {
                    return Err(Error::new("Server hash verification failed")
                        .with_reason(
                            format!(
                                "Precomputed server hash doesn't match server's one(precomputed: {:02X?}, actual: {:02X?})",
                                server_hash_precompute, server_hash
                            )
                                .into(),
                        )
                        .with_state(&self.state));
                }

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // The client computes and sends the encrypted client hash:
                // ```
                //  ClientHash = SHA1(ClientPublicKey || ServerPublicKey)
                // ```
                let client_hash =
                    compute_hash(&client_key, &server_key).map_err(|err| Error::from(err).with_state(&self.state))?;

                let encrypted_client_hash = context.encrypt(&client_hash).map_err(|err| {
                    Error::new("Failed to encrypt client hash")
                        .with_reason(err.to_string().into())
                        .with_state(&self.state)
                })?;

                output.resize(encrypted_client_hash.len(), 0);
                let mut dst = WriteCursor::new(output);
                dst.write_slice(&encrypted_client_hash);

                self.state = RsaAesNeAuthState::CredentialsExchange;
                self.context = Some(context);

                Ok(encrypted_client_hash.len())
            }
            RsaAesNeAuthState::CredentialsExchange => {
                let context = self
                    .context
                    .as_mut()
                    .expect("RA2Context must be present at CredentialsExchange state");

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                // The server sends the subtype to let client know what credentials are needed.
                let message = context.decrypt(input)?;
                let credentials_subtype = CredentialsSubtype::decode(&message)?;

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
                        )?;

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
                )?;
                credentials.push(password_size);

                let (password, _) = self
                    .identity
                    .password
                    .as_ref()
                    .as_bytes()
                    .split_at(usize::from(password_size));
                credentials.extend_from_slice(password);

                let encrypted_credentials = context.encrypt(&credentials).with_state(&self.state)?;
                output.resize(encrypted_credentials.len(), 0);

                let mut dst = WriteCursor::new(output);
                dst.write_slice(&encrypted_credentials);

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#725rsa-aes-security-type
                //  After that the server continues with the encrypted SecurityResult message.
                self.state = RsaAesNeAuthState::Final;

                Ok(encrypted_credentials.len())
            }
            RsaAesNeAuthState::Final => Err(Error::new("RSA-AES authentication is finished")),
        }
    }

    fn next_frame_info(&self, bytes: &[u8]) -> NextFrameInfo {
        match self.state {
            RsaAesNeAuthState::PublicKeyExchange => {
                expect_next_frame!(PublicKeyExchange, bytes)
            }
            RsaAesNeAuthState::ChallengeExchange { .. } => {
                expect_next_frame!(ChallengeExchange, bytes)
            }
            RsaAesNeAuthState::HashExchange { .. } => {
                expect_next_frame!(HashExchange, bytes)
            }
            RsaAesNeAuthState::CredentialsExchange { .. } => {
                expect_next_frame!(CredentialsSubtype, bytes)
            }
            RsaAesNeAuthState::Final => NextFrameInfo::Unexpected,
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
        .expect("We collect 16 elements so we mustn't fail here")
}

fn compute_hash(
    first_key: &dyn PublicKeyParts,
    second_key: &dyn PublicKeyParts,
) -> Result<[u8; HASH_SIZE], ironvnc_pdu::Error> {
    let first_key = PublicKeyExchange {
        modulus: first_key.n().to_bytes_be().into(),
        public_exponent: first_key.e().to_bytes_be().into(),
    };

    let second_key = PublicKeyExchange {
        modulus: second_key.n().to_bytes_be().into(),
        public_exponent: second_key.e().to_bytes_be().into(),
    };

    let mut first_key_raw = vec![0u8; first_key.frame_length()];
    first_key.encode(&mut first_key_raw)?;

    let mut second_key_raw = vec![0u8; second_key.frame_length()];
    second_key.encode(&mut second_key_raw)?;

    let mut hasher = Sha1::new();

    hasher.update(&first_key_raw);

    hasher.update(&second_key_raw);

    Ok(hasher.finalize().try_into().unwrap())
}

impl SecurityHandshake for RsaAesNeSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::RSA_AES_UNENCRYPTED
    }

    fn encryptor(&self) -> Result<Box<dyn Encryptor>, Error> {
        Ok(Box::<NoneEncryptor>::default())
    }

    fn decryptor(&self) -> Result<Box<dyn Decryptor>, Error> {
        Ok(Box::<NoneDecryptor>::default())
    }

    fn boxed_clone(&self) -> Box<dyn SecurityHandshake> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct RA2Context {
    client_cipher: Eax<Aes128>,
    client_nonce: Secret<[u8; 16]>,
    server_cipher: Eax<Aes128>,
    server_nonce: Secret<[u8; 16]>,
}

impl RA2Context {
    fn new(client_session_key: [u8; SESSION_KEY_SIZE], server_session_key: [u8; SESSION_KEY_SIZE]) -> Self {
        Self {
            client_cipher: Eax::<Aes128>::new(&client_session_key.into()),
            client_nonce: Secret::new([0; 16]),
            server_cipher: Eax::<Aes128>::new(&server_session_key.into()),
            server_nonce: Secret::new([0; 16]),
        }
    }
}

impl Debug for RA2Context {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RA2Context")
            .field("client-nonce", &self.client_nonce)
            .field("server-nonce", &self.client_nonce)
            .finish()
    }
}

impl Decryptor for RA2Context {
    fn decrypt(&mut self, payload: &[u8]) -> Result<Vec<u8>, Error> {
        let message = RsaAesMessage::decode(payload)?;

        let msg_size: u16 = cast_length!(message.body_length(), "RsaAex decrypt", "message size")?;
        let payload = aead::Payload {
            msg: &message.encrypted_message,
            aad: &msg_size.to_be_bytes(),
        };

        let decrypted = self
            .server_cipher
            .decrypt(self.server_nonce.as_ref().into(), payload)
            .map_err(|err| Error::new("AES-EAX decryption failed").with_reason(err.to_string().into()))?;

        for item in self.server_nonce.as_mut().iter_mut() {
            if *item + 1 == 255 {
                continue;
            } else {
                *item += 1;
                break;
            }
        }

        Ok(decrypted)
    }
}

impl Encryptor for RA2Context {
    fn encrypt(&mut self, payload: &[u8]) -> Result<Vec<u8>, Error> {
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
            .map_err(|err| Error::new("AES-EAX decryption failed").with_reason(err.to_string().into()))?;

        let message = RsaAesMessage {
            encrypted_message: VncSlice::from_slice(&encrypted),
        };

        let mut raw_msg = vec![0u8; message.frame_length()];

        message.encode(&mut raw_msg)?;

        for item in self.client_nonce.as_mut().iter_mut() {
            if *item + 1 == 255 {
                continue;
            } else {
                *item += 1;
                break;
            }
        }

        Ok(raw_msg)
    }
}
