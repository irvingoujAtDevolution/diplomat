//! Messages specific to a certain security type

use core::fmt;

use crate::cursor::{ReadCursor, WriteCursor};
use crate::vec::VncSlice;
use crate::{Error, ErrorContext, IntoOwnedPdu, Pdu, PduDecode, PduEncode, PduHint};

pub const MSLOGON_DH_KEY_SIZE: usize = 8;
pub const MSLOGON_ENCRYPTED_USERNAME_SIZE: usize = 256;
pub const MSLOGON_ENCRYPTED_PASSWORD_SIZE: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VncAuthenticationPduHint {
    Challenge,
    Response,
}

impl fmt::Debug for VncAuthenticationPduHint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VncAuthenticationPduHint::{}", self.as_str())
    }
}

impl PduHint for VncAuthenticationPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Challenge => "VncAuthChallenge",
            Self::Response => "VncAuthResponse",
        }
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

/// [VNC Authentication](https://www.rfc-editor.org/rfc/rfc6143#section-7.2.2)
///
/// A random 16-byte challenge.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VncAuthenticationChallenge {
    pub challenge: [u8; Self::FIXED_PART_SIZE],
}

impl_pdu_pod!(VncAuthenticationChallenge);

impl Pdu for VncAuthenticationChallenge {
    const HINT: &'static dyn PduHint = &VncAuthenticationPduHint::Challenge;

    const FIXED_PART_SIZE: usize = 16;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for VncAuthenticationChallenge {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_array(&self.challenge);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl PduDecode<'_> for VncAuthenticationChallenge {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            challenge: src.read_array(),
        })
    }
}

/// [VNC Authentication](https://www.rfc-editor.org/rfc/rfc6143#section-7.2.2)
///
/// Encrypted challenge with DES, using a password supplied by the user as the key.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VncAuthenticationResponse {
    pub response: [u8; Self::FIXED_PART_SIZE],
}

impl_pdu_pod!(VncAuthenticationResponse);

impl Pdu for VncAuthenticationResponse {
    const HINT: &'static dyn PduHint = &VncAuthenticationPduHint::Response;

    const FIXED_PART_SIZE: usize = 16;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for VncAuthenticationResponse {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_array(&self.response);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl PduDecode<'_> for VncAuthenticationResponse {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            response: src.read_array(),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DhAuthenticationPduHint {
    Challenge,
    Response,
}

impl fmt::Debug for DhAuthenticationPduHint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DhAuthenticationPduHint::{}", self.as_str())
    }
}

impl PduHint for DhAuthenticationPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Challenge => "DhAuthChallenge",
            Self::Response => "DhAuthResponse",
        }
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct DhChallenge<'a> {
    pub generator: u16,
    pub prime_modulus: VncSlice<'a>,
    pub public_value: VncSlice<'a>,
}

impl_pdu_borrowing!(DhChallenge, OwnedDhChallenge);

impl IntoOwnedPdu for DhChallenge<'_> {
    type Owned = OwnedDhChallenge;

    fn into_owned_pdu(self) -> Self::Owned {
        DhChallenge {
            prime_modulus: self.prime_modulus.into_owned(),
            public_value: self.public_value.into_owned(),
            generator: self.generator,
        }
    }
}

impl<'a> Pdu for DhChallenge<'a> {
    const HINT: &'static dyn PduHint = &DhAuthenticationPduHint::Challenge;

    const FIXED_PART_SIZE: usize = 2 /* generator */ + 2 /* key len */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        let key_len = u16::from_be_bytes(bytes[2..4].try_into().unwrap());

        Ok(Self::FIXED_PART_SIZE + usize::from(key_len) * 2)
    }
}

impl<'a> PduEncode for DhChallenge<'a> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u16(self.generator);

        if self.prime_modulus.len() != self.public_value.len() {
            return Err(Error::InvalidMessage {
                name: Self::HINT.as_str(),
                field: "public-value",
                reason: "public value length should be equal to the prime modulus length",
            });
        }

        dst.write_u16(cast_length!(self.prime_modulus.len(), "key-len")?);

        dst.write_slice(self.prime_modulus.as_ref());
        dst.write_slice(self.public_value.as_ref());

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.prime_modulus.len() + self.public_value.len()
    }
}

impl<'a, 'de: 'a> PduDecode<'de> for DhChallenge<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let generator = src.read_u16();
        let key_len = usize::from(src.read_u16());

        ensure_size!(in: src, size: key_len * 2);

        let prime_modulus = src.read_slice(key_len);
        let server_public_key = src.read_slice(key_len);

        Ok(Self {
            generator,
            prime_modulus: prime_modulus.into(),
            public_value: server_public_key.into(),
        })
    }
}

