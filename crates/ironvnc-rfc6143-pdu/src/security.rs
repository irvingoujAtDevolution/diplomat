//! Messages specific to a certain security type

use core::fmt;

use ironvnc_core::{
    Decode, Encode, Error, ErrorContext, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, StaticName, VncSlice,
    WriteCursor, cast_length, check_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing,
    impl_pdu_pod,
};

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

impl Hint for VncAuthenticationPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Challenge => "VncAuthChallenge",
            Self::Response => "VncAuthResponse",
        }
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

impl StaticHint for VncAuthenticationChallenge {
    const HINT: &'static dyn Hint = &VncAuthenticationPduHint::Challenge;
}

impl FindLength for VncAuthenticationChallenge {
    const FIXED_PART_SIZE: usize = 16;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for VncAuthenticationChallenge {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_array(&self.challenge);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for VncAuthenticationChallenge {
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

impl StaticHint for VncAuthenticationResponse {
    const HINT: &'static dyn Hint = &VncAuthenticationPduHint::Response;
}

impl FindLength for VncAuthenticationResponse {
    const FIXED_PART_SIZE: usize = 16;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for VncAuthenticationResponse {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_array(&self.response);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for VncAuthenticationResponse {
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

impl Hint for DhAuthenticationPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Challenge => "DhAuthChallenge",
            Self::Response => "DhAuthResponse",
        }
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

impl IntoOwned for DhChallenge<'_> {
    type Owned = OwnedDhChallenge;

    fn into_owned(self) -> Self::Owned {
        DhChallenge {
            prime_modulus: self.prime_modulus.into_owned(),
            public_value: self.public_value.into_owned(),
            generator: self.generator,
        }
    }
}

impl StaticHint for DhChallenge<'_> {
    const HINT: &'static dyn Hint = &DhAuthenticationPduHint::Challenge;
}

impl FindLength for DhChallenge<'_> {
    const FIXED_PART_SIZE: usize = 2 /* generator */ + 2 /* key len */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let key_len = u16::from_be_bytes(
            bytes[2..4]
                .try_into()
                .expect("`bytes` is checked to have at least 4 bytes"),
        );

        let keys_size = usize::from(key_len) * 2;
        let frame_length = Self::FIXED_PART_SIZE.checked_add(keys_size).ok_or(Error::FieldTooBig {
            name: Self::NAME,
            field: "frame_length",
        })?;
        Ok(Some(frame_length))
    }
}

impl Encode for DhChallenge<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u16(self.generator);

        if self.prime_modulus.len() != self.public_value.len() {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "public-value",
                reason: "public value length should be equal to the prime modulus length",
            });
        }

        dst.write_u16(cast_length!(self.prime_modulus.len(), "key-len")?);

        dst.write_slice(self.prime_modulus.as_ref());
        dst.write_slice(self.public_value.as_ref());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE
            .saturating_add(self.prime_modulus.len())
            .saturating_add(self.public_value.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl<'a, 'de: 'a> Decode<'de> for DhChallenge<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let generator = src.read_u16();
        let key_len = usize::from(src.read_u16());

        let keys_size = key_len * 2;
        ensure_size!(in: src, size: keys_size);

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

impl IntoOwned for DhResponse<'_> {
    type Owned = OwnedDhResponse;

    fn into_owned(self) -> Self::Owned {
        DhResponse {
            encrypted_credentials: self.encrypted_credentials.into_owned(),
            client_public_key: self.client_public_key.into_owned(),
        }
    }
}

impl<'a> DhResponse<'a> {
    /// # Errors:
    ///
    /// Returns an error if the `dst` does not have enough space to write the entire structure.
    fn write(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.encrypted_credentials.len());
        dst.write_slice(self.encrypted_credentials.as_ref());

        ensure_size!(in: dst, size: self.client_public_key.len());
        dst.write_slice(self.client_public_key.as_ref());

        Ok(())
    }

    /// # Errors
    ///
    /// Returns an error if the `src` does not have enough bytes to read the entire structure.
    pub fn read(key_size: usize, src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        Ok(Self {
            encrypted_credentials: {
                ensure_size!(in: src, size: DH_CREDENTIALS_LEN);
                src.read_slice(DH_CREDENTIALS_LEN).into()
            },
            client_public_key: {
                ensure_size!(in: src, size: key_size);
                src.read_slice(key_size).into()
            },
        })
    }
}

impl StaticName for DhResponse<'_> {
    const NAME: &'static str = "DhResponse";
}

impl StaticHint for DhResponse<'_> {
    const HINT: &'static dyn Hint = &DhAuthenticationPduHint::Response;
}

impl FindLength for DhResponse<'_> {
    const FIXED_PART_SIZE: usize = 0;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Err(Error::Other {
            context: ErrorContext::new("Can not determine DhResponse frame length."),
        })
    }
}

impl Encode for DhResponse<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.write(dst)
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE
            .saturating_add(self.encrypted_credentials.len())
            .saturating_add(self.client_public_key.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}
