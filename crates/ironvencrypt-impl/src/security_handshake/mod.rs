mod ident;
mod plain;
mod x509;

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use core::any::Any;
use core::fmt::Debug;
use core::mem;

use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptProtocolVersion, VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
};
use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt as _, ConnectorResult, GenericAuthIdentity, NextFrameInfo, SecurityHandshake,
    Sequence, State, TransportUpgrade, expect_next_frame,
};
use ironvnc_core::{Decode as _, Encode as _, Secret, SecurityType, WriteBuf};
use ironvnc_rfc6143_impl::{NoSecurityHandshake, VncAuthenticationAuthIdentity, VncAuthenticationHandshake};
use tracing::{debug, warn};

pub use self::ident::VeNCryptIdentSecurityHandshake;
pub use self::plain::VeNCryptPlainSecurityHandshake;
pub use self::x509::VeNCryptX509Handshake;

const VENCRYPT_SUPPORTED_MAJOR_VERSION: u8 = 0;
const VENCRYPT_SUPPORTED_MINOR_VERSION: u8 = 2;

pub type VeNCryptSecuritySubtypeHandshake = Box<dyn SecurityHandshake<VeNCryptSecuritySubtype>>;

#[derive(Debug, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VeNCryptAuthIdentity {
    pub(super) username: Option<String>,
    pub(super) password: Option<Secret<String>>,
}

impl VeNCryptAuthIdentity {
    /// Builds an identity from optional credentials, deferring the "required" check to the selected
    /// subtype: a username is only needed for the Plain/Ident/X509Plain/X509Ident subtypes, so a caller (e.g. a
    /// wrapping security type such as Tight) may not have both values yet.
    pub fn new(username: Option<String>, password: Option<Secret<String>>) -> Self {
        Self { username, password }
    }
}

impl TryFrom<&mut GenericAuthIdentity> for VeNCryptAuthIdentity {
    type Error = ConnectorError;

    fn try_from(value: &mut GenericAuthIdentity) -> Result<Self, Self::Error> {
        let GenericAuthIdentity { username, password, .. } = value;

        // Take whatever credentials were provided without requiring them. VeNCrypt's subtypes have
        // different needs (X509Vnc/Vnc use only the password, X509None/None use neither), so the
        // "required" check is deferred until the subtype is actually selected.
        Ok(Self {
            username: username.take(),
            password: password.take(),
        })
    }
}

impl TryFrom<VeNCryptAuthIdentity> for VncAuthenticationAuthIdentity {
    type Error = ConnectorError;

    fn try_from(value: VeNCryptAuthIdentity) -> Result<Self, Self::Error> {
        let password = value
            .password
            .ok_or_else(|| ConnectorError::bad_credentials("password is required for VeNCrypt VNC authentication"))?;

        Ok(VncAuthenticationAuthIdentity::new(password.map()))
    }
}

#[derive(Debug)]
pub struct TlsTransportUpgradeType;

impl TransportUpgrade for TlsTransportUpgradeType {
    fn security_type(&self) -> SecurityType {
        SecurityType::VENCRYPT
    }
}

#[derive(Default, Debug)]
enum VeNCryptAuthState {
    #[default]
    VersionExchange,
    Ack {
        next_state: Box<VeNCryptAuthState>,
        expected_ack: u8,
    },
    SecurityHandshake {
        handshake: VeNCryptSecuritySubtypeHandshake,
    },
    SecuritySubtypeList,
    TransportUpgrade {
        upgrade_type: Option<Box<dyn TransportUpgrade>>,
        handshake: VeNCryptSecuritySubtypeHandshake,
    },
    Final,
}

