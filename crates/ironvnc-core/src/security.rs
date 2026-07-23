use core::fmt;

/// Type of security of a connection.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[repr(transparent)]
pub struct SecurityType(u8);

// begin-no-coverage //
impl SecurityType {
    /// Size of a security type when encoded using a 8-bit unsigned integer
    pub const U8_LENGTH: usize = size_of::<u8>();
    /// Size of a security type when encoded using a 32-bit unsigned integer
    pub const U32_LENGTH: usize = size_of::<u32>();
    /// No security found
    pub const INVALID: Self = Self(0);
    /// No security is used
    pub const NONE: Self = Self(1);
    /// Basic VNC authentication
    pub const VNC_AUTHENTICATION: Self = Self(2);
    /// RSA for key exchange and AES for data encryption
    pub const RSA_AES: Self = Self(5);
    /// RSA_AES but data remains unencrypted
    pub const RSA_AES_UNENCRYPTED: Self = Self(6);
    /// RSA_AES involving a two-step authentication process
    pub const RSA_AES_TWO_STEP: Self = Self(13);
    /// TightVNC authentication
    pub const TIGHT: Self = Self(16);
    /// UltraVNC authentication
    pub const ULTRA: Self = Self(17);
    /// Transport Layer Security
    pub const TLS: Self = Self(18);
    /// RealVNC authentication
    pub const VENCRYPT: Self = Self(19);
    /// Simple Authentication and Security Layer
    pub const SASL: Self = Self(20);
    /// MD5 hashing for authentication
    pub const MD5_HASH_AUTHENTICATION: Self = Self(21);
    /// Citrix XenServer and Xen Cloud Platform authentication
    pub const XVP_AUTHENTICATION: Self = Self(22);
    /// Endpoint-to-endpoint connections
    pub const SECURE_TUNNEL: Self = Self(23);
    /// Secure Shell
    pub const INTEGRATED_SSH: Self = Self(24);

    /// This security scheme is also commonly referred to as the "ARD authentication" or "Mac authentication"
    #[doc(alias("ARD_AUTHENTICATION", "MAC_AUTHENTICATION"))]
    pub const DIFFIE_HELLMAN_AUTHENTICATION: Self = Self(30);

    /// ARD specific security type
    ///
    /// This security type is not publicly described anywhere and is only used for ARD.
    /// It performs similar authentication as DIFFIE_HELLMAN_AUTHENTICATION.
    /// 31 tells the server that we want to observe the machine.
    pub const ARD_ASK_TO_OBSERVE: Self = Self(31);

    /// ARD specific security type
    ///
    /// This security type is not publicly described anywhere and is only used for ARD.
    /// It performs similar authentication as DIFFIE_HELLMAN_AUTHENTICATION.
    /// 32 tells the server that we want to control the machine.
    pub const ARD_ASK_TO_CONTROL: Self = Self(32);

    /// Extended security type part of UltraVNC
    pub const MSLOGONII_AUTHENTICATION: Self = Self(113);
    /// UltraVNC DSM encryption plugin, legacy handshake
    pub const DSM_PLUGIN_OLD: Self = Self(114);
    /// UltraVNC DSM encryption plugin, integrated-plugin handshake
    pub const DSM_PLUGIN: Self = Self(115);
    /// RSA_AES but 256-bit AES cipher for encryption
    pub const RSA_AES_256: Self = Self(129);
    /// RSA_AES_256 but data remains unencrypted
    pub const RSA_AES_256_UNENCRYPTED: Self = Self(130);
    /// RSA_AES_256 involving a two-step authentication process
    pub const RSA_AES_256_TWO_STEP: Self = Self(133);

    /// Returns `&'static str` representation of an [`SecurityType`] name if the encoding is known.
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
            Self::DSM_PLUGIN_OLD => Some("DSM PLUGIN OLD"),
            Self::DSM_PLUGIN => Some("DSM PLUGIN"),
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
