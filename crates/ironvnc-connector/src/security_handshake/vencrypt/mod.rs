mod plain;
mod x509;

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::any::Any;
use core::fmt::Debug;
use core::mem;

use ironvencrypt_pdu::*;
use ironvnc_pdu::handshake::SecurityType;
use ironvnc_pdu::{PduDecode, PduEncode};

use crate::client::GenericAuthIdentity;
use crate::secret::Secret;
use crate::security_handshake::vencrypt::plain::VeNCryptPlainSecurityHandshake;
use crate::security_handshake::vencrypt::x509::VeNCryptX509Handshake;
use crate::security_handshake::{
    NoSecurityHandshake, SecurityHandshake, TransportUpgradeType, VncAuthenticationAuthIdentity,
    VncAuthenticationHandshake,
};
use crate::{Error, NextFrameInfo, Sequence, State};

const VENCRYPT_SUPPORTED_MAJOR_VERSION: u8 = 0;
const VENCRYPT_SUPPORTED_MINOR_VERSION: u8 = 2;

pub type VeNCryptSecuritySubtypeHandshake = Box<dyn SecurityHandshake<VeNCryptSecuritySubtype>>;

#[derive(Debug, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VeNCryptAuthIdentity {
    username: String,
    password: Secret<String>,
}

impl TryFrom<&mut GenericAuthIdentity> for VeNCryptAuthIdentity {
    type Error = Error;

    fn try_from(value: &mut GenericAuthIdentity) -> Result<Self, Self::Error> {
        let GenericAuthIdentity { username, password, .. } = value;

        Ok(Self {
            username: username
                .take()
                .ok_or(Error::new("username is required for VeNCrypt authentication"))?,
            password: password
                .take()
                .ok_or(Error::new("password is required for VeNCrypt authentication"))?,
        })
    }
}

impl From<VeNCryptAuthIdentity> for VncAuthenticationAuthIdentity {
    fn from(value: VeNCryptAuthIdentity) -> Self {
        let VeNCryptAuthIdentity { password, .. } = value;

        VncAuthenticationAuthIdentity::new(password.as_ref().clone().into_bytes())
    }
}

