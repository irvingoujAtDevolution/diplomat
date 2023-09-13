use core::any::Any;
use core::mem::size_of;

use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::vec::VncSlice;
use ironvnc_pdu::{
    cast_length, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing, impl_pdu_pod, Error, IntoOwnedPdu, Pdu,
    PduDecode, PduEncode, PduHint,
};

pub const HASH_SIZE: usize = 20;
const MAC_SIZE: usize = 16;

#[derive(Debug, Copy, Clone)]
pub enum RsaAesPduHint {
    PublicKey,
    Challenge,
    Hash,
    Credentials,
}

impl PduHint for RsaAesPduHint {
    fn as_str(&self) -> &'static str {
        match &self {
            RsaAesPduHint::PublicKey => "PublicKey",
            RsaAesPduHint::Challenge => "Challenge",
            RsaAesPduHint::Hash => "Hash",
            RsaAesPduHint::Credentials => "Credentials",
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug, PartialEq, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct PublicKeyExchange<'a> {
    pub modulus: VncSlice<'a>,
    pub public_exponent: VncSlice<'a>,
}

impl Pdu for PublicKeyExchange<'_> {
    const HINT: &'static dyn PduHint = &RsaAesPduHint::PublicKey;
    const FIXED_PART_SIZE: usize = 4 /* server-key-length */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        let mut src = ReadCursor::new(bytes);
        ensure_fixed_part_size!(in: src);

        let server_key_length: usize = cast_length!(src.read_u32(), "PublicKeyExchange", "server key length")?;
        let components_size = 2 * (server_key_length / 8);
        Ok(Self::FIXED_PART_SIZE + components_size)
    }
}

impl<'de> PduDecode<'de> for PublicKeyExchange<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let server_key_length: usize = cast_length!(src.read_u32(), "PublicKeyExchange", "server key length")?;

        let modulus_size = server_key_length / 8;
        ensure_size!(in: src, size: modulus_size);
        let modulus = src.read_slice(modulus_size).into();

        let public_exponent_size = server_key_length / 8;
        ensure_size!(in: src, size: public_exponent_size);
        let public_exponent = src.read_slice(public_exponent_size).into();

        Ok(Self {
            modulus,
            public_exponent,
        })
    }
}

impl PduEncode for PublicKeyExchange<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        let key_length = self.modulus.len();
        dst.write_u32(cast_length!(key_length * 8, "PublicKeyExchange", "server key length")?);
        dst.write_slice(&self.modulus);

        if self.public_exponent.len() != key_length {
            return Err(Error::InvalidMessage {
                name: "PublicKeyExchange",
                field: "public exponent",
                reason: "public exponent size is not equal to key size",
            });
        }

        dst.write_slice(&self.public_exponent);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        let key_length = self.modulus.len();
        Self::FIXED_PART_SIZE + 2 * key_length
    }
}

impl_pdu_borrowing!(PublicKeyExchange, OwnedPublicKeyExchange);

impl IntoOwnedPdu for PublicKeyExchange<'_> {
    type Owned = OwnedPublicKeyExchange;

    fn into_owned_pdu(self) -> Self::Owned {
        PublicKeyExchange {
            modulus: self.modulus.into_owned(),
            public_exponent: self.public_exponent.into_owned(),
        }
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ChallengeExchange<'a> {
    pub challenge: VncSlice<'a>,
}

impl<'a> Pdu for ChallengeExchange<'a> {
    const HINT: &'static dyn PduHint = &RsaAesPduHint::Challenge;
    const FIXED_PART_SIZE: usize = 2 /* message length */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        let mut src = ReadCursor::new(bytes);
        ensure_fixed_part_size!(in: src);

        let challenge_size = usize::from(src.read_u16());

        Ok(Self::FIXED_PART_SIZE + challenge_size)
    }
}

impl<'de> PduDecode<'de> for ChallengeExchange<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let challenge_size = usize::from(src.read_u16());

        ensure_size!(in: src, size: challenge_size);

        Ok(Self {
            challenge: src.read_slice(challenge_size).into(),
        })
    }
}

impl<'a> PduEncode for ChallengeExchange<'a> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u16(cast_length!(
            self.challenge.len(),
            "ChallengeExchange encode",
            "challenge len"
        )?);
        dst.write_slice(self.challenge.as_bytes());

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.challenge.len()
    }
}

impl_pdu_borrowing!(ChallengeExchange, OwnedChallengeExchange);

