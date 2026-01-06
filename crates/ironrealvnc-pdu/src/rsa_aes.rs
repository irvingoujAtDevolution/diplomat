use core::mem::size_of;

use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, StaticName as _, VncSlice, WriteCursor,
    cast_length, check_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing, impl_pdu_pod,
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

impl Hint for RsaAesPduHint {
    fn as_str(&self) -> &'static str {
        match &self {
            RsaAesPduHint::PublicKey => "PublicKey",
            RsaAesPduHint::Challenge => "Challenge",
            RsaAesPduHint::Hash => "Hash",
            RsaAesPduHint::Credentials => "Credentials",
        }
    }
}

#[derive(Debug, PartialEq, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct PublicKeyExchange<'a> {
    pub modulus: VncSlice<'a>,
    pub public_exponent: VncSlice<'a>,
}

impl StaticHint for PublicKeyExchange<'_> {
    const HINT: &'static dyn Hint = &RsaAesPduHint::PublicKey;
}

impl FindLength for PublicKeyExchange<'_> {
    const FIXED_PART_SIZE: usize = 4 /* server-key-length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut src = ReadCursor::new(bytes);
        check_fixed_part_size!(in: src);

        let server_key_length: usize = cast_length!(src.read_u32(), "PublicKeyExchange", "server key length")?;
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "2 * (u16::MAX / 8) = 16_382 which can't overflow usize"
        )]
        let components_size = 2 * (server_key_length / 8);
        #[expect(clippy::arithmetic_side_effects, reason = "`components_size` max value is 16_382")]
        Ok(Some(Self::FIXED_PART_SIZE + components_size))
    }
}

impl<'de> Decode<'de> for PublicKeyExchange<'de> {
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

impl Encode for PublicKeyExchange<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        let key_length = self.modulus.len();
        let Some(key_bits_length) = key_length.checked_mul(8) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "key_bits_length",
            });
        };
        dst.write_u32(cast_length!(key_bits_length, "PublicKeyExchange", "server key length")?);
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

    fn frame_length(&self) -> usize {
        let key_length = self.modulus.len();
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(key_length.saturating_mul(2));
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl_pdu_borrowing!(PublicKeyExchange, OwnedPublicKeyExchange);

impl IntoOwned for PublicKeyExchange<'_> {
    type Owned = OwnedPublicKeyExchange;

    fn into_owned(self) -> Self::Owned {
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

impl StaticHint for ChallengeExchange<'_> {
    const HINT: &'static dyn Hint = &RsaAesPduHint::Challenge;
}

impl FindLength for ChallengeExchange<'_> {
    const FIXED_PART_SIZE: usize = 2 /* message length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut src = ReadCursor::new(bytes);
        check_fixed_part_size!(in: src);

        let challenge_size = usize::from(src.read_u16());
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`challenge_size` max value is u16::MAX, which can't overflow usize \
        if we add `Self::FIXED_PART_SIZE`"
        )]
        Ok(Some(Self::FIXED_PART_SIZE + challenge_size))
    }
}

impl<'de> Decode<'de> for ChallengeExchange<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let challenge_size = usize::from(src.read_u16());

        ensure_size!(in: src, size: challenge_size);

        Ok(Self {
            challenge: src.read_slice(challenge_size).into(),
        })
    }
}

impl Encode for ChallengeExchange<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u16(cast_length!(
            self.challenge.len(),
            "ChallengeExchange encode",
            "challenge len"
        )?);
        dst.write_slice(self.challenge.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(self.challenge.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl_pdu_borrowing!(ChallengeExchange, OwnedChallengeExchange);

impl IntoOwned for ChallengeExchange<'_> {
    type Owned = OwnedChallengeExchange;

    fn into_owned(self) -> Self::Owned {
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

impl StaticHint for HashExchange {
    const HINT: &'static dyn Hint = &RsaAesPduHint::Hash;
}

impl FindLength for HashExchange {
    const FIXED_PART_SIZE: usize = HASH_SIZE;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl<'de> Decode<'de> for HashExchange {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self { hash: src.read_array() })
    }
}

impl Encode for HashExchange {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_array(&self.hash);

        Ok(())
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
    #[expect(
        clippy::as_conversions,
        reason = "guarantees discriminant layout, and as is the only way to cast enum -> primitive"
    )]
    fn as_u8(self) -> u8 {
        self as u8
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

impl StaticHint for CredentialsSubtype {
    const HINT: &'static dyn Hint = &RsaAesPduHint::Credentials;
}

impl FindLength for CredentialsSubtype {
    const FIXED_PART_SIZE: usize = size_of::<CredentialsSubtype>();

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl<'de> Decode<'de> for CredentialsSubtype {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            subtype: CredentialsRequirement::try_from(src.read_u8())?,
        })
    }
}

impl Encode for CredentialsSubtype {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(self.subtype.as_u8());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl_pdu_pod!(CredentialsSubtype);

#[derive(Debug)]
pub struct RsaAesMessagePduHint;

impl Hint for RsaAesMessagePduHint {
    fn as_str(&self) -> &'static str {
        "RsaAesMessage"
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct RsaAesMessage<'a> {
    pub encrypted_message: VncSlice<'a>,
}

impl RsaAesMessage<'_> {
    pub fn encrypted_body(&self) -> Result<&[u8], Error> {
        let encrypted_body_len = self.body_length()?;
        let (encrypted_body, _) = self.encrypted_message.split_at(encrypted_body_len);
        Ok(encrypted_body)
    }

    pub fn body_length(&self) -> Result<usize, Error> {
        self.encrypted_message
            .len()
            .checked_sub(MAC_SIZE)
            .ok_or(Error::InvalidMessage {
                name: Self::NAME,
                field: "encrypted_message",
                reason: "message length is less than MAC_SIZE (16 bytes)",
            })
    }
}

impl StaticHint for RsaAesMessage<'_> {
    const HINT: &'static dyn Hint = &RsaAesMessagePduHint;
}

impl FindLength for RsaAesMessage<'_> {
    const FIXED_PART_SIZE: usize = 2 /* encrypted message length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut src = ReadCursor::new(bytes);
        check_fixed_part_size!(in: src);
        let encrypted_message_len = src.read_u16();

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`Self::FIXED_PART_SIZE` + u16::MAX + `MAC_SIZE` can't overflow usize"
        )]
        let frame_length = Self::FIXED_PART_SIZE + usize::from(encrypted_message_len) + MAC_SIZE;
        Ok(Some(frame_length))
    }
}

impl<'de> Decode<'de> for RsaAesMessage<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "u16::MAX + `MAC_SIZE` can't overflow usize"
        )]
        let encrypted_message_len = usize::from(src.read_u16()) + MAC_SIZE;

        ensure_size!(in: src, size: encrypted_message_len);

        Ok(Self {
            encrypted_message: src.read_slice(encrypted_message_len).into(),
        })
    }
}

impl Encode for RsaAesMessage<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        let size = self
            .encrypted_message
            .len()
            .checked_sub(MAC_SIZE)
            .ok_or(Error::InvalidMessage {
                field: "encrypted message",
                name: "RsaAesMessage",
                reason: "encrypted message size is less than MAC_SIZE (16 bytes)",
            })?;

        let size: u16 = cast_length!(size, "RsaAesMessage", "encrypted message size")?;
        dst.write_u16(size);
        dst.write_slice(&self.encrypted_message);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(self.encrypted_message.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl_pdu_borrowing!(RsaAesMessage, OwnedRsaAesMessage);

impl IntoOwned for RsaAesMessage<'_> {
    type Owned = OwnedRsaAesMessage;

    fn into_owned(self) -> Self::Owned {
        OwnedRsaAesMessage {
            encrypted_message: self.encrypted_message.into_owned(),
        }
    }
}
