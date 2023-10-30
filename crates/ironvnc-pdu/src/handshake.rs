//! Handshaking messages

use alloc::vec::Vec;
use core::fmt;

use crate::cursor::{ReadCursor, WriteCursor};
use crate::string::VncStr;
use crate::{Error, IntoOwnedPdu, Pdu, PduDecode, PduEncode, PduHint};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HandshakePduHint {
    ProtocolVersion,
    SecurityListV37,
    SecurityChoiceV37,
    SecurityChoiceV33,
    SecurityResultV38,
    SecurityResultV33,
}

impl fmt::Debug for HandshakePduHint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HandshakePduHint::{}", self.as_str())
    }
}

impl PduHint for HandshakePduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::ProtocolVersion => "ProtocolVersion",
            Self::SecurityListV37 => "SecurityListV37",
            Self::SecurityChoiceV37 => "SecurityChoiceV37",
            Self::SecurityChoiceV33 => "SecurityChoiceV33",
            Self::SecurityResultV38 => "SecurityResultV38",
            Self::SecurityResultV33 => "SecurityResultV33",
        }
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

/// The ProtocolVersion message consists of 12 bytes interpreted as a string of ASCII characters
/// in the format "RFB xxx.yyy\n" where xxx and yyy are the major and minor version numbers,
/// padded with zeros.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#protocolversion)
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ProtocolVersion([u8; 7]);

impl_pdu_pod!(ProtocolVersion);

// begin-no-coverage //
impl fmt::Debug for ProtocolVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ProtocolVersion(")?;
        if let Ok(utf8) = core::str::from_utf8(&self.0) {
            fmt::Debug::fmt(utf8, f)?;
        } else {
            write!(f, "0x")?;
            self.0.iter().try_for_each(|byte| write!(f, "{byte:02X}"))?;
        }
        write!(f, ")")
    }
}

impl fmt::Display for ProtocolVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        VncStr::from_slice(&self.0).fmt(f)
    }
}
// end-no-coverage //

impl ProtocolVersion {
    //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.1
    //= type=implication
    //# The ProtocolVersion message consists of 12 bytes interpreted as a
    //# string of ASCII characters in the format "RFB xxx.yyy\n" where xxx
    //# and yyy are the major and minor version numbers, left-padded with
    //# zeros:
    //#
    //#     RFB 003.008\n (hex 52 46 42 20 30 30 33 2e 30 30 38 0a)

    pub const fn new(version: &[u8; 7]) -> Self {
        Self(*version)
    }

    pub const V3_3: Self = Self::new(b"003.003");
    pub const V3_7: Self = Self::new(b"003.007");
    pub const V3_8: Self = Self::new(b"003.008");

    /// Apple Remote Desktop non-standard RFB (VNC) protocol version 003.889
    pub const V_ARD: Self = Self::new(b"003.889");

    /// RealVNC non-standard RFB (VNC) protocol version 005.000
    pub const V_REALVNC: Self = Self::new(b"005.000");
}

impl Pdu for ProtocolVersion {
    const HINT: &'static dyn PduHint = &HandshakePduHint::ProtocolVersion;

    const FIXED_PART_SIZE: usize = 12 /* version message */;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for ProtocolVersion {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_slice(b"RFB ");
        dst.write_array(&self.0);
        dst.write_u8(b'\n');

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> PduDecode<'de> for ProtocolVersion {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        if src.read_array::<3>() != *b"RFB" {
            return Err(Error::InvalidMessage {
                name: Self::HINT.as_str(),
                field: "version-message",
                reason: "does not start with `RFB`",
            });
        }

        src.advance(1); // ignore ` `

        let version = src.read_array::<7>();

        src.advance(1); // ignore `\n`

        Ok(Self(version))
    }
}

/// The server lists the security types which it supports.
/// If number-of-security-types is zero, then for some reason the connection failed
/// (e.g. the server cannot support the desired protocol version).
/// This is followed by a string describing the reason (where a string is specified as a
/// length followed by that many ASCII characters)
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#security)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum SecurityListV37<'a> {
    Success { security_types: Vec<SecurityType> },
    Failure { reason: VncStr<'a> },
}

