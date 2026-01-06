use alloc::vec::Vec;
use core::fmt::{Debug, Display, Formatter};

use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, ReadCursor, StaticHint, StaticName as _, WriteCursor, cast_length,
    check_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_pod,
};

const TGHT_VENDOR: &[u8; 4] = b"TGHT";
const STDV_VENDOR: &[u8; 4] = b"STDV";
const VENC_VENDOR: &[u8; 4] = b"VENC";
const GTKV_VENDOR: &[u8; 4] = b"GTKV";

const NO_TUNNEL_SIGNATURE: &[u8; 8] = b"NOTUNNEL";

const NONE_AUTH_SIGNATURE: &[u8; 8] = b"NOAUTH__";
const VNC_AUTH_SIGNATURE: &[u8; 8] = b"VNCAUTH_";
const VENCRYPT_SIGNATURE: &[u8; 8] = b"VENCRYPT";
const SASL_SIGNATURE: &[u8; 8] = b"SASL____";
const UNIX_LOGIN_AUTH_SIGNATURE: &[u8; 8] = b"ULGNAUTH";
const EXTERNAL_AUTH_SIGNATURE: &[u8; 8] = b"XTRNAUTH";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TightPduHint {
    TunnelCapability,
    TunnelList,
    SecuritySubtype,
    SecuritySubtypeList,
    SelectCapability,
}

impl Hint for TightPduHint {
    fn as_str(&self) -> &'static str {
        match &self {
            TightPduHint::TunnelCapability => "TunnelCapability",
            TightPduHint::TunnelList => "TunnelList",
            TightPduHint::SecuritySubtype => "SecuritySubtype",
            TightPduHint::SecuritySubtypeList => "SecuritySubtypeList",
            TightPduHint::SelectCapability => "SelectCapability",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct TightTunnelCapability(i32, [u8; 4], [u8; 8]);

impl TightTunnelCapability {
    pub const NO_TUNNEL: Self = Self(0, *TGHT_VENDOR, *NO_TUNNEL_SIGNATURE);

    fn from(code: i32, vendor: &[u8; 4], signature: &[u8; 8]) -> Self {
        // Note that the code is not the only thing identifying a capability.
        // The client must ensure that all members of the structure match before using the capability.
        //
        // Reference: https://github.com/rfbproto/rfbproto/blob/f2ccc7e458a9f0937a703094697c8b097396b7f8/rfbproto.rst#tight-security-type
        Self(code, *vendor, *signature)
    }

    pub fn code(&self) -> i32 {
        self.0
    }

    fn vendor(&self) -> &[u8; 4] {
        &self.1
    }

    fn signature(&self) -> &[u8; 8] {
        &self.2
    }

    fn name(self) -> Option<&'static str> {
        match self {
            Self::NO_TUNNEL => Some("NO TUNNEL"),
            _ => None,
        }
    }
}

impl_pdu_pod!(TightTunnelCapability);

impl StaticHint for TightTunnelCapability {
    const HINT: &'static dyn Hint = &TightPduHint::TunnelCapability;
}

impl FindLength for TightTunnelCapability {
    const FIXED_PART_SIZE: usize = 4 /* tunnel capability code */ + 4 /* vendor */ + 8 /* signature */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for TightTunnelCapability {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_i32(self.code());
        dst.write_array::<4>(self.vendor());
        dst.write_array::<8>(self.signature());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for TightTunnelCapability {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let code = src.read_i32();
        let vendor = src.read_array::<4>();
        let signature = src.read_array::<8>();

        Ok(TightTunnelCapability::from(code, &vendor, &signature))
    }
}

impl Debug for TightTunnelCapability {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        <Self as Display>::fmt(self, f)
    }
}

impl Display for TightTunnelCapability {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.name().unwrap_or("OTHER"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct TunnelList {
    pub tunnels: Vec<TightTunnelCapability>,
}

impl_pdu_pod!(TunnelList);

impl StaticHint for TunnelList {
    const HINT: &'static dyn Hint = &TightPduHint::TunnelList;
}

impl FindLength for TunnelList {
    const FIXED_PART_SIZE: usize = 4 /* number of tunnels */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let tunnels_count: usize = cast_length!(src.read_u32(), "tunnels count")?;

        let Some(tunnels_size) = tunnels_count.checked_mul(TightTunnelCapability::FIXED_PART_SIZE) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "tunnels_size",
            });
        };

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`tunnels_size` max value 4_294_967_280. \
        If add it to `Self::FIXED_PART_SIZE`, it won't overflow usize"
        )]
        let frame_length = Self::FIXED_PART_SIZE + tunnels_size;

        Ok(Some(frame_length))
    }
}

impl Encode for TunnelList {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u32(cast_length!(self.tunnels.len(), "tunnels count")?);

        for tunnel in &self.tunnels {
            tunnel.encode_cursor(dst)?;
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(
            self.tunnels
                .len()
                .saturating_mul(TightTunnelCapability::FIXED_PART_SIZE),
        );
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl Decode<'_> for TunnelList {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let tunnels_count: usize = cast_length!(src.read_u32(), "tunnels count")?;

        let Some(tunnels_size) = tunnels_count.checked_mul(TightTunnelCapability::FIXED_PART_SIZE) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "tunnels_size",
            });
        };
        ensure_size!(in: src, size: tunnels_size);

        let mut tunnels = Vec::with_capacity(tunnels_count);
        for _ in 0..tunnels_count {
            tunnels.push(TightTunnelCapability::decode_cursor(src)?);
        }

        Ok(Self { tunnels })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct TightSecuritySubtype(i32, [u8; 4], [u8; 8]);

