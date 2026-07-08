//! Handshaking messages

use alloc::vec::Vec;
use core::fmt;

use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, ReadCursor, SecurityType, StaticHint, StaticName as _, VncStr,
    WriteCursor, cast_length, check_fixed_part_size, decode_string, encode_string, ensure_fixed_part_size, ensure_size,
    impl_pdu_borrowing, impl_pdu_pod, string_check_length,
};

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

impl Hint for HandshakePduHint {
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

    /// Whether the `SecurityResult` message carries a failure reason string (RFB 3.8+ framing) or
    /// is just the bare `u32` status (RFB 3.3 framing).
    ///
    /// ARD reports version 003.889, which sorts above 003.008 byte-wise but is *not* RFB 3.8: Apple
    /// sends the bare `u32` status with no reason string. Treating it as 3.8 makes the decoder wait
    /// for a reason string that never arrives, hanging the handshake (e.g. on a bad password). So
    /// ARD must be excluded from the 3.8 framing here.
    pub fn security_result_has_reason(&self) -> bool {
        *self >= Self::V3_8 && *self != Self::V_ARD
    }
}

impl StaticHint for ProtocolVersion {
    const HINT: &'static dyn Hint = &HandshakePduHint::ProtocolVersion;
}

impl FindLength for ProtocolVersion {
    const FIXED_PART_SIZE: usize = 12 /* version message */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for ProtocolVersion {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_slice(b"RFB ");
        dst.write_array(&self.0);
        dst.write_u8(b'\n');

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> Decode<'de> for ProtocolVersion {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        if src.read_array::<3>() != *b"RFB" {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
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

impl IntoOwned for SecurityListV37<'_> {
    type Owned = OwnedSecurityListV37;

    fn into_owned(self) -> Self::Owned {
        match self {
            Self::Success { security_types } => SecurityListV37::Success { security_types },
            Self::Failure { reason } => SecurityListV37::Failure {
                reason: reason.into_owned(),
            },
        }
    }
}

impl StaticHint for SecurityListV37<'_> {
    const HINT: &'static dyn Hint = &HandshakePduHint::SecurityListV37;
}

impl FindLength for SecurityListV37<'_> {
    const FIXED_PART_SIZE: usize = 1 /* number-of-security-types */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let additional_length = match bytes[0] {
            0 => string_check_length!(in: bytes, offset: 1, field: "reason")
                .checked_add(4)
                .ok_or(Error::FieldTooBig {
                    name: Self::NAME,
                    field: "string length",
                })?,
            1.. => usize::from(bytes[0]) * SecurityType::U8_LENGTH, // number-of-security-types * U8
        };

        let total_length = Self::FIXED_PART_SIZE
            .checked_add(additional_length)
            .ok_or(Error::FieldTooBig {
                name: Self::NAME,
                field: "length",
            })?;

        Ok(Some(total_length))
    }
}

impl Encode for SecurityListV37<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            SecurityListV37::Success { security_types } => {
                let length = cast_length!(security_types.len(), "security-types")?;

