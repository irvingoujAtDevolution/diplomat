use core::fmt;

use ironvnc_core::{
    ensure_fixed_part_size, impl_pdu_pod, Error, FindLength, Hint, PduDecode, PduEncode, ReadCursor, StaticHint,
    WriteCursor,
};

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

impl Hint for MsLogon2AuthenticationPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Challenge => "MsLogonChallenge",
            Self::Response => "MsLogonResponse",
        }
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

impl StaticHint for MsLogon2DhChallenge {
    const HINT: &'static dyn Hint = &MsLogon2AuthenticationPduHint::Challenge;
}

impl FindLength for MsLogon2DhChallenge {
    const FIXED_PART_SIZE: usize = MSLOGON_DH_KEY_SIZE /* generator */ + MSLOGON_DH_KEY_SIZE /* modulus */ + MSLOGON_DH_KEY_SIZE /* public-value */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl PduEncode for MsLogon2DhChallenge {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_array(&self.generator);
        dst.write_array(&self.modulus);
        dst.write_array(&self.public_value);

        Ok(())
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

impl StaticHint for MsLogon2Response {
    const HINT: &'static dyn Hint = &MsLogon2AuthenticationPduHint::Response;
}

impl FindLength for MsLogon2Response {
    const FIXED_PART_SIZE: usize = MSLOGON_DH_KEY_SIZE /* public-value */ + MSLOGON_ENCRYPTED_USERNAME_SIZE /* encrypted-username */ + MSLOGON_ENCRYPTED_PASSWORD_SIZE  /* encrypted-password */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl PduEncode for MsLogon2Response {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_array(&self.public_value);
        dst.write_array(&self.encrypted_username);
        dst.write_array(&self.encrypted_password);

        Ok(())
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