impl_pdu_borrowing!(SecurityListV37, OwnedSecurityListV37);

impl IntoOwnedPdu for SecurityListV37<'_> {
    type Owned = OwnedSecurityListV37;

    fn into_owned_pdu(self) -> Self::Owned {
        match self {
            Self::Success { security_types } => SecurityListV37::Success { security_types },
            Self::Failure { reason } => SecurityListV37::Failure {
                reason: reason.into_owned(),
            },
        }
    }
}

impl Pdu for SecurityListV37<'_> {
    const HINT: &'static dyn PduHint = &HandshakePduHint::SecurityListV37;

    const FIXED_PART_SIZE: usize = 1 /* number-of-security-types */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        let additional_length = match bytes[0] {
            0 => string_expected_length!(in: bytes, offset: 1, field: "reason") + 4,
            1.. => usize::from(bytes[0]) * SecurityType::U8_LENGTH, // number-of-security-types * U8
        };

        let total_length = Self::FIXED_PART_SIZE + additional_length;

        Ok(total_length)
    }
}

impl PduEncode for SecurityListV37<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            SecurityListV37::Success { security_types } => {
                let length = cast_length!(security_types.len(), "security-types")?;

                if length == 0 {
                    return Err(Error::InvalidMessage {
                        name: Self::HINT.as_str(),
                        field: "number-of-security-types",
                        reason: "expected number-of-security-types to be non-zero",
                    });
                }

                dst.write_u8(length);

                for security_type in security_types {
                    dst.write_u8(u8::from(security_type));
                }
            }
            SecurityListV37::Failure { reason } => {
                dst.write_u8(0);
                encode_string!(dst, reason, "reason");
            }
        }

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        let additional_length = match self {
            SecurityListV37::Success { security_types } => security_types.len() * SecurityType::U8_LENGTH,
            SecurityListV37::Failure { reason } => reason.len() + 4,
        };

        Self::FIXED_PART_SIZE + additional_length
    }
}

impl<'de> PduDecode<'de> for SecurityListV37<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let number_of_security_types = usize::from(src.read_u8());

        if number_of_security_types == 0 {
            //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.2
            //# If number-of-security-types is zero, then for some reason the
            //# connection failed (e.g., the server cannot support the desired
            //# protocol version).

            Ok(Self::Failure {
                reason: decode_string!(src, "reason"),
            })
        } else {
            ensure_size!(in: src, size: number_of_security_types * SecurityType::U8_LENGTH);

            let security_types = (0..number_of_security_types)
                .map(|_| SecurityType::from(src.read_u8()))
                .collect();

            Ok(Self::Success { security_types })
        }
    }
}

/// The client sends back a single byte indicating which security type is to be used on the connection.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#security)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SecurityChoiceV37 {
    pub security_type: SecurityType,
}

impl_pdu_pod!(SecurityChoiceV37);

impl Pdu for SecurityChoiceV37 {
    const HINT: &'static dyn PduHint = &HandshakePduHint::SecurityChoiceV37;

    const FIXED_PART_SIZE: usize = SecurityType::U8_LENGTH /* security-type */;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for SecurityChoiceV37 {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(u8::from(self.security_type));

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> PduDecode<'de> for SecurityChoiceV37 {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let security_type = SecurityType::from(src.read_u8());

        Ok(Self { security_type })
    }
}

/// The server decides the security type and sends a single word.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#security)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum SecurityChoiceV33<'a> {
    Success { security_type: SecurityType },
    Failure { reason: VncStr<'a> },
}

impl_pdu_borrowing!(SecurityChoiceV33, OwnedSecurityChoiceV33);

impl IntoOwnedPdu for SecurityChoiceV33<'_> {
    type Owned = OwnedSecurityChoiceV33;

    fn into_owned_pdu(self) -> Self::Owned {
        match self {
            Self::Success { security_type } => SecurityChoiceV33::Success { security_type },
            Self::Failure { reason } => SecurityChoiceV33::Failure {
                reason: reason.into_owned(),
            },
        }
    }
}