impl State for VeNCryptAuthState {
    fn name(&self) -> &'static str {
        match &self {
            VeNCryptAuthState::VersionExchange => "VersionExchange",
            VeNCryptAuthState::Ack { .. } => "Acknowledge",
            VeNCryptAuthState::SecuritySubtypeList => "SecuritySubtypeList",
            VeNCryptAuthState::SecurityHandshake { .. } => "SecurityHandshake",
            VeNCryptAuthState::TransportUpgrade { .. } => "TransportUpgrade",
            VeNCryptAuthState::Final => "Final",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, VeNCryptAuthState::Final)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for VeNCryptAuthState {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let arbitrary_handshake =
            |u: &mut arbitrary::Unstructured<'a>| -> arbitrary::Result<VeNCryptSecuritySubtypeHandshake> {
                match u.choose_index(5)? {
                    0 => Ok(Box::new(VeNCryptNoSecurityHandshake::new())),
                    1 => Ok(Box::new(VeNCryptVncAuthenticationHandshake::new(
                        VncAuthenticationHandshake::arbitrary(u)?,
                    ))),
                    2 => Ok(Box::new(VeNCryptPlainSecurityHandshake::arbitrary(u)?)),
                    3 => Ok(Box::new(VeNCryptIdentSecurityHandshake::arbitrary(u)?)),
                    4 => Ok(Box::new(VeNCryptX509Handshake::arbitrary(u)?)),
                    _ => unreachable!(),
                }
            };

        Ok(match u.int_in_range(0..=5)? {
            0 => VeNCryptAuthState::VersionExchange,
            1 => VeNCryptAuthState::Ack {
                next_state: Box::new(VeNCryptAuthState::arbitrary(u)?),
                expected_ack: arbitrary::Arbitrary::arbitrary(u)?,
            },
            2 => VeNCryptAuthState::SecurityHandshake {
                handshake: arbitrary_handshake(u)?,
            },
            3 => VeNCryptAuthState::SecuritySubtypeList,
            4 => VeNCryptAuthState::TransportUpgrade {
                upgrade_type: Some(Box::new(TlsTransportUpgradeType)),
                handshake: arbitrary_handshake(u)?,
            },
            5 => VeNCryptAuthState::Final,
            _ => unreachable!(),
        })
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VeNCryptSecurityHandshake {
    identity: Option<VeNCryptAuthIdentity>,
    state: VeNCryptAuthState,
}

impl VeNCryptSecurityHandshake {
    pub fn new(identity: VeNCryptAuthIdentity) -> Self {
        Self {
            identity: Some(identity),
            state: VeNCryptAuthState::default(),
        }
    }
}

impl Sequence for VeNCryptSecurityHandshake {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        let (written, next_state) = match mem::take(&mut self.state) {
            VeNCryptAuthState::VersionExchange => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // After VeNCrypt security type is selected server sends the highest version of VeNCrypt it can support.
                let version = VeNCryptProtocolVersion::decode(input).map_err(ConnectorError::payload)?;

                debug!(?version, "Received");
                if version.major_version != VENCRYPT_SUPPORTED_MAJOR_VERSION
                    && version.minor_version != VENCRYPT_SUPPORTED_MINOR_VERSION
                {
                    return Err(ConnectorError::reason(
                        "Unsupported VeNCrypt version",
                        format!(
                            "{VENCRYPT_SUPPORTED_MAJOR_VERSION}.{VENCRYPT_SUPPORTED_MINOR_VERSION} is only supported version, but got {}.{}",
                            version.major_version, version.minor_version
                        ),
                    ));
                }

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // Then client sends back the highest VeNCrypt version it can support, up to version that it received from the server.
                let written = version.encode_buf(output).map_err(ConnectorError::payload)?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // After that server sends one byte response which indicates if everything is OK.
                // Non-zero value means failure and connection will be closed. Zero value means success.
                let state = VeNCryptAuthState::Ack {
                    next_state: Box::new(VeNCryptAuthState::SecuritySubtypeList),
                    expected_ack: 0,
                };

                (written, state)
            }
            VeNCryptAuthState::Ack {
                next_state,
                expected_ack,
            } => {
                let ack = VeNCryptAcknowledgment::decode(input).map_err(ConnectorError::payload)?;

                debug!(?ack, "Received");
                if ack.ack != expected_ack {
                    return Err(ConnectorError::reason(
                        "VeNCrypt acknowledgment",
                        format!(
                            "server's acknowledgment ({}) is not equal to expected ({})",
                            ack.ack, expected_ack
                        ),
                    ));
                }

                (0, *next_state)
            }
            VeNCryptAuthState::SecuritySubtypeList => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // Then server sends list of supported VeNCrypt subtypes.
                let subtypes = VeNCryptSecuritySubtypeList::decode(input).map_err(ConnectorError::payload)?;
                debug!(?subtypes, "Server offered security types");

                let identity = self
                    .identity
                    .take()
                    .ok_or_else(|| ConnectorError::general("no authentication identity for VeNCrypt handshake"))?;

