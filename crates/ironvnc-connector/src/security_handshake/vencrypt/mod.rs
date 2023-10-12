mod plain;

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::any::Any;
use core::fmt::Debug;

use ironvencrypt_pdu::*;
use ironvnc_pdu::handshake::SecurityType;
use ironvnc_pdu::{PduDecode, PduEncode};

use crate::client::GenericAuthIdentity;
use crate::secret::Secret;
use crate::security_handshake::vencrypt::plain::VeNCryptPlainSecurityHandshake;
use crate::security_handshake::{
    NoSecurityHandshake, SecurityHandshake, VncAuthenticationAuthIdentity, VncAuthenticationHandshake,
};
use crate::{Error, NextFrameInfo, Sequence, State};

const VENCRYPT_SUPPORTED_MAJOR_VERSION: u8 = 0;
const VENCRYPT_SUPPORTED_MINOR_VERSION: u8 = 2;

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
    },
    SecurityHandshake {
        handshake: Box<dyn VeNCryptSubtypeSecurityHandshake>,
    },
    SecuritySubtypeList,
    Final,
}

impl State for VeNCryptAuthState {
    fn name(&self) -> &'static str {
        match &self {
            VeNCryptAuthState::VersionExchange => "VersionExchange",
            VeNCryptAuthState::Ack { .. } => "Acknowledge",
            VeNCryptAuthState::SecuritySubtypeList => "SecuritySubtypeList",
            VeNCryptAuthState::SecurityHandshake { .. } => "SecurityHandshake",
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
        let (written, next_state) = match core::mem::take(&mut self.state) {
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
                let state = VeNCryptAuthState::Ack {
                    next_state: Box::new(VeNCryptAuthState::SecuritySubtypeList),
                };

                (version.frame_length(), state)
            }
            VeNCryptAuthState::Ack { next_state } => {
                let ack = VeNCryptAcknowledgment::decode(input)?;

                debug!(?ack, "Received");
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // Non-zero value means failure and connection will be closed. Zero value means success.
                if ack.ack != 0 {
                    return Err(Error::new("VeNCrypt acknowledgment is not zero"));
                }

                (0, *next_state)
            }
            VeNCryptAuthState::SecuritySubtypeList => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt
                // Then server sends list of supported VeNCrypt subtypes.
                let subtypes = VeNCryptSecuritySubtypeList::decode(input)?;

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

                let next_state = if handshake.state().is_terminal() {
                    VeNCryptAuthState::Final
                } else {
                    VeNCryptAuthState::SecurityHandshake { handshake }
                };

                (written, next_state)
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
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake for VeNCryptSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::VENCRYPT
    }
}

trait VeNCryptSubtypeSecurityHandshake: Sequence + Debug {
    fn security_type(&self) -> VeNCryptSecuritySubtype;
}

impl VeNCryptSubtypeSecurityHandshake for VncAuthenticationHandshake {
    fn security_type(&self) -> VeNCryptSecuritySubtype {
        VeNCryptSecuritySubtype::Vnc
    }
}

impl VeNCryptSubtypeSecurityHandshake for NoSecurityHandshake {
    fn security_type(&self) -> VeNCryptSecuritySubtype {
        VeNCryptSecuritySubtype::None
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for Box<dyn VeNCryptSubtypeSecurityHandshake> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(3)? {
            0 => Ok(Box::new(NoSecurityHandshake)),
            1 => Ok(Box::new(VncAuthenticationHandshake::arbitrary(u)?)),
            2 => Ok(Box::new(VeNCryptPlainSecurityHandshake::arbitrary(u)?)),
            _ => unreachable!(),
        }
    }
}

#[allow(clippy::if_same_then_else)]
fn vencrypt_security_select(
    types: &[VeNCryptSecuritySubtype],
    identity: VeNCryptAuthIdentity,
) -> Option<Box<dyn VeNCryptSubtypeSecurityHandshake>> {
    if types.contains(&VeNCryptSecuritySubtype::X509Sasl) {
        None
    } else if types.contains(&VeNCryptSecuritySubtype::TlsSasl) {
        None
    } else if types.contains(&VeNCryptSecuritySubtype::X509Plain) {
        todo!()
    } else if types.contains(&VeNCryptSecuritySubtype::X509Vnc) {
        todo!()
    } else if types.contains(&VeNCryptSecuritySubtype::X509None) {
        todo!()
    } else if types.contains(&VeNCryptSecuritySubtype::TlsPlain) {
        todo!()
    } else if types.contains(&VeNCryptSecuritySubtype::TlsVnc) {
        todo!()
    } else if types.contains(&VeNCryptSecuritySubtype::TlsNone) {
        todo!()
    } else if types.contains(&VeNCryptSecuritySubtype::TlsPlain) {
        todo!()
    } else if types.contains(&VeNCryptSecuritySubtype::Plain) {
        Some(Box::new(VeNCryptPlainSecurityHandshake::new(identity)))
    } else if types.contains(&VeNCryptSecuritySubtype::Vnc) {
        Some(Box::new(VncAuthenticationHandshake::new(identity.into())))
    } else if types.contains(&VeNCryptSecuritySubtype::None) {
        Some(Box::new(NoSecurityHandshake))
    } else {
        None
    }
}