impl Pdu for SecurityChoiceV33<'_> {
    const HINT: &'static dyn PduHint = &HandshakePduHint::SecurityChoiceV33;

    const FIXED_PART_SIZE: usize = SecurityType::U32_LENGTH /* security-type */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        let additional_length = match u32::from_be_bytes(bytes[..4].try_into().unwrap()) {
            0 => string_expected_length!(in: bytes, offset: 4, field: "reason") + 4,
            1.. => 0,
        };

        Ok(Self::FIXED_PART_SIZE + additional_length)
    }
}

impl PduEncode for SecurityChoiceV33<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            SecurityChoiceV33::Success { security_type } => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#security
                // The security-type may only take the value 0, 1 or 2.
                let security_type = match u8::from(security_type) {
                    0 => {
                        return Err(Error::InvalidMessage {
                            name: Self::HINT.as_str(),
                            field: "security-type",
                            reason: "expected security-type to be non-zero (non-invalid)",
                        })
                    }
                    value @ 1..=2 => u32::from(value),
                    3.. => {
                        return Err(Error::InvalidMessage {
                            name: Self::HINT.as_str(),
                            field: "security-type",
                            reason: "may only take the value 0, 1 or 2",
                        })
                    }
                };

                dst.write_u32(security_type);
            }
            SecurityChoiceV33::Failure { reason } => {
                dst.write_u32(u32::from(SecurityType::INVALID));
                encode_string!(dst, reason, "reason");
            }
        }

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        let additional_length = match self {
            SecurityChoiceV33::Success { .. } => 0,
            SecurityChoiceV33::Failure { reason } => reason.len() + 4,
        };

        Self::FIXED_PART_SIZE + additional_length
    }
}

impl<'de> PduDecode<'de> for SecurityChoiceV33<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#security
        // The security-type may only take the value 0, 1 or 2.
        let security_type = match src.read_u32() {
            value @ 0..=2 => SecurityType::from(value as u8),
            3.. => {
                return Err(Error::InvalidMessage {
                    name: Self::HINT.as_str(),
                    field: "security-type",
                    reason: "may only take the value 0, 1 or 2",
                })
            }
        };

        if security_type == SecurityType::INVALID {
            Ok(Self::Failure {
                reason: decode_string!(src, "reason"),
            })
        } else {
            Ok(Self::Success { security_type })
        }
    }
}

/// The server sends a word to inform the client whether the security handshaking was successful.
/// If unsuccessful, the server sends a string describing the reason for the failure, and then closes the connection.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#securityresult)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum SecurityResultV38<'a> {
    Ok,
    Failed { reason: VncStr<'a> },
    FailedTooManyAttempts { reason: VncStr<'a> },
    // This security result doesn't have documentation. _UltraVNC_ client uses it to repeat authentication.
    // Check if authentication type is `Ultra`, set the `rfbVncAuthContinue` flag (https://github.com/ultravnc/UltraVNC/blob/941c5b0828e742ed4d8d1a3f18c36ff8c1002bdb/winvnc/winvnc/vncclient.cpp#L1356)
    // If `rfbVncAuthContinue` flag is set, reauthenticate again (https://github.com/ultravnc/UltraVNC/blob/941c5b0828e742ed4d8d1a3f18c36ff8c1002bdb/winvnc/winvnc/vncclient.cpp#L1417).
    UltraAuthRepeat,
}

impl_pdu_borrowing!(SecurityResultV38, OwnedSecurityResultV38);

impl IntoOwnedPdu for SecurityResultV38<'_> {
    type Owned = OwnedSecurityResultV38;

    fn into_owned_pdu(self) -> Self::Owned {
        match self {
            Self::Ok => SecurityResultV38::Ok,
            Self::Failed { reason } => SecurityResultV38::Failed {
                reason: reason.into_owned(),
            },
            Self::FailedTooManyAttempts { reason } => SecurityResultV38::FailedTooManyAttempts {
                reason: reason.into_owned(),
            },
            Self::UltraAuthRepeat => SecurityResultV38::UltraAuthRepeat,
        }
    }
}

