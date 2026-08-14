use aes::cipher::block_padding::NoPadding;
use aes::cipher::{Array, BlockModeDecrypt as _, BlockModeEncrypt as _, InOutBuf, KeyInit as _, KeyIvInit as _};
use anyhow::anyhow;
use cts::{Decrypt as _, EcbCs2};
use ironard_pdu::{ArdEncryptedMessageBody, OwnedArdEncryptedMessage};
use ironvnc_core::{Decode as _, Encode as _, Error, ErrorContext, Secret, VncSlice};
use ironvnc_session::SessionResult;
use sha1::{Digest as _, Sha1};
use subtle::ConstantTimeEq as _;

use crate::AES128_KEY_LEN;

const AES_CIPHER_BLOCK_SIZE: usize = 16;
const SHA1_HASH_LEN: usize = 20;

pub struct ArdEncryptionContext {
    key: Secret<[u8; AES128_KEY_LEN]>,
    client_iv: Secret<[u8; AES_CIPHER_BLOCK_SIZE]>,
    server_iv: Secret<[u8; AES_CIPHER_BLOCK_SIZE]>,
    client_seq_num: u32,
    server_seq_num: u32,
}

impl ArdEncryptionContext {
    pub fn new(key: Secret<[u8; AES128_KEY_LEN]>, iv: Secret<[u8; AES_CIPHER_BLOCK_SIZE]>) -> Self {
        Self {
            key,
            client_iv: iv.clone(),
            server_iv: iv,
            client_seq_num: 0,
            server_seq_num: 0,
        }
    }

    #[expect(clippy::missing_panics_doc, reason = "the panics never happen")]
    pub fn decrypt(&mut self, mut message: OwnedArdEncryptedMessage) -> Result<Vec<u8>, Error> {
        let encrypted_len = message.encrypted_message.len();

        if !encrypted_len.is_multiple_of(AES_CIPHER_BLOCK_SIZE) || encrypted_len < 2 * AES_CIPHER_BLOCK_SIZE {
            return Err(Error::Other {
                context: ErrorContext::new("encrypted ARD message size")
                    .with_reason(format!("invalid encrypted size: {encrypted_len}")),
            });
        }

        // The IV for the next decryption is the previous ciphertext block.
        let next_iv = message
            .encrypted_message
            .split_last_chunk::<AES_CIPHER_BLOCK_SIZE>()
            .map(|(_, iv)| *iv)
            .expect("encrypted_message.len() is multiple of AES_CIPHER_BLOCK_SIZE");

        type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;
        let plaintext = Aes128CbcDec::new(self.key.as_ref().into(), self.server_iv.as_ref().into())
            .decrypt_padded::<NoPadding>(&mut message.encrypted_message)
            .expect("input length is guaranteed to be multiple of cipher block size");

        self.server_iv = Secret::new(next_iv);

        let Some((plaintext_body, secure_checksum)) = plaintext.split_last_chunk::<SHA1_HASH_LEN>() else {
            return Err(Error::Other {
                context: ErrorContext::new("ArdEncryptedMessage decoded message is too small")
                    .with_reason(format!("decoded message size: {}", plaintext.len())),
            });
        };

        // Secure hash: [seq_num + data_len + data + padding]
        let mut hasher = Sha1::default();
        hasher.update(self.server_seq_num.to_be_bytes());
        hasher.update(plaintext_body);
        let checksum = hasher.finalize();

        if !bool::from(checksum.as_slice().ct_eq(secure_checksum)) {
            return Err(Error::InvalidMessage {
                name: "ArdDecryptedMessage",
                field: "secure checksum",
                reason: "integrity check failed",
            });
        }

        let out = ArdEncryptedMessageBody::decode(plaintext_body)?
            .data
            .into_inner()
            .to_vec();

        self.server_seq_num = self.server_seq_num.wrapping_add(1);

        Ok(out)
    }

    #[expect(clippy::missing_panics_doc, reason = "the panics never happen")]
    pub fn encrypt(&mut self, data: &[u8]) -> Result<OwnedArdEncryptedMessage, Error> {
        let mut body = ArdEncryptedMessageBody {
            data: VncSlice::from_slice(data),
        }
        .encode_vec()?;

        let mut hasher = Sha1::default();
        hasher.update(self.client_seq_num.to_be_bytes());
        hasher.update(&body);

        body.extend_from_slice(&hasher.finalize());

        let body_len = body.len();

        if !body_len.is_multiple_of(AES_CIPHER_BLOCK_SIZE) {
            return Err(Error::Other {
                context: ErrorContext::new("ARD encrypted message body size is not a multiple of AES block size")
                    .with_reason(format!("message size: {body_len}, block size: {AES_CIPHER_BLOCK_SIZE}")),
            });
        }

        if body_len > usize::from(u16::MAX) {
            return Err(Error::Other {
                context: ErrorContext::new("encrypted ARD message is too large")
                    .with_reason(format!("message size: {body_len}, maximum size: {}", u16::MAX)),
            });
        }

        type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;
        let _ = Aes128CbcEnc::new(self.key.as_ref().into(), self.client_iv.as_ref().into())
            .encrypt_padded::<NoPadding>(&mut body, body_len)
            .expect("input length is guaranteed to be multiple of cipher block size");

        // The IV for the next encryption is the previous ciphertext block.
        self.client_iv = body
            .split_last_chunk::<AES_CIPHER_BLOCK_SIZE>()
            .map(|(_, iv)| Secret::new(*iv))
            .expect("encrypted_message.len() is multiple of AES_CIPHER_BLOCK_SIZE");

        self.client_seq_num = self.client_seq_num.wrapping_add(1);

        let encrypted_message = OwnedArdEncryptedMessage {
            encrypted_message: VncSlice::from(body),
        };

        Ok(encrypted_message)
    }

    pub fn key(&self) -> &Secret<[u8; AES128_KEY_LEN]> {
        &self.key
    }

    pub fn client_iv(&self) -> &Secret<[u8; AES_CIPHER_BLOCK_SIZE]> {
        &self.client_iv
    }
}

pub(crate) fn aes128_ecb_decrypt_bytes_in_place(
    key: &Secret<[u8; AES128_KEY_LEN]>,
    bytes: &mut [u8],
) -> SessionResult<()> {
    type Aes128EcbDec = EcbCs2<aes::Aes128>;
    let key = Array::from(*key.as_ref());
    let inout = InOutBuf::from(bytes);
    Aes128EcbDec::new(&key)
        .decrypt_inout(inout)
        .map_err(|_| anyhow!("Aes128EcbDec decryption failed: message is smaller than cipher's block size"))?;

    Ok(())
}
