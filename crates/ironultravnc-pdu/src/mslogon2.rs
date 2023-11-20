use core::fmt;

use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::{ensure_fixed_part_size, impl_pdu_pod, Error, Pdu, PduDecode, PduEncode, PduHint};

pub const MSLOGON_DH_KEY_SIZE: usize = 8;
pub const MSLOGON_ENCRYPTED_USERNAME_SIZE: usize = 256;
pub const MSLOGON_ENCRYPTED_PASSWORD_SIZE: usize = 64;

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