impl Pdu for SecurityResultV38<'_> {
    const HINT: &'static dyn PduHint = &HandshakePduHint::SecurityResultV38;

    const FIXED_PART_SIZE: usize = 4 /* status */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        let additional_length = match u32::from_be_bytes(bytes[..4].try_into().unwrap()) {
            1..=2 => string_expected_length!(in: bytes, offset: 4, field: "reason") + 4,
            0 | 3.. => 0,
        };

        Ok(Self::FIXED_PART_SIZE + additional_length)
    }
}

impl PduEncode for SecurityResultV38<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            Self::Ok => {
                dst.write_u32(0);
            }
            Self::Failed { reason } => {
                dst.write_u32(1);
                encode_string!(dst, reason, "reason");
            }
            Self::FailedTooManyAttempts { reason } => {
                dst.write_u32(2);
                encode_string!(dst, reason, "reason");
            }
            Self::UltraAuthRepeat => dst.write_u32(0xFFFFFFFF),
        }

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        let additional_length = match self {
            SecurityResultV38::Ok | SecurityResultV38::UltraAuthRepeat => 0,
            SecurityResultV38::Failed { reason } | SecurityResultV38::FailedTooManyAttempts { reason } => {
                reason.len() + 4
            }
        };

        Self::FIXED_PART_SIZE + additional_length
    }
}

impl<'de> PduDecode<'de> for SecurityResultV38<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let status = src.read_u32();

        match status {
            0 => Ok(Self::Ok),
            1 => Ok(Self::Failed {
                reason: decode_string!(src, "reason"),
            }),
            2 => Ok(Self::FailedTooManyAttempts {
                reason: decode_string!(src, "reason"),
            }),
            0xFFFFFFFF => Ok(Self::UltraAuthRepeat),
            3.. => Err(Error::InvalidMessage {
                name: Self::HINT.as_str(),
                field: "status",
                reason: "unknown status",
            }),
        }
    }
}

/// The server sends a word to inform the client whether the security handshaking was successful.
/// If unsuccessful, the server closes the connection.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#securityresult)
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum SecurityResultV33 {
    Ok,
    Failed,
    FailedTooManyAttempts,
}

impl_pdu_pod!(SecurityResultV33);

impl Pdu for SecurityResultV33 {
    const HINT: &'static dyn PduHint = &HandshakePduHint::SecurityResultV33;

    const FIXED_PART_SIZE: usize = 4 /* status */;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for SecurityResultV33 {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            Self::Ok => {
                dst.write_u32(0);
            }
            Self::Failed => {
                dst.write_u32(1);
            }
            Self::FailedTooManyAttempts => {
                dst.write_u32(2);
            }
        }

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> PduDecode<'de> for SecurityResultV33 {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: src);

        let status = src.read_u32();