impl TightSecuritySubtype {
    pub const NONE: Self = Self(1, *STDV_VENDOR, *NONE_AUTH_SIGNATURE);
    pub const VNC_AUTHENTICATION: Self = Self(2, *STDV_VENDOR, *VNC_AUTH_SIGNATURE);
    pub const VENCRYPT: Self = Self(19, *VENC_VENDOR, *VENCRYPT_SIGNATURE);
    pub const SASL: Self = Self(20, *GTKV_VENDOR, *SASL_SIGNATURE); // Not supported
    pub const UNIX_LOGIN_AUTHENTICATION: Self = Self(129, *TGHT_VENDOR, *UNIX_LOGIN_AUTH_SIGNATURE);
    pub const EXTERNAL_AUTHENTICATION: Self = Self(130, *TGHT_VENDOR, *EXTERNAL_AUTH_SIGNATURE); // Not supported

    fn from(code: i32, vendor: &[u8; 4], signature: &[u8; 8]) -> Self {
        // Note that the code is not the only thing identifying a capability.
        // The client must ensure that all members of the structure match before using the capability.
        //
        // Reference: https://github.com/rfbproto/rfbproto/blob/f2ccc7e458a9f0937a703094697c8b097396b7f8/rfbproto.rst#tight-security-type
        Self(code, *vendor, *signature)
    }

    pub fn code(&self) -> i32 {
        self.0
    }

    fn vendor(&self) -> &[u8; 4] {
        &self.1
    }

    fn signature(&self) -> &[u8; 8] {
        &self.2
    }

    fn name(self) -> Option<&'static str> {
        match self {
            Self::NONE => Some("NONE"),
            Self::VNC_AUTHENTICATION => Some("VNC AUTHENTICATION"),
            Self::VENCRYPT => Some("VENCRYPT"),
            Self::SASL => Some("SASL"),
            Self::UNIX_LOGIN_AUTHENTICATION => Some("TIGHT UNIX LOGIN AUTHENTICATION"),
            Self::EXTERNAL_AUTHENTICATION => Some("EXTERNAL AUTHENTICATION"),
            _ => None,
        }
    }
}

impl_pdu_pod!(TightSecuritySubtype);

impl StaticHint for TightSecuritySubtype {
    const HINT: &'static dyn Hint = &TightPduHint::SecuritySubtype;
}

impl FindLength for TightSecuritySubtype {
    const FIXED_PART_SIZE: usize = 4 /* subtype code */ + 4 /* vendor */ + 8 /* signature */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for TightSecuritySubtype {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_i32(self.code());
        dst.write_array::<4>(self.vendor());
        dst.write_array::<8>(self.signature());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for TightSecuritySubtype {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let code = src.read_i32();
        let vendor = src.read_array::<4>();
        let signature = src.read_array::<8>();

        Ok(TightSecuritySubtype::from(code, &vendor, &signature))
    }
}

impl Debug for TightSecuritySubtype {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        <Self as Display>::fmt(self, f)
    }
}

impl Display for TightSecuritySubtype {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.name().unwrap_or("OTHER"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SecuritySubtypeList {
    pub security_subtypes: Vec<TightSecuritySubtype>,
}

impl_pdu_pod!(SecuritySubtypeList);

impl StaticHint for SecuritySubtypeList {
    const HINT: &'static dyn Hint = &TightPduHint::SecuritySubtypeList;
}

impl FindLength for SecuritySubtypeList {
    const FIXED_PART_SIZE: usize = 4 /* number of security subtypes */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let subtypes_count: usize = cast_length!(src.read_u32(), "subtypes count")?;

        let Some(subtypes_size) = subtypes_count.checked_mul(TightSecuritySubtype::FIXED_PART_SIZE) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "subtypes_size",
            });
        };

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`subtypes_size` max value 4_294_967_280. \
        If add it to `Self::FIXED_PART_SIZE`, it won't overflow usize"
        )]
        let frame_length = Self::FIXED_PART_SIZE + subtypes_size;
        Ok(Some(frame_length))
    }
}

impl Encode for SecuritySubtypeList {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u32(cast_length!(self.security_subtypes.len(), "subtypes count")?);

        for subtype in &self.security_subtypes {
            subtype.encode_cursor(dst)?;
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(
            self.security_subtypes
                .len()
                .saturating_mul(TightSecuritySubtype::FIXED_PART_SIZE),
        );
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl Decode<'_> for SecuritySubtypeList {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let subtypes_count: usize = cast_length!(src.read_u32(), "subtypes count")?;
        let Some(subtypes_size) = subtypes_count.checked_mul(TightSecuritySubtype::FIXED_PART_SIZE) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "subtypes_size",
            });
        };
        ensure_size!(in: src, size: subtypes_size);

        let mut security_subtypes = Vec::with_capacity(subtypes_count);
        for _ in 0..subtypes_count {
            security_subtypes.push(TightSecuritySubtype::decode_cursor(src)?);
        }

        Ok(Self { security_subtypes })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SelectCapability {
    pub code: i32,
}

impl_pdu_pod!(SelectCapability);

impl StaticHint for SelectCapability {
    const HINT: &'static dyn Hint = &TightPduHint::SelectCapability;
}

impl FindLength for SelectCapability {
    const FIXED_PART_SIZE: usize = 4 /* capability code */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for SelectCapability {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_i32(self.code);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for SelectCapability {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let code = src.read_i32();

        Ok(SelectCapability { code })
    }
}
