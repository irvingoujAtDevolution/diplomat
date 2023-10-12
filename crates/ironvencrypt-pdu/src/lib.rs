#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;
use core::fmt::{Debug, Display, Formatter};
use core::mem::size_of;

use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::handshake::SecurityType;
use ironvnc_pdu::string::VncStr;
use ironvnc_pdu::{
    cast_length, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing, impl_pdu_pod, Error, IntoOwnedPdu, Pdu,
    PduDecode, PduEncode, PduHint,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VeNCryptPduHint {
    ProtocolVersion,
    Acknowledgment,
    SecuritySubtype,
    SecuritySubtypeList,
    VeNCryptPlain,
}

impl Debug for VeNCryptPduHint {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "VeNCryptPduHint::{}", self.as_str())
    }
}

impl PduHint for VeNCryptPduHint {
    fn as_str(&self) -> &'static str {
        match &self {
            VeNCryptPduHint::ProtocolVersion => "Version",
            VeNCryptPduHint::Acknowledgment => "Acknowledgment",
            VeNCryptPduHint::SecuritySubtype => "SecuritySubtype",
            VeNCryptPduHint::SecuritySubtypeList => "SecuritySubtypeList",
            VeNCryptPduHint::VeNCryptPlain => "VeNCryptPlain",
        }
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VeNCryptProtocolVersion {
    pub major_version: u8,
    pub minor_version: u8,
}

impl_pdu_pod!(VeNCryptProtocolVersion);

impl Pdu for VeNCryptProtocolVersion {
    const HINT: &'static dyn PduHint = &VeNCryptPduHint::ProtocolVersion;

    const FIXED_PART_SIZE: usize = 1 /* Major version number */ + 1 /* Minor version number */;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for VeNCryptProtocolVersion {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(self.major_version);
        dst.write_u8(self.minor_version);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl PduDecode<'_> for VeNCryptProtocolVersion {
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

impl Pdu for VeNCryptAcknowledgment {
    const HINT: &'static dyn PduHint = &VeNCryptPduHint::Acknowledgment;

    const FIXED_PART_SIZE: usize = 1 /* Ack */;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for VeNCryptAcknowledgment {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(self.ack);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl PduDecode<'_> for VeNCryptAcknowledgment {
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
        )
    }

    pub fn is_x509(&self) -> bool {
        matches!(
            &self,
            VeNCryptSecuritySubtype::X509None
                | VeNCryptSecuritySubtype::X509Vnc
                | VeNCryptSecuritySubtype::X509Plain
                | VeNCryptSecuritySubtype::X509Sasl
        )
    }
}

impl_pdu_pod!(VeNCryptSecuritySubtype);

impl Pdu for VeNCryptSecuritySubtype {
    const HINT: &'static dyn PduHint = &VeNCryptPduHint::SecuritySubtype;

    const FIXED_PART_SIZE: usize = size_of::<u32>();

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for VeNCryptSecuritySubtype {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u32((*self).into());

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl PduDecode<'_> for VeNCryptSecuritySubtype {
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

            // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id30
            // In addition, any of the normal VNC security types (except VeNCrypt) may be sent.
            // Under the "any of the normal VNC security types" means any VNC security types from RFC 6143.
            other if other == u32::from(SecurityType::NONE) => Ok(VeNCryptSecuritySubtype::None),
            other if other == u32::from(SecurityType::VNC_AUTHENTICATION) => Ok(VeNCryptSecuritySubtype::Vnc),
            _ => Err(Error::InvalidMessage {
                name: VeNCryptSecuritySubtype::HINT.as_str(),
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
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VeNCryptSecuritySubtypeList {
    pub security_subtypes: Vec<VeNCryptSecuritySubtype>,
}

impl_pdu_pod!(VeNCryptSecuritySubtypeList);

impl Pdu for VeNCryptSecuritySubtypeList {
    const HINT: &'static dyn PduHint = &VeNCryptPduHint::SecuritySubtypeList;

    const FIXED_PART_SIZE: usize = 1 /* subtypes-length */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);
        let mut src = ReadCursor::new(bytes);
        let subtypes_count = usize::from(src.read_u8());

        Ok(Self::FIXED_PART_SIZE + subtypes_count * VeNCryptSecuritySubtype::FIXED_PART_SIZE)
    }
}

impl PduEncode for VeNCryptSecuritySubtypeList {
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

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.security_subtypes.len() * VeNCryptSecuritySubtype::FIXED_PART_SIZE
    }
}

impl PduDecode<'_> for VeNCryptSecuritySubtypeList {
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

impl<'a> IntoOwnedPdu for VeNCryptPlainCredentials<'a> {
    type Owned = VeNCryptPlainCredentialsOwned;

    fn into_owned_pdu(self) -> Self::Owned {
        VeNCryptPlainCredentialsOwned {
            username: self.username.into_owned(),
            password: self.password.into_owned(),
        }
    }
}

impl<'a> Pdu for VeNCryptPlainCredentials<'a> {
    const HINT: &'static dyn PduHint = &VeNCryptPduHint::VeNCryptPlain;

    const FIXED_PART_SIZE: usize = 4 /* username-length */ + 4 /* password-length */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let username_length: usize = cast_length!(src.read_u32(), "VeNCryptPlain", "username-length")?;
        let password_length: usize = cast_length!(src.read_u32(), "VeNCryptPlain", "password-length")?;

        Ok(Self::FIXED_PART_SIZE + username_length + password_length)
    }
}

impl<'a> PduEncode for VeNCryptPlainCredentials<'a> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u32(cast_length!(self.username.len(), "VeNCryptPlain", "username-length")?);
        dst.write_u32(cast_length!(self.password.len(), "VeNCryptPlain", "password-length")?);

        dst.write_slice(self.username.as_bytes());
        dst.write_slice(self.password.as_bytes());

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.username.len() + self.password.len()
    }
}

impl<'a> PduDecode<'a> for VeNCryptPlainCredentials<'a> {
    fn decode_cursor(src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let username_length: usize = cast_length!(src.read_u32(), "VeNCryptPlain", "username-length")?;
        let password_length: usize = cast_length!(src.read_u32(), "VeNCryptPlain", "password-length")?;

        ensure_size!(name: "VeNCryptPlain", in: src, size: username_length + password_length);

        Ok(Self {
            username: VncStr::from_slice(src.read_slice(username_length)),
            password: VncStr::from_slice(src.read_slice(password_length)),
        })
    }
}