#[derive(Default, Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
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
        #[cfg_attr(feature = "arbitrary", arbitrary(value = Some(TransportUpgradeType::TLS)))]
        upgrade_type: Option<TransportUpgradeType>,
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
    fn step(&mut self, input: &[u8], output: &mut Vec<u8>) -> Result<usize, Error> {
        let (written, next_state) = match mem::take(&mut self.state) {
            VeNCryptAuthState::VersionExchange => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // After VeNCrypt security type is selected server sends the highest version of VeNCrypt it can support.
                let version = VeNCryptProtocolVersion::decode(input)?;

                debug!(?version, "Received");
                if version.major_version != VENCRYPT_SUPPORTED_MAJOR_VERSION
                    && version.minor_version != VENCRYPT_SUPPORTED_MINOR_VERSION
                {
                    return Err(Error::new("Unsupported VeNCrypt version").with_reason(
                        format!(
                            "{VENCRYPT_SUPPORTED_MAJOR_VERSION}.{VENCRYPT_SUPPORTED_MINOR_VERSION} is only supported version, but got {}.{}",
                            version.major_version, version.minor_version
                        )
                        .into(),
                    ));
                }

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // Then client sends back the highest VeNCrypt version it can support, up to version that it received from the server.
                output.resize(version.frame_length(), 0);
                version.encode(output)?;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // After that server sends one byte response which indicates if everything is OK.
                // Non-zero value means failure and connection will be closed. Zero value means success.
                let state = VeNCryptAuthState::Ack {
                    next_state: Box::new(VeNCryptAuthState::SecuritySubtypeList),
                    expected_ack: 0,
                };

                (version.frame_length(), state)
            }
            VeNCryptAuthState::Ack {
                next_state,
                expected_ack,
            } => {
                let ack = VeNCryptAcknowledgment::decode(input)?;

                debug!(?ack, "Received");
                if ack.ack != expected_ack {
                    return Err(Error::new(
                        "VeNCrypt acknowledgment is not equal to expected{expected_ack}",
                    ));
                }

                (0, *next_state)
            }
            VeNCryptAuthState::SecuritySubtypeList => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // Then server sends list of supported VeNCrypt subtypes.
                let subtypes = VeNCryptSecuritySubtypeList::decode(input)?;
                debug!(?subtypes, "Server offered security types");

                let identity = self
                    .identity
                    .take()
                    .ok_or(Error::new("No authentication identity for VeNCrypt handshake"))?;

                let handshake = vencrypt_security_select(&subtypes.security_subtypes, identity)
                    .ok_or(Error::new("server did not send any supported VeNCrypt security type"))?;

                let security_subtype = handshake.security_type();
                debug!(%security_subtype, "Selected VeNCrypt security type");

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // After that client selects one VeNCrypt subtype and sends back the number of that type.
                output.resize(security_subtype.frame_length(), 0);
                security_subtype.encode(output)?;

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

                (security_subtype.frame_length(), next_state)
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
                return Err(Error::new(
                    "VeNCrypt authentication failed: transport hasn't been upgraded",
                ))
            }
            VeNCryptAuthState::Final => return Err(Error::new("VeNCrypt authentication has finished")),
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

    fn transport_upgrade_type(&mut self) -> Option<TransportUpgradeType> {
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

impl SecurityHandshake<VeNCryptSecuritySubtype> for NoSecurityHandshake {
    fn security_type(&self) -> VeNCryptSecuritySubtype {
        VeNCryptSecuritySubtype::None
    }
}

impl SecurityHandshake<VeNCryptSecuritySubtype> for VncAuthenticationHandshake {
    fn security_type(&self) -> VeNCryptSecuritySubtype {
        VeNCryptSecuritySubtype::Vnc
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for VeNCryptSecuritySubtypeHandshake {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(4)? {
            0 => Ok(Box::new(NoSecurityHandshake)),
            1 => Ok(Box::new(VncAuthenticationHandshake::arbitrary(u)?)),
            2 => Ok(Box::new(VeNCryptPlainSecurityHandshake::arbitrary(u)?)),
            3 => Ok(Box::new(VeNCryptX509Handshake::arbitrary(u)?)),
            _ => unreachable!(),
        }
    }
}

fn vencrypt_security_select(
    types: &[VeNCryptSecuritySubtype],
    identity: VeNCryptAuthIdentity,
) -> Option<VeNCryptSecuritySubtypeHandshake> {
    let vencrypt_subtype_priority = |subtype: &VeNCryptSecuritySubtype| -> u32 {
        match subtype {
            VeNCryptSecuritySubtype::X509Sasl => 0,
            VeNCryptSecuritySubtype::X509Plain => 6,
            VeNCryptSecuritySubtype::X509Vnc => 5,
            VeNCryptSecuritySubtype::X509None => 4,
            VeNCryptSecuritySubtype::Plain => 3,
            VeNCryptSecuritySubtype::Vnc => 2,
            VeNCryptSecuritySubtype::None => 1,
            VeNCryptSecuritySubtype::TlsSasl
            | VeNCryptSecuritySubtype::TlsNone
            | VeNCryptSecuritySubtype::TlsVnc
            | VeNCryptSecuritySubtype::TlsPlain => 0,
        }
    };

    let selected = types.iter().reduce(|selected, other| {
        if vencrypt_subtype_priority(selected) > vencrypt_subtype_priority(other) {
            selected
        } else {
            other
        }
    })?;

    match selected {
        VeNCryptSecuritySubtype::Plain => Some(Box::new(VeNCryptPlainSecurityHandshake::new(identity))),
        VeNCryptSecuritySubtype::X509None => {
            Some(Box::new(VeNCryptX509Handshake::none(NoSecurityHandshake)) as VeNCryptSecuritySubtypeHandshake)
        }
        VeNCryptSecuritySubtype::X509Vnc => Some(Box::new(VeNCryptX509Handshake::vnc(VncAuthenticationHandshake::new(
            identity.into(),
        ))) as VeNCryptSecuritySubtypeHandshake),
        VeNCryptSecuritySubtype::X509Plain => Some(Box::new(VeNCryptX509Handshake::plain(
            VeNCryptPlainSecurityHandshake::new(identity),
        )) as VeNCryptSecuritySubtypeHandshake),
        VeNCryptSecuritySubtype::Vnc => Some(Box::new(VncAuthenticationHandshake::new(identity.into()))),
        VeNCryptSecuritySubtype::None => Some(Box::new(NoSecurityHandshake)),
        VeNCryptSecuritySubtype::TlsNone | VeNCryptSecuritySubtype::TlsVnc | VeNCryptSecuritySubtype::TlsPlain => {
            warn!("Anonymous TLS is no supported");
            None
        }
        VeNCryptSecuritySubtype::TlsSasl | VeNCryptSecuritySubtype::X509Sasl => {
            warn!("SASL subtypes are not supported");
            None
        }
    }
}