        match status {
            0 => Ok(Self::Ok),
            1 => Ok(Self::Failed),
            2 => Ok(Self::FailedTooManyAttempts),
            3.. => Err(Error::InvalidMessage {
                name: Self::HINT.as_str(),
                field: "status",
                reason: "unknown status",
            }),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[repr(transparent)]
pub struct SecurityType(u8);

impl SecurityType {
    /// Size of a security type when encoded using a 8-bit unsigned integer
    pub const U8_LENGTH: usize = core::mem::size_of::<u8>();
    /// Size of a security type when encoded using a 32-bit unsigned integer
    pub const U32_LENGTH: usize = core::mem::size_of::<u32>();

    pub const INVALID: Self = Self(0);
    pub const NONE: Self = Self(1);
    pub const VNC_AUTHENTICATION: Self = Self(2);
    pub const RSA_AES: Self = Self(5);
    pub const RSA_AES_UNENCRYPTED: Self = Self(6);
    pub const RSA_AES_TWO_STEP: Self = Self(13);
    pub const TIGHT: Self = Self(16);
    pub const ULTRA: Self = Self(17);
    pub const TLS: Self = Self(18);
    pub const VENCRYPT: Self = Self(19);
    pub const SASL: Self = Self(20);
    pub const MD5_HASH_AUTHENTICATION: Self = Self(21);
    pub const XVP_AUTHENTICATION: Self = Self(22);
    pub const SECURE_TUNNEL: Self = Self(23);
    pub const INTEGRATED_SSH: Self = Self(24);
    pub const DIFFIE_HELLMAN_AUTHENTICATION: Self = Self(30);
    // This security type is not publicly described anywhere
    // and used only when connecting to the MacOS VNC server.
    // It performs similar authentication as DIFFIE_HELLMAN_AUTHENTICATION.
    // 31 tells the server that we want to observe the machine.
    pub const ARD_ASK_TO_OBSERVE: Self = Self(31);
    // This security type is not publicly described anywhere
    // and used only when connecting to the MacOS VNC server.
    // It performs similar authentication as DIFFIE_HELLMAN_AUTHENTICATION.
    // 32 tells the server that we want to control the machine.
    pub const ARD_ASK_TO_CONTROL: Self = Self(32);
    pub const MSLOGONII_AUTHENTICATION: Self = Self(113);
    pub const RSA_AES_256: Self = Self(129);
    pub const RSA_AES_256_UNENCRYPTED: Self = Self(130);
    pub const RSA_AES_256_TWO_STEP: Self = Self(133);
}

impl SecurityType {
    pub fn name(self) -> Option<&'static str> {
        match self {
            Self::INVALID => Some("INVALID"),
            Self::NONE => Some("NONE"),
            Self::VNC_AUTHENTICATION => Some("VNC AUTHENTICATION"),
            Self::RSA_AES => Some("RSA AES"),
            Self::RSA_AES_UNENCRYPTED => Some("RSA AES UNENCRYPTED"),
            Self::RSA_AES_TWO_STEP => Some("RSA AES TWO STEP"),
            Self::TIGHT => Some("TIGHT"),
            Self::ULTRA => Some("ULTRA"),
            Self::TLS => Some("TLS"),
            Self::VENCRYPT => Some("VENCRYPT"),
            Self::SASL => Some("SASL"),
            Self::MD5_HASH_AUTHENTICATION => Some("MD5 HASH AUTHENTICATION"),
            Self::XVP_AUTHENTICATION => Some("XVP AUTHENTICATION"),
            Self::SECURE_TUNNEL => Some("SECURE TUNNEL"),
            Self::INTEGRATED_SSH => Some("INTEGRATED SSH"),
            Self::DIFFIE_HELLMAN_AUTHENTICATION => Some("DIFFIE HELLMAN AUTHENTICATION"),
            Self::ARD_ASK_TO_OBSERVE => Some("ARD_ASK_TO_OBSERVE"),
            Self::ARD_ASK_TO_CONTROL => Some("ARD_ASK_TO_CONTROL"),
            Self::MSLOGONII_AUTHENTICATION => Some("MSLOGONII AUTHENTICATION"),
            Self::RSA_AES_256 => Some("RSA AES 256"),
            Self::RSA_AES_256_UNENCRYPTED => Some("RSA AES 256 UNENCRYPTED"),
            Self::RSA_AES_256_TWO_STEP => Some("RSA AES 256 TWO STEP"),
            Self(31..=35) => Some("APPLE OTHER"),
            Self(7..=12 | 14 | 15 | 128 | 131 | 132 | 134..=255) => Some("REALVNC OTHER"),
            _ => None,
        }
    }
}

impl From<u8> for SecurityType {
    fn from(value: u8) -> Self {
        SecurityType(value)
    }
}

impl From<SecurityType> for u8 {
    fn from(value: SecurityType) -> Self {
        value.0
    }
}

impl From<&SecurityType> for u8 {
    fn from(value: &SecurityType) -> Self {
        value.0
    }
}

impl From<SecurityType> for u32 {
    fn from(value: SecurityType) -> Self {
        u32::from(value.0)
    }
}

impl From<&SecurityType> for u32 {
    fn from(value: &SecurityType) -> Self {
        u32::from(value.0)
    }
}

// begin-no-coverage //
impl fmt::Debug for SecurityType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        <Self as fmt::Display>::fmt(self, f)
    }
}

impl fmt::Display for SecurityType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{{{:03}}}", self.name().unwrap_or("OTHER"), self.0)
    }
}
// end-no-coverage //