                let handshake = vencrypt_security_select(&subtypes.security_subtypes, identity)?.ok_or_else(|| {
                    ConnectorError::general("server did not send any supported VeNCrypt security type")
                })?;

                let security_subtype = handshake.security_type();
                debug!(%security_subtype, "Selected VeNCrypt security type");

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // After that client selects one VeNCrypt subtype and sends back the number of that type.
                let written = security_subtype.encode_buf(output).map_err(ConnectorError::payload)?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // For TLS and X509 subtypes, the server then sends a one byte response which indicates if everything is OK.
                // Non-one value means failure and connection will be closed. One value means success.
                let next_state = if security_subtype.is_tls() || security_subtype.is_x509() {
                    VeNCryptAuthState::Ack {
                        next_state: Box::new(VeNCryptAuthState::SecurityHandshake { handshake }),
                        expected_ack: 1,
                    }
                } else if security_subtype == VeNCryptSecuritySubtype::None {
                    VeNCryptAuthState::Final
                } else {
                    VeNCryptAuthState::SecurityHandshake { handshake }
                };

                (written, next_state)
            }
            VeNCryptAuthState::SecurityHandshake { mut handshake } => {
                let written = handshake.step(input, output)?;

                let next_state = if let Some(transport_upgrade) = handshake.transport_upgrade_type() {
                    VeNCryptAuthState::TransportUpgrade {
                        upgrade_type: Some(transport_upgrade),
                        handshake,
                    }
                } else if handshake.state().is_terminal() {
                    VeNCryptAuthState::Final
                } else {
                    VeNCryptAuthState::SecurityHandshake { handshake }
                };

                (written, next_state)
            }
            VeNCryptAuthState::TransportUpgrade { .. } => {
                return Err(ConnectorError::general(
                    "VeNCrypt authentication failed: transport hasn't been upgraded",
                ));
            }
            VeNCryptAuthState::Final => return Err(ConnectorError::general("VeNCrypt authentication has finished")),
        };

        self.state = next_state;
        Ok(written)
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match &self.state {
            VeNCryptAuthState::VersionExchange => Some(expect_next_frame!(VeNCryptProtocolVersion)),
            VeNCryptAuthState::Ack { .. } => Some(expect_next_frame!(VeNCryptAcknowledgment)),
            VeNCryptAuthState::SecuritySubtypeList => Some(expect_next_frame!(VeNCryptSecuritySubtypeList)),
            VeNCryptAuthState::SecurityHandshake { handshake } => handshake.next_frame_info(),
            VeNCryptAuthState::Final => None,
            VeNCryptAuthState::TransportUpgrade { .. } => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake<SecurityType> for VeNCryptSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::VENCRYPT
    }

    fn transport_upgrade_type(&mut self) -> Option<Box<dyn TransportUpgrade>> {
        if let VeNCryptAuthState::TransportUpgrade {
            upgrade_type,
            handshake: _,
        } = &mut self.state
        {
            upgrade_type.take()
        } else {
            None
        }
    }

    fn mark_transport_as_upgraded(&mut self) {
        debug_assert!(
            matches!(self.state, VeNCryptAuthState::TransportUpgrade { .. }),
            "VeNCryptSecurityHandshake is not in TransportUpgrade state"
        );

        let state = mem::take(&mut self.state);
        self.state = if let VeNCryptAuthState::TransportUpgrade { mut handshake, .. } = state {
            handshake.mark_transport_as_upgraded();
            VeNCryptAuthState::SecurityHandshake { handshake }
        } else {
            state
        };
    }
}

#[derive(Debug)]
struct VeNCryptNoSecurityHandshake(NoSecurityHandshake);

impl VeNCryptNoSecurityHandshake {
    pub(crate) fn new() -> Self {
        Self(NoSecurityHandshake)
    }
}

impl Sequence for VeNCryptNoSecurityHandshake {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        self.0.step(input, output)
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        self.0.next_frame_info()
    }

    fn state(&self) -> &dyn State {
        self.0.state()
    }
}

impl SecurityHandshake<VeNCryptSecuritySubtype> for VeNCryptNoSecurityHandshake {
    fn security_type(&self) -> VeNCryptSecuritySubtype {
        VeNCryptSecuritySubtype::None
    }
}