                if length == 0 {
                    return Err(Error::InvalidMessage {
                        name: Self::NAME,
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

    fn frame_length(&self) -> usize {
        let additional_length = match self {
            SecurityListV37::Success { security_types } => security_types.len() * SecurityType::U8_LENGTH,
            SecurityListV37::Failure { reason } => reason.len().saturating_add(4),
        };

        let frame_length = Self::FIXED_PART_SIZE.saturating_add(additional_length);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl<'de> Decode<'de> for SecurityListV37<'de> {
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

            let security_types = core::iter::repeat_with(|| SecurityType::from(src.read_u8()))
                .take(number_of_security_types)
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

impl StaticHint for SecurityChoiceV37 {
    const HINT: &'static dyn Hint = &HandshakePduHint::SecurityChoiceV37;
}

impl FindLength for SecurityChoiceV37 {
    const FIXED_PART_SIZE: usize = SecurityType::U8_LENGTH /* security-type */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for SecurityChoiceV37 {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(u8::from(self.security_type));

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> Decode<'de> for SecurityChoiceV37 {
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

impl IntoOwned for SecurityChoiceV33<'_> {
    type Owned = OwnedSecurityChoiceV33;

    fn into_owned(self) -> Self::Owned {
        match self {
            Self::Success { security_type } => SecurityChoiceV33::Success { security_type },
            Self::Failure { reason } => SecurityChoiceV33::Failure {
                reason: reason.into_owned(),
            },
        }
    }
}

impl StaticHint for SecurityChoiceV33<'_> {
    const HINT: &'static dyn Hint = &HandshakePduHint::SecurityChoiceV33;
}

impl FindLength for SecurityChoiceV33<'_> {
    const FIXED_PART_SIZE: usize = SecurityType::U32_LENGTH /* security-type */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let additional_length = match u32::from_be_bytes(
            bytes[..4]
                .try_into()
                .expect("`bytes` is checked to have at least 4 bytes"),
        ) {
            0 => string_check_length!(in: bytes, offset: 4, field: "reason")
                .checked_add(4)
                .ok_or(Error::FieldTooBig {
                    name: Self::NAME,
                    field: "string length",
                })?,
            1.. => 0,
        };

        let frame_length = Self::FIXED_PART_SIZE
            .checked_add(additional_length)
            .ok_or(Error::FieldTooBig {
                name: Self::NAME,
                field: "frame_length",
            })?;
        Ok(Some(frame_length))
    }
}

impl Encode for SecurityChoiceV33<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            SecurityChoiceV33::Success { security_type } => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#security
                // The security-type may only take the value 0, 1 or 2.
                let security_type = match u8::from(security_type) {
                    0 => {
                        return Err(Error::InvalidMessage {
                            name: Self::NAME,
                            field: "security-type",
                            reason: "expected security-type to be non-zero (non-invalid)",
                        });
                    }
                    value @ 1..=2 => u32::from(value),
                    3.. => {
                        return Err(Error::InvalidMessage {
                            name: Self::NAME,
                            field: "security-type",
                            reason: "may only take the value 0, 1 or 2",
                        });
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

    fn frame_length(&self) -> usize {
        let additional_length = match self {
            SecurityChoiceV33::Success { .. } => 0,
            SecurityChoiceV33::Failure { reason } => reason.len().saturating_add(4),
        };

        let frame_length = Self::FIXED_PART_SIZE.saturating_add(additional_length);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl<'de> Decode<'de> for SecurityChoiceV33<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#security
        // The security-type may only take the value 0, 1 or 2.
        let security_type = match src.read_u32() {
            value @ 0..=2 => {
                SecurityType::from(u8::try_from(value).expect("value is within range 0..=2 which fits u8"))
            }
            3.. => {
                return Err(Error::InvalidMessage {
                    name: Self::NAME,
                    field: "security-type",
                    reason: "may only take the value 0, 1 or 2",
                });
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
}

impl_pdu_borrowing!(SecurityResultV38, OwnedSecurityResultV38);

impl IntoOwned for SecurityResultV38<'_> {
    type Owned = OwnedSecurityResultV38;

    fn into_owned(self) -> Self::Owned {
        match self {
            Self::Ok => SecurityResultV38::Ok,
            Self::Failed { reason } => SecurityResultV38::Failed {
                reason: reason.into_owned(),
            },
            Self::FailedTooManyAttempts { reason } => SecurityResultV38::FailedTooManyAttempts {
                reason: reason.into_owned(),
            },
        }
    }
}

impl StaticHint for SecurityResultV38<'_> {
    const HINT: &'static dyn Hint = &HandshakePduHint::SecurityResultV38;
}

impl FindLength for SecurityResultV38<'_> {
    const FIXED_PART_SIZE: usize = 4 /* status */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let additional_length = match u32::from_be_bytes(
            bytes[..4]
                .try_into()
                .expect("`bytes` is checked to have at least 4 bytes"),
        ) {
            1..=2 => string_check_length!(in: bytes, offset: 4, field: "reason")
                .checked_add(4)
                .ok_or(Error::FieldTooBig {
                    name: Self::NAME,
                    field: "string length",
                })?,
            0 | 3.. => 0,
        };

        let frame_length = Self::FIXED_PART_SIZE
            .checked_add(additional_length)
            .ok_or(Error::FieldTooBig {
                name: Self::NAME,
                field: "frame_length",
            })?;

        Ok(Some(frame_length))
    }
}

impl Encode for SecurityResultV38<'_> {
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
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let additional_length = match self {
            SecurityResultV38::Ok => 0,
            SecurityResultV38::Failed { reason } | SecurityResultV38::FailedTooManyAttempts { reason } => {
                reason.len().saturating_add(4)
            }
        };

        let frame_length = Self::FIXED_PART_SIZE.saturating_add(additional_length);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl<'de> Decode<'de> for SecurityResultV38<'de> {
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
            3.. => Err(Error::InvalidMessage {
                name: Self::NAME,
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

impl StaticHint for SecurityResultV33 {
    const HINT: &'static dyn Hint = &HandshakePduHint::SecurityResultV33;
}

impl FindLength for SecurityResultV33 {
    const FIXED_PART_SIZE: usize = 4 /* status */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for SecurityResultV33 {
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

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> Decode<'de> for SecurityResultV33 {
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
                name: Self::NAME,
                field: "status",
                reason: "unknown status",
            }),
        }
    }
}
