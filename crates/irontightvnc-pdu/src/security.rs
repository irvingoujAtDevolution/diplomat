use alloc::vec::Vec;
use core::fmt::{Debug, Display, Formatter};

use ironvnc_core::{
    cast_length, check_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_pod, Decode, Encode, Error,
    FindLength, Hint, ReadCursor, StaticHint, WriteCursor,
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
pub enum TightTunnelCapability {
    NoTunnel,
}

impl TightTunnelCapability {
    fn try_from(code: i32, vendor: &[u8; 4], signature: &[u8; 8]) -> Result<Self, Error> {
        // Note that the code is not the only thing identifying a capability.
        // The client must ensure that all members of the structure match before using the capability.
        //
        // Reference: https://github.com/rfbproto/rfbproto/blob/f2ccc7e458a9f0937a703094697c8b097396b7f8/rfbproto.rst#tight-security-type
        match (code, vendor, signature) {
            (0, TGHT_VENDOR, NO_TUNNEL_SIGNATURE) => Ok(TightTunnelCapability::NoTunnel),
            _ => Err(Error::InvalidMessage {
                name: "TunnelCapability",
                field: "tunnel",
                reason: "unknown tunnel capability value",
            }),
        }
    }

    pub fn code(&self) -> i32 {
        match self {
            TightTunnelCapability::NoTunnel => 0,
        }
    }

    fn vendor(&self) -> &[u8; 4] {
        match self {
            TightTunnelCapability::NoTunnel => TGHT_VENDOR,
        }
    }

    fn signature(&self) -> &[u8; 8] {
        match self {
            TightTunnelCapability::NoTunnel => NO_TUNNEL_SIGNATURE,
        }
    }

    fn name(&self) -> &str {
        match self {
            TightTunnelCapability::NoTunnel => "NO TUNNEL",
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

        TightTunnelCapability::try_from(code, &vendor, &signature)
    }
}

impl Debug for TightTunnelCapability {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        <Self as Display>::fmt(self, f)
    }
}

impl Display for TightTunnelCapability {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.name())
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

        Ok(Some(
            Self::FIXED_PART_SIZE + tunnels_count * TightTunnelCapability::FIXED_PART_SIZE,
        ))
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
        Self::FIXED_PART_SIZE + self.tunnels.len() * TightTunnelCapability::FIXED_PART_SIZE
    }
}

impl Decode<'_> for TunnelList {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let tunnels_count = cast_length!(src.read_u32(), "tunnels count")?;

        ensure_size!(in: src, size: tunnels_count * TightTunnelCapability::FIXED_PART_SIZE);

        let mut tunnels = Vec::with_capacity(tunnels_count);
        for _ in 0..tunnels_count {
            tunnels.push(TightTunnelCapability::decode_cursor(src)?);
        }

        Ok(Self { tunnels })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum TightSecuritySubtype {
    None,
    VncAuth,
    VeNCrypt,
    SASL, // Not supported
    UnixLoginAuth,
    ExternalAuth, // Not supported
}

impl TightSecuritySubtype {
    fn try_from(code: i32, vendor: &[u8; 4], signature: &[u8; 8]) -> Result<Self, Error> {
        // Note that the code is not the only thing identifying a capability.
        // The client must ensure that all members of the structure match before using the capability.
        //
        // Reference: https://github.com/rfbproto/rfbproto/blob/f2ccc7e458a9f0937a703094697c8b097396b7f8/rfbproto.rst#tight-security-type
        match (code, vendor, signature) {
            (1, STDV_VENDOR, NONE_AUTH_SIGNATURE) => Ok(TightSecuritySubtype::None),
            (2, STDV_VENDOR, VNC_AUTH_SIGNATURE) => Ok(TightSecuritySubtype::VncAuth),
            (19, VENC_VENDOR, VENCRYPT_SIGNATURE) => Ok(TightSecuritySubtype::VeNCrypt),
            (20, GTKV_VENDOR, SASL_SIGNATURE) => Ok(TightSecuritySubtype::SASL),
            (129, TGHT_VENDOR, UNIX_LOGIN_AUTH_SIGNATURE) => Ok(TightSecuritySubtype::UnixLoginAuth),
            (130, TGHT_VENDOR, EXTERNAL_AUTH_SIGNATURE) => Ok(TightSecuritySubtype::ExternalAuth),
            _ => Err(Error::InvalidMessage {
                name: "TightSecurityCapability",
                field: "security subtype",
                reason: "unknown security subtype value",
            }),
        }
    }

    pub fn code(&self) -> i32 {
        match self {
            TightSecuritySubtype::None => 1,
            TightSecuritySubtype::VncAuth => 2,
            TightSecuritySubtype::VeNCrypt => 19,
            TightSecuritySubtype::SASL => 20,
            TightSecuritySubtype::UnixLoginAuth => 129,
            TightSecuritySubtype::ExternalAuth => 130,
        }
    }

    fn vendor(&self) -> &[u8; 4] {
        match self {
            TightSecuritySubtype::None => STDV_VENDOR,
            TightSecuritySubtype::VncAuth => STDV_VENDOR,
            TightSecuritySubtype::VeNCrypt => VENC_VENDOR,
            TightSecuritySubtype::SASL => GTKV_VENDOR,
            TightSecuritySubtype::UnixLoginAuth => TGHT_VENDOR,
            TightSecuritySubtype::ExternalAuth => TGHT_VENDOR,
        }
    }

    fn signature(&self) -> &[u8; 8] {
        match self {
            TightSecuritySubtype::None => NONE_AUTH_SIGNATURE,
            TightSecuritySubtype::VncAuth => VNC_AUTH_SIGNATURE,
            TightSecuritySubtype::VeNCrypt => VENCRYPT_SIGNATURE,
            TightSecuritySubtype::SASL => SASL_SIGNATURE,
            TightSecuritySubtype::UnixLoginAuth => UNIX_LOGIN_AUTH_SIGNATURE,
            TightSecuritySubtype::ExternalAuth => EXTERNAL_AUTH_SIGNATURE,
        }
    }

    fn name(&self) -> &str {
        match self {
            TightSecuritySubtype::None => "NONE",
            TightSecuritySubtype::VncAuth => "VNC AUTHENTICATION",
            TightSecuritySubtype::VeNCrypt => "VENCRYPT",
            TightSecuritySubtype::SASL => "SASL",
            TightSecuritySubtype::UnixLoginAuth => "TIGHT UNIX LOGIN AUTHENTICATION",
            TightSecuritySubtype::ExternalAuth => "EXTERNAL AUTHENTICATION",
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

        TightSecuritySubtype::try_from(code, &vendor, &signature)
    }
}

impl Debug for TightSecuritySubtype {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        <Self as Display>::fmt(self, f)
    }
}

impl Display for TightSecuritySubtype {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.name())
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

        Ok(Some(
            Self::FIXED_PART_SIZE + subtypes_count * TightSecuritySubtype::FIXED_PART_SIZE,
        ))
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
        Self::FIXED_PART_SIZE + self.security_subtypes.len() * TightSecuritySubtype::FIXED_PART_SIZE
    }
}

impl Decode<'_> for SecuritySubtypeList {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let subtypes_count = cast_length!(src.read_u32(), "subtypes count")?;

        ensure_size!(in: src, size: subtypes_count * TightSecuritySubtype::FIXED_PART_SIZE);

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
