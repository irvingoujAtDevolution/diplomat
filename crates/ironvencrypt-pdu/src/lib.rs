#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;
use core::fmt::{Debug, Display, Formatter};
use core::mem::size_of;

use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, ReadCursor, SecurityType, StaticHint, StaticName as _, VncStr,
    WriteCursor, cast_length, check_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing,
    impl_pdu_pod,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VeNCryptPduHint {
    ProtocolVersion,
    Acknowledgment,
    SecuritySubtype,
    SecuritySubtypeList,
    VeNCryptPlain,
    VeNCryptIdent,
}

impl Debug for VeNCryptPduHint {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "VeNCryptPduHint::{}", self.as_str())
    }
}

impl Hint for VeNCryptPduHint {
    fn as_str(&self) -> &'static str {
        match &self {
            VeNCryptPduHint::ProtocolVersion => "Version",
            VeNCryptPduHint::Acknowledgment => "Acknowledgment",
            VeNCryptPduHint::SecuritySubtype => "SecuritySubtype",
            VeNCryptPduHint::SecuritySubtypeList => "SecuritySubtypeList",
            VeNCryptPduHint::VeNCryptPlain => "VeNCryptPlain",
            VeNCryptPduHint::VeNCryptIdent => "VeNCryptIdent",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VeNCryptProtocolVersion {
    pub major_version: u8,
    pub minor_version: u8,
}

impl_pdu_pod!(VeNCryptProtocolVersion);

impl StaticHint for VeNCryptProtocolVersion {
    const HINT: &'static dyn Hint = &VeNCryptPduHint::ProtocolVersion;
}

impl FindLength for VeNCryptProtocolVersion {
    const FIXED_PART_SIZE: usize = 1 /* Major version number */ + 1 /* Minor version number */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for VeNCryptProtocolVersion {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(self.major_version);
        dst.write_u8(self.minor_version);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for VeNCryptProtocolVersion {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            major_version: src.read_u8(),
            minor_version: src.read_u8(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VeNCryptAcknowledgment {
    pub ack: u8,
}

impl_pdu_pod!(VeNCryptAcknowledgment);

impl StaticHint for VeNCryptAcknowledgment {
    const HINT: &'static dyn Hint = &VeNCryptPduHint::Acknowledgment;
}

impl FindLength for VeNCryptAcknowledgment {
    const FIXED_PART_SIZE: usize = 1 /* Ack */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for VeNCryptAcknowledgment {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(self.ack);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for VeNCryptAcknowledgment {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self { ack: src.read_u8() })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum VeNCryptSecuritySubtype {
    Plain,
    TlsNone,
    TlsVnc,
    TlsPlain,
    X509None,
    X509Vnc,
    X509Plain,
    TlsSasl,
    X509Sasl,
    Ident,
    TlsIdent,
    X509Ident,
    Vnc,
    None,
}

impl VeNCryptSecuritySubtype {
    pub fn is_tls(&self) -> bool {
        matches!(
            &self,
            VeNCryptSecuritySubtype::TlsNone
                | VeNCryptSecuritySubtype::TlsVnc
                | VeNCryptSecuritySubtype::TlsPlain
                | VeNCryptSecuritySubtype::TlsSasl
                | VeNCryptSecuritySubtype::TlsIdent
        )
    }

    pub fn is_x509(&self) -> bool {
        matches!(
            &self,
            VeNCryptSecuritySubtype::X509None
                | VeNCryptSecuritySubtype::X509Vnc
                | VeNCryptSecuritySubtype::X509Plain
                | VeNCryptSecuritySubtype::X509Sasl
                | VeNCryptSecuritySubtype::X509Ident
        )
    }
}

impl_pdu_pod!(VeNCryptSecuritySubtype);

impl StaticHint for VeNCryptSecuritySubtype {
    const HINT: &'static dyn Hint = &VeNCryptPduHint::SecuritySubtype;
}

impl FindLength for VeNCryptSecuritySubtype {
    const FIXED_PART_SIZE: usize = size_of::<u32>();

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for VeNCryptSecuritySubtype {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u32((*self).into());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for VeNCryptSecuritySubtype {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        VeNCryptSecuritySubtype::try_from(src.read_u32())
    }
}

impl TryFrom<u32> for VeNCryptSecuritySubtype {
    type Error = Error;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            256 => Ok(VeNCryptSecuritySubtype::Plain),
            257 => Ok(VeNCryptSecuritySubtype::TlsNone),
            258 => Ok(VeNCryptSecuritySubtype::TlsVnc),
            259 => Ok(VeNCryptSecuritySubtype::TlsPlain),
            260 => Ok(VeNCryptSecuritySubtype::X509None),
            261 => Ok(VeNCryptSecuritySubtype::X509Vnc),
            262 => Ok(VeNCryptSecuritySubtype::X509Plain),
            263 => Ok(VeNCryptSecuritySubtype::TlsSasl),
            264 => Ok(VeNCryptSecuritySubtype::X509Sasl),
            265 => Ok(VeNCryptSecuritySubtype::Ident),
            266 => Ok(VeNCryptSecuritySubtype::TlsIdent),
            267 => Ok(VeNCryptSecuritySubtype::X509Ident),

            // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id30
            // In addition, any of the normal VNC security types (except VeNCrypt) may be sent.
            // Under the "any of the normal VNC security types" means any VNC security types from RFC 6143.
            other if other == u32::from(SecurityType::NONE) => Ok(VeNCryptSecuritySubtype::None),
            other if other == u32::from(SecurityType::VNC_AUTHENTICATION) => Ok(VeNCryptSecuritySubtype::Vnc),
            _ => Err(Error::InvalidMessage {
                name: VeNCryptSecuritySubtype::NAME,
                field: "authentication subtype",
                reason: "unknown subtype value",
            }),
        }
    }
}

impl From<VeNCryptSecuritySubtype> for u32 {
    fn from(value: VeNCryptSecuritySubtype) -> Self {
        match value {
            VeNCryptSecuritySubtype::None => SecurityType::NONE.into(),
            VeNCryptSecuritySubtype::Vnc => SecurityType::VNC_AUTHENTICATION.into(),
            VeNCryptSecuritySubtype::Plain => 256,
            VeNCryptSecuritySubtype::TlsNone => 257,
            VeNCryptSecuritySubtype::TlsVnc => 258,
            VeNCryptSecuritySubtype::TlsPlain => 259,
            VeNCryptSecuritySubtype::X509None => 260,
            VeNCryptSecuritySubtype::X509Vnc => 261,
            VeNCryptSecuritySubtype::X509Plain => 262,
            VeNCryptSecuritySubtype::TlsSasl => 263,
            VeNCryptSecuritySubtype::X509Sasl => 264,
            VeNCryptSecuritySubtype::Ident => 265,
            VeNCryptSecuritySubtype::TlsIdent => 266,
            VeNCryptSecuritySubtype::X509Ident => 267,
        }
    }
}

impl Display for VeNCryptSecuritySubtype {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self {
            VeNCryptSecuritySubtype::None => write!(f, "NONE"),
            VeNCryptSecuritySubtype::Vnc => write!(f, "VNC AUTHENTICATION"),
            VeNCryptSecuritySubtype::Plain => write!(f, "VENCRYPT PLAIN"),
            VeNCryptSecuritySubtype::TlsNone => write!(f, "VENCRYPT TLS NONE"),
            VeNCryptSecuritySubtype::TlsVnc => write!(f, "VENCRYPT TLS VNC AUTHENTICATION"),
            VeNCryptSecuritySubtype::TlsPlain => write!(f, "VENCRYPT TLS PLAIN"),
            VeNCryptSecuritySubtype::X509None => write!(f, "VENCRYPT X509 NONE"),
            VeNCryptSecuritySubtype::X509Vnc => write!(f, "VENCRYPT X509 VNC AUTHENTICATION"),
            VeNCryptSecuritySubtype::X509Plain => write!(f, "VENCRYPT X509 PLAIN"),
            VeNCryptSecuritySubtype::TlsSasl => write!(f, "VENCRYPT TLS SASL"),
            VeNCryptSecuritySubtype::X509Sasl => write!(f, "VENCRYPT X509 SASL"),
            VeNCryptSecuritySubtype::Ident => write!(f, "VENCRYPT IDENT"),
            VeNCryptSecuritySubtype::TlsIdent => write!(f, "VENCRYPT TLS IDENT"),
            VeNCryptSecuritySubtype::X509Ident => write!(f, "VENCRYPT X509 IDENT"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VeNCryptSecuritySubtypeList {
    pub security_subtypes: Vec<VeNCryptSecuritySubtype>,
}

impl_pdu_pod!(VeNCryptSecuritySubtypeList);

impl StaticHint for VeNCryptSecuritySubtypeList {
    const HINT: &'static dyn Hint = &VeNCryptPduHint::SecuritySubtypeList;
}

impl FindLength for VeNCryptSecuritySubtypeList {
    const FIXED_PART_SIZE: usize = 1 /* subtypes-length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);
        let mut src = ReadCursor::new(bytes);
        let subtypes_count = usize::from(src.read_u8());

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "Self::FIXED_PART_SIZE + u8::MAX * VeNCryptSecuritySubtype::FIXED_PART_SIZE = 1021 which can't overflow usize"
        )]
        Ok(Some(
            Self::FIXED_PART_SIZE + subtypes_count * VeNCryptSecuritySubtype::FIXED_PART_SIZE,
        ))
    }
}

impl Encode for VeNCryptSecuritySubtypeList {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(cast_length!(
            self.security_subtypes.len(),
            "VeNCryptSecurityList",
            "subtypes length"
        )?);

        for security_type in self.security_subtypes.iter() {
            security_type.encode_cursor(dst)?;
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let security_subtypes_length = self
            .security_subtypes
            .len()
            .saturating_mul(VeNCryptSecuritySubtype::FIXED_PART_SIZE);

        let frame_length = Self::FIXED_PART_SIZE.saturating_add(security_subtypes_length);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl Decode<'_> for VeNCryptSecuritySubtypeList {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let subtypes_count = usize::from(src.read_u8());

        let mut security_subtypes = Vec::with_capacity(subtypes_count);
        for _ in 0..subtypes_count {
            security_subtypes.push(VeNCryptSecuritySubtype::decode_cursor(src)?);
        }

        Ok(Self { security_subtypes })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VeNCryptPlainCredentials<'a> {
    pub username: VncStr<'a>,
    pub password: VncStr<'a>,
}

impl_pdu_borrowing!(VeNCryptPlainCredentials, VeNCryptPlainCredentialsOwned);

impl IntoOwned for VeNCryptPlainCredentials<'_> {
    type Owned = VeNCryptPlainCredentialsOwned;

    fn into_owned(self) -> Self::Owned {
        VeNCryptPlainCredentialsOwned {
            username: self.username.into_owned(),
            password: self.password.into_owned(),
        }
    }
}

impl StaticHint for VeNCryptPlainCredentials<'_> {
    const HINT: &'static dyn Hint = &VeNCryptPduHint::VeNCryptPlain;
}

impl FindLength for VeNCryptPlainCredentials<'_> {
    const FIXED_PART_SIZE: usize = 4 /* username-length */ + 4 /* password-length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let username_length: usize = cast_length!(src.read_u32(), "VeNCryptPlain", "username-length")?;
        let password_length: usize = cast_length!(src.read_u32(), "VeNCryptPlain", "password-length")?;

        let credentials_length = username_length.checked_add(password_length).ok_or(Error::FieldTooBig {
            name: Self::NAME,
            field: "credentials_length",
        })?;

        let frame_length = Self::FIXED_PART_SIZE
            .checked_add(credentials_length)
            .ok_or(Error::FieldTooBig {
                name: Self::NAME,
                field: "frame_length",
            })?;

        Ok(Some(frame_length))
    }
}

impl Encode for VeNCryptPlainCredentials<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u32(cast_length!(self.username.len(), "VeNCryptPlain", "username-length")?);
        dst.write_u32(cast_length!(self.password.len(), "VeNCryptPlain", "password-length")?);

        dst.write_slice(self.username.as_bytes());
        dst.write_slice(self.password.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let out = Self::FIXED_PART_SIZE.saturating_add(self.username.len().saturating_add(self.password.len()));
        debug_assert_ne!(out, usize::MAX);
        out
    }
}

impl<'a> Decode<'a> for VeNCryptPlainCredentials<'a> {
    fn decode_cursor(src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let username_length: usize = cast_length!(src.read_u32(), "VeNCryptPlain", "username-length")?;
        let password_length: usize = cast_length!(src.read_u32(), "VeNCryptPlain", "password-length")?;

        let credentials_length = username_length.checked_add(password_length).ok_or(Error::FieldTooBig {
            name: Self::NAME,
            field: "credentials_length",
        })?;

        ensure_size!(name: "VeNCryptPlain", in: src, size: credentials_length);

        Ok(Self {
            username: VncStr::from_slice(src.read_slice(username_length)),
            password: VncStr::from_slice(src.read_slice(password_length)),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VeNCryptIdentCredentials<'a> {
    pub username: VncStr<'a>,
}

impl_pdu_borrowing!(VeNCryptIdentCredentials, VeNCryptIdentCredentialsOwned);

impl IntoOwned for VeNCryptIdentCredentials<'_> {
    type Owned = VeNCryptIdentCredentialsOwned;

    fn into_owned(self) -> Self::Owned {
        VeNCryptIdentCredentialsOwned {
            username: self.username.into_owned(),
        }
    }
}

impl StaticHint for VeNCryptIdentCredentials<'_> {
    const HINT: &'static dyn Hint = &VeNCryptPduHint::VeNCryptIdent;
}

impl FindLength for VeNCryptIdentCredentials<'_> {
    const FIXED_PART_SIZE: usize = 4 /* username-length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let username_length: usize = cast_length!(src.read_u32(), "VeNCryptIdent", "username-length")?;

        Self::FIXED_PART_SIZE
            .checked_add(username_length)
            .map(Some)
            .ok_or(Error::FieldTooBig {
                name: Self::NAME,
                field: "frame_length",
            })
    }
}

impl Encode for VeNCryptIdentCredentials<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u32(cast_length!(self.username.len(), "VeNCryptIdent", "username-length")?);
        dst.write_slice(self.username.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let out = Self::FIXED_PART_SIZE.saturating_add(self.username.len());
        debug_assert_ne!(out, usize::MAX);
        out
    }
}

impl<'a> Decode<'a> for VeNCryptIdentCredentials<'a> {
    fn decode_cursor(src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let username_length: usize = cast_length!(src.read_u32(), "VeNCryptIdent", "username-length")?;
        ensure_size!(name: "VeNCryptIdent", in: src, size: username_length);

        Ok(Self {
            username: VncStr::from_slice(src.read_slice(username_length)),
        })
    }
}