impl IntoOwnedPdu for ChallengeExchange<'_> {
    type Owned = OwnedChallengeExchange;

    fn into_owned_pdu(self) -> Self::Owned {
        ChallengeExchange {
            challenge: self.challenge.into_owned(),
        }
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct HashExchange {
    pub hash: [u8; HASH_SIZE],
}

impl Pdu for HashExchange {
    const HINT: &'static dyn PduHint = &RsaAesPduHint::Hash;
    const FIXED_PART_SIZE: usize = HASH_SIZE;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl<'de> PduDecode<'de> for HashExchange {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self { hash: src.read_array() })
    }
}

impl PduEncode for HashExchange {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_array(&self.hash);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl_pdu_pod!(HashExchange);

#[derive(Debug, PartialEq, Copy, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[repr(u8)]
pub enum CredentialsRequirement {
    UsernamePassword = 1,
    Password = 2,
}

impl CredentialsRequirement {
    fn as_u8(&self) -> u8 {
        *self as u8
    }
}

impl TryFrom<u8> for CredentialsRequirement {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(CredentialsRequirement::UsernamePassword),
            2 => Ok(CredentialsRequirement::Password),
            _ => Err(Error::InvalidMessage {
                name: "CredentialsSubtype",
                field: "subtype",
                reason: "unknown subtype value(only 1 and 2 are valid)",
            }),
        }
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct CredentialsSubtype {
    pub subtype: CredentialsRequirement,
}

impl Pdu for CredentialsSubtype {
    const HINT: &'static dyn PduHint = &RsaAesPduHint::Credentials;
    const FIXED_PART_SIZE: usize = size_of::<CredentialsSubtype>();

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl<'de> PduDecode<'de> for CredentialsSubtype {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            subtype: CredentialsRequirement::try_from(src.read_u8())?,
        })
    }
}

impl PduEncode for CredentialsSubtype {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(self.subtype.as_u8());

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl_pdu_pod!(CredentialsSubtype);

#[derive(Debug)]
pub struct RsaAesMessagePduHint;

impl PduHint for RsaAesMessagePduHint {
    fn as_str(&self) -> &'static str {
        "RsaAesMessage"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct RsaAesMessage<'a> {
    pub encrypted_message: VncSlice<'a>,
}

impl<'a> RsaAesMessage<'a> {
    pub fn encrypted_body(&'a self) -> &'a [u8] {
        let (encrypted_body, _) = self.encrypted_message.split_at(self.body_length());
        encrypted_body
    }

    pub fn body_length(&'a self) -> usize {
        self.encrypted_message.len() - MAC_SIZE
    }
}

impl Pdu for RsaAesMessage<'_> {
    const HINT: &'static dyn PduHint = &RsaAesMessagePduHint;
    const FIXED_PART_SIZE: usize = 2 /* encrypted message length */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        let mut src = ReadCursor::new(bytes);
        ensure_fixed_part_size!(in: src);
        let encrypted_message_len = src.read_u16();

        Ok(Self::FIXED_PART_SIZE + usize::from(encrypted_message_len) + MAC_SIZE)
    }
}

impl<'de> PduDecode<'de> for RsaAesMessage<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);
        let encrypted_message_len = usize::from(src.read_u16());

        ensure_size!(in: src, size: encrypted_message_len + MAC_SIZE);

        Ok(Self {
            encrypted_message: src.read_slice(encrypted_message_len + MAC_SIZE).into(),
        })
    }
}

impl PduEncode for RsaAesMessage<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        let size = self
            .encrypted_message
            .len()
            .checked_sub(MAC_SIZE)
            .ok_or(Error::InvalidMessage {
                field: "encrypted message",
                name: "RsaAesMessage",
                reason: "encrypted message size is lest than MAC_SIZE(16 bytes)",
            })?;

        let size: u16 = cast_length!(size, "RsaAesMessage", "encrypted message size")?;
        dst.write_u16(size);
        dst.write_slice(&self.encrypted_message);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.encrypted_message.len()
    }
}

impl_pdu_borrowing!(RsaAesMessage, OwnedRsaAesMessage);

impl<'a> IntoOwnedPdu for RsaAesMessage<'a> {
    type Owned = OwnedRsaAesMessage;

    fn into_owned_pdu(self) -> Self::Owned {
        OwnedRsaAesMessage {
            encrypted_message: self.encrypted_message.into_owned(),
        }
    }
}