#[derive(Debug)]
struct VeNCryptVncAuthenticationHandshake(VncAuthenticationHandshake);

impl VeNCryptVncAuthenticationHandshake {
    pub(crate) fn new(vnc: VncAuthenticationHandshake) -> Self {
        Self(vnc)
    }
}

impl Sequence for VeNCryptVncAuthenticationHandshake {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        self.0.step(input, output)
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        self.0.next_frame_info()
    }

    fn state(&self) -> &dyn State {
        self.0.state()
    }
}

impl SecurityHandshake<VeNCryptSecuritySubtype> for VeNCryptVncAuthenticationHandshake {
    fn security_type(&self) -> VeNCryptSecuritySubtype {
        VeNCryptSecuritySubtype::Vnc
    }
}

fn vencrypt_security_select(
    types: &[VeNCryptSecuritySubtype],
    identity: VeNCryptAuthIdentity,
) -> ConnectorResult<Option<VeNCryptSecuritySubtypeHandshake>> {
    let vencrypt_subtype_priority = |subtype: &VeNCryptSecuritySubtype| -> u32 {
        match subtype {
            VeNCryptSecuritySubtype::X509Sasl => 0,
            VeNCryptSecuritySubtype::X509Ident => 4,
            VeNCryptSecuritySubtype::X509Plain => 6,
            VeNCryptSecuritySubtype::X509Vnc => 5,
            VeNCryptSecuritySubtype::X509None => 4,
            VeNCryptSecuritySubtype::Plain => 3,
            VeNCryptSecuritySubtype::Ident => 1,
            VeNCryptSecuritySubtype::Vnc => 2,
            VeNCryptSecuritySubtype::None => 1,
            VeNCryptSecuritySubtype::TlsSasl
            | VeNCryptSecuritySubtype::TlsNone
            | VeNCryptSecuritySubtype::TlsVnc
            | VeNCryptSecuritySubtype::TlsPlain
            | VeNCryptSecuritySubtype::TlsIdent => 0,
        }
    };

    let Some(selected) = types.iter().reduce(|selected, other| {
        if vencrypt_subtype_priority(selected) > vencrypt_subtype_priority(other) {
            selected
        } else {
            other
        }
    }) else {
        return Ok(None);
    };

    // Credential validation is deferred to here, once the subtype is known: Plain/X509Plain need a
    // username and password, Vnc/X509Vnc need only the password, and None/X509None need neither.
    let handshake: VeNCryptSecuritySubtypeHandshake = match selected {
        VeNCryptSecuritySubtype::Plain => Box::new(VeNCryptPlainSecurityHandshake::try_new(identity)?),
        VeNCryptSecuritySubtype::Ident => Box::new(VeNCryptIdentSecurityHandshake::try_new(identity)?),
        VeNCryptSecuritySubtype::X509None => Box::new(VeNCryptX509Handshake::none(NoSecurityHandshake)),
        VeNCryptSecuritySubtype::X509Vnc => Box::new(VeNCryptX509Handshake::vnc(VncAuthenticationHandshake::new(
            identity.try_into()?,
        ))),
        VeNCryptSecuritySubtype::X509Plain => Box::new(VeNCryptX509Handshake::plain(
            VeNCryptPlainSecurityHandshake::try_new(identity)?,
        )),
        VeNCryptSecuritySubtype::X509Ident => Box::new(VeNCryptX509Handshake::ident(
            VeNCryptIdentSecurityHandshake::try_new(identity)?,
        )),
        VeNCryptSecuritySubtype::Vnc => Box::new(VeNCryptVncAuthenticationHandshake::new(
            VncAuthenticationHandshake::new(identity.try_into()?),
        )),
        VeNCryptSecuritySubtype::None => Box::new(VeNCryptNoSecurityHandshake::new()),
        VeNCryptSecuritySubtype::TlsNone
        | VeNCryptSecuritySubtype::TlsVnc
        | VeNCryptSecuritySubtype::TlsPlain
        | VeNCryptSecuritySubtype::TlsIdent => {
            warn!("Anonymous TLS is no supported");
            return Ok(None);
        }
        VeNCryptSecuritySubtype::TlsSasl | VeNCryptSecuritySubtype::X509Sasl => {
            warn!("SASL subtypes are not supported");
            return Ok(None);
        }
    };

    Ok(Some(handshake))
}