// https://cafbit.com/post/apple_remote_desktop_quirks/
// Credentials are packed into { username[64], password[64] } structure during authorization
pub const DH_CREDENTIALS_LEN: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct DhResponse<'a> {
    pub encrypted_credentials: VncSlice<'a>,
    pub client_public_key: VncSlice<'a>,
}

pub type OwnedDhResponse = DhResponse<'static>;

impl IntoOwnedPdu for DhResponse<'_> {
    type Owned = OwnedDhResponse;

    fn into_owned_pdu(self) -> Self::Owned {
        DhResponse {
            encrypted_credentials: self.encrypted_credentials.into_owned(),
            client_public_key: self.client_public_key.into_owned(),
        }
    }
}

impl<'a> DhResponse<'a> {
    pub fn write(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_slice(self.encrypted_credentials.as_ref());
        dst.write_slice(self.client_public_key.as_ref());

        Ok(())
    }

    pub fn read(key_size: usize, src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        ensure_size!(in: src, size: key_size + DH_CREDENTIALS_LEN);

        Ok(Self {
            encrypted_credentials: src.read_slice(DH_CREDENTIALS_LEN).into(),
            client_public_key: src.read_slice(key_size).into(),
        })
    }
}

impl<'a> Pdu for DhResponse<'a> {
    const HINT: &'static dyn PduHint = &DhAuthenticationPduHint::Response;

    const FIXED_PART_SIZE: usize = 0;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Err(Error::Other {
            context: ErrorContext::new("Can not determine DhResponse frame length."),
        })
    }
}

impl<'a> PduEncode for DhResponse<'a> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.write(dst)
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.encrypted_credentials.len() + self.client_public_key.len()
    }
}

// TODO: move MSLogon2 stuff to ultra module if we're about to have it
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MsLogon2AuthenticationPduHint {
    Challenge,
    Response,
}

impl fmt::Debug for MsLogon2AuthenticationPduHint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MsLogonAuthenticationPduHint::{}", self.as_str())
    }
}

impl PduHint for MsLogon2AuthenticationPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Challenge => "MsLogonChallenge",
            Self::Response => "MsLogonResponse",
        }
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct MsLogon2DhChallenge {
    pub generator: [u8; MSLOGON_DH_KEY_SIZE],
    pub modulus: [u8; MSLOGON_DH_KEY_SIZE],
    pub public_value: [u8; MSLOGON_DH_KEY_SIZE],
}

impl_pdu_pod!(MsLogon2DhChallenge);

impl Pdu for MsLogon2DhChallenge {
    const HINT: &'static dyn PduHint = &MsLogon2AuthenticationPduHint::Challenge;

    const FIXED_PART_SIZE: usize = MSLOGON_DH_KEY_SIZE /* generator */ + MSLOGON_DH_KEY_SIZE /* modulus */ + MSLOGON_DH_KEY_SIZE /* public-value */;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for MsLogon2DhChallenge {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_array(&self.generator);
        dst.write_array(&self.modulus);
        dst.write_array(&self.public_value);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> PduDecode<'de> for MsLogon2DhChallenge {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            generator: src.read_array(),
            modulus: src.read_array(),
            public_value: src.read_array(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct MsLogon2Response {
    pub public_value: [u8; MSLOGON_DH_KEY_SIZE],
    pub encrypted_username: [u8; MSLOGON_ENCRYPTED_USERNAME_SIZE],
    pub encrypted_password: [u8; MSLOGON_ENCRYPTED_PASSWORD_SIZE],
}

impl_pdu_pod!(MsLogon2Response);

impl Pdu for MsLogon2Response {
    const HINT: &'static dyn PduHint = &MsLogon2AuthenticationPduHint::Response;

    const FIXED_PART_SIZE: usize = MSLOGON_DH_KEY_SIZE /* public-value */ + MSLOGON_ENCRYPTED_USERNAME_SIZE /* encrypted-username */ + MSLOGON_ENCRYPTED_PASSWORD_SIZE  /* encrypted-password */;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for MsLogon2Response {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_array(&self.public_value);
        dst.write_array(&self.encrypted_username);
        dst.write_array(&self.encrypted_password);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> PduDecode<'de> for MsLogon2Response {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            public_value: src.read_array(),
            encrypted_username: src.read_array(),
            encrypted_password: src.read_array(),
        })
    }
}

// TODO: other security types…
// NOTE: "exotic" security types should go into a separate "extension" crate
