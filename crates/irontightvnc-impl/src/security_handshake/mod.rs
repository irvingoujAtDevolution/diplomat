mod unix_login;

use alloc::boxed::Box;
use alloc::string::String;
use core::any::Any;
use core::mem;

use irontightvnc_pdu::{
    SecuritySubtypeList, SelectCapability, TightSecuritySubtype, TightTunnelCapability, TunnelList,
};
use ironvencrypt_impl::{VeNCryptAuthIdentity, VeNCryptSecurityHandshake};
use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt, ConnectorResult, GenericAuthIdentity, NextFrameInfo, SecurityHandshake,
    Sequence, ServerInitDecoder, State, TransportUpgrade, expect_next_frame,
};
use ironvnc_core::{Decode, Encode, Secret, SecurityType, WriteBuf};
use ironvnc_rfc6143_impl::{NoSecurityHandshake, VncAuthenticationAuthIdentity, VncAuthenticationHandshake};
use tracing::debug;

use crate::initialization::TightServerInitDecoder;
use crate::security_handshake::unix_login::TightUnixLoginSecurityHandshake;

type TightSecuritySubtypeHandshake = Box<dyn SecurityHandshake<TightSecuritySubtype>>;

#[derive(Debug, Default)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct TightAuthIdentity {
    username: String,
    password: Secret<String>,
}

impl TryFrom<&mut GenericAuthIdentity> for TightAuthIdentity {
    type Error = ConnectorError;

    fn try_from(value: &mut GenericAuthIdentity) -> Result<Self, Self::Error> {
        let GenericAuthIdentity { username, password, .. } = value;

        Ok(Self {
            username: username.take().ok_or(ConnectorError::bad_credentials(
                "username is required for Tight authentication",
            ))?,
            password: password.take().ok_or(ConnectorError::bad_credentials(
                "password is required for Tight authentication",
            ))?,
        })
    }
}

impl From<TightAuthIdentity> for VncAuthenticationAuthIdentity {
    fn from(value: TightAuthIdentity) -> Self {
        let TightAuthIdentity { password, .. } = value;

        VncAuthenticationAuthIdentity::new(password.map())
    }
}

impl From<TightAuthIdentity> for VeNCryptAuthIdentity {
    fn from(value: TightAuthIdentity) -> Self {
        let TightAuthIdentity { username, password } = value;

        VeNCryptAuthIdentity::new(username, password)
    }
}

#[derive(Debug, Default)]
enum TightAuthState {
    #[default]
    TunnelList,
    SecuritySubtypeList,
    SecurityHandshake {
        handshake: TightSecuritySubtypeHandshake,
    },
    TransportUpgrade {
        upgrade_type: Option<Box<dyn TransportUpgrade>>,
        handshake: TightSecuritySubtypeHandshake,
    },
    Final,
}

impl State for TightAuthState {
    fn name(&self) -> &'static str {
        match self {
            TightAuthState::TunnelList => "TunnelList",
            TightAuthState::SecuritySubtypeList => "SecuritySubtypeList",
            TightAuthState::SecurityHandshake { .. } => "SecurityHandshake",
            TightAuthState::TransportUpgrade { .. } => "TransportUpgrade",
            TightAuthState::Final => "Final",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, TightAuthState::Final)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for TightAuthState {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        use ironvencrypt_impl::TlsTransportUpgradeType;

        let arbitrary_handshake =
            |u: &mut arbitrary::Unstructured<'a>| -> arbitrary::Result<TightSecuritySubtypeHandshake> {
                match u.choose_index(4)? {
                    0 => Ok(Box::new(TightNoSecurityHandshake::new())),
                    1 => Ok(Box::new(TightVncAuthenticationHandshake::new(
                        VncAuthenticationHandshake::arbitrary(u)?,
                    ))),
                    2 => Ok(Box::new(TightVeNCryptSecurityHandshake::new(
                        VeNCryptSecurityHandshake::arbitrary(u)?,
                    ))),
                    3 => Ok(Box::new(TightUnixLoginSecurityHandshake::arbitrary(u)?)),
                    _ => unreachable!(),
                }
            };

        Ok(match u.choose_index(5)? {
            0 => TightAuthState::TunnelList,
            1 => TightAuthState::SecuritySubtypeList,
            2 => TightAuthState::SecurityHandshake {
                handshake: arbitrary_handshake(u)?,
            },
            3 => TightAuthState::TransportUpgrade {
                upgrade_type: Some(Box::new(TlsTransportUpgradeType)),
                handshake: arbitrary_handshake(u)?,
            },
            4 => TightAuthState::Final,
            _ => unreachable!(),
        })
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct TightSecurityHandshake {
    auth_identity: TightAuthIdentity,
    state: TightAuthState,
}

impl TightSecurityHandshake {
    pub fn new(auth_identity: TightAuthIdentity) -> Self {
        Self {
            auth_identity,
            state: TightAuthState::default(),
        }
    }
}

impl Sequence for TightSecurityHandshake {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        let (next_state, written) = match mem::take(&mut self.state) {
            TightAuthState::TunnelList => {
                // The server starts by sending a list of supported tunnels, in order of preference.
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#723tight-security-type
                let tunnels = TunnelList::decode(input).map_err(ConnectorError::payload)?.tunnels;
                debug!(?tunnels, "Server offered tunnel capabilities");

                let mut written = 0;

                // If number-of-tunnels is non-zero, the client has to request a tunnel from the list with a tunneling method request.
                // If number-of-tunnels is zero, the client must make no such request.
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#723tight-security-type
                if !tunnels.is_empty() {
                    let selected_tunnel = select_tunnel(&tunnels).ok_or(ConnectorError::general(
                        "server did not send any supported tunnel capability",
                    ))?;

                    debug!(%selected_tunnel, "Selected tunnel");

                    written = SelectCapability {
                        code: selected_tunnel.code(),
                    }
                    .encode_buf(output)
                    .map_err(ConnectorError::payload)?;
                }

                let next_state = TightAuthState::SecuritySubtypeList;

                (next_state, written)
            }
            TightAuthState::SecuritySubtypeList => {
                // The server sends the list of supported authentication types, in order of preference.
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#723tight-security-type
                let security_subtypes = SecuritySubtypeList::decode(input)
                    .map_err(ConnectorError::payload)?
                    .security_subtypes;
                debug!(?security_subtypes, "Server offered security subtypes");

                let mut written = 0;

                // If number-of-auth-types is non-zero, the client has to request an authentication type from the list
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#723tight-security-type
                let next_state = if !security_subtypes.is_empty() {
                    let handshake = select_security_subtype(&security_subtypes, mem::take(&mut self.auth_identity))
                        .ok_or(ConnectorError::general(
                            "server did not send any supported security subtype",
                        ))?;

                    let security_subtype = handshake.security_type();
                    debug!(?security_subtype, "Selected security subtype");

                    written = SelectCapability {
                        code: security_subtype.code(),
                    }
                    .encode_buf(output)
                    .map_err(ConnectorError::payload)?;

                    if security_subtype == TightSecuritySubtype::NONE {
                        TightAuthState::Final
                    } else {
                        TightAuthState::SecurityHandshake { handshake }
                    }
                } else {
                    // If number-of-auth-types is zero, the protocol the proceeds directly at security type None.
                    // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#723tight-security-type
                    TightAuthState::Final
                };

                (next_state, written)
            }
            TightAuthState::SecurityHandshake { mut handshake } => {
                let written = handshake.step(input, output)?;

                let next_state = if let Some(upgrade_type) = handshake.transport_upgrade_type() {
                    TightAuthState::TransportUpgrade {
                        upgrade_type: Some(upgrade_type),
                        handshake,
                    }
                } else if handshake.state().is_terminal() {
                    TightAuthState::Final
                } else {
                    TightAuthState::SecurityHandshake { handshake }
                };

                (next_state, written)
            }
            TightAuthState::TransportUpgrade { .. } => {
                return Err(ConnectorError::general(
                    "Tight authentication failed: transport hasn't been updated",
                ));
            }
            TightAuthState::Final => return Err(ConnectorError::general("Tight authentication has finished")),
        };

        self.state = next_state;

        Ok(written)
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match &self.state {
            TightAuthState::TunnelList => Some(expect_next_frame!(TunnelList)),
            TightAuthState::SecuritySubtypeList => Some(expect_next_frame!(SecuritySubtypeList)),
            TightAuthState::SecurityHandshake { handshake } => handshake.next_frame_info(),
            TightAuthState::TransportUpgrade { .. } => None,
            TightAuthState::Final => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake<SecurityType> for TightSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::TIGHT
    }

    fn transport_upgrade_type(&mut self) -> Option<Box<dyn TransportUpgrade>> {
        if let TightAuthState::TransportUpgrade { upgrade_type, .. } = &mut self.state {
            upgrade_type.take()
        } else {
            None
        }
    }

    fn mark_transport_as_upgraded(&mut self) {
        debug_assert!(
            matches!(self.state, TightAuthState::TransportUpgrade { .. }),
            "TightSecurityHandshake is not in TransportUpgrade state"
        );

        let state = mem::take(&mut self.state);
        self.state = if let TightAuthState::TransportUpgrade { mut handshake, .. } = state {
            handshake.mark_transport_as_upgraded();
            TightAuthState::SecurityHandshake { handshake }
        } else {
            state
        }
    }

    fn server_init_decoder(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(TightServerInitDecoder)
    }
}

#[derive(Debug)]
struct TightNoSecurityHandshake(NoSecurityHandshake);

impl TightNoSecurityHandshake {
    fn new() -> Self {
        Self(NoSecurityHandshake)
    }
}

impl Sequence for TightNoSecurityHandshake {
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

impl SecurityHandshake<TightSecuritySubtype> for TightNoSecurityHandshake {
    fn security_type(&self) -> TightSecuritySubtype {
        TightSecuritySubtype::NONE
    }

    fn server_init_decoder(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(TightServerInitDecoder)
    }
}

#[derive(Debug)]
struct TightVncAuthenticationHandshake(VncAuthenticationHandshake);

impl TightVncAuthenticationHandshake {
    fn new(handshake: VncAuthenticationHandshake) -> Self {
        Self(handshake)
    }
}

impl Sequence for TightVncAuthenticationHandshake {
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

impl SecurityHandshake<TightSecuritySubtype> for TightVncAuthenticationHandshake {
    fn security_type(&self) -> TightSecuritySubtype {
        TightSecuritySubtype::VNC_AUTHENTICATION
    }

    fn server_init_decoder(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(TightServerInitDecoder)
    }
}

#[derive(Debug)]
struct TightVeNCryptSecurityHandshake(VeNCryptSecurityHandshake);

impl TightVeNCryptSecurityHandshake {
    fn new(handshake: VeNCryptSecurityHandshake) -> Self {
        Self(handshake)
    }
}

impl Sequence for TightVeNCryptSecurityHandshake {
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

impl SecurityHandshake<TightSecuritySubtype> for TightVeNCryptSecurityHandshake {
    fn security_type(&self) -> TightSecuritySubtype {
        TightSecuritySubtype::VENCRYPT
    }

    fn transport_upgrade_type(&mut self) -> Option<Box<dyn TransportUpgrade>> {
        self.0.transport_upgrade_type()
    }

    fn mark_transport_as_upgraded(&mut self) {
        self.0.mark_transport_as_upgraded()
    }

    fn server_init_decoder(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(TightServerInitDecoder)
    }
}

fn select_tunnel(tunnels: &[TightTunnelCapability]) -> Option<TightTunnelCapability> {
    tunnels.iter().next().copied()
}

fn select_security_subtype(
    security_subtypes: &[TightSecuritySubtype],
    identity: TightAuthIdentity,
) -> Option<TightSecuritySubtypeHandshake> {
    // Since the server sends security subtypes in order of preference, we should select the first supported one.
    for subtype in security_subtypes {
        match *subtype {
            TightSecuritySubtype::NONE => return Some(Box::new(TightNoSecurityHandshake::new())),
            TightSecuritySubtype::VNC_AUTHENTICATION => {
                return Some(Box::new(TightVncAuthenticationHandshake::new(
                    VncAuthenticationHandshake::new(identity.into()),
                )));
            }
            TightSecuritySubtype::VENCRYPT => {
                return Some(Box::new(TightVeNCryptSecurityHandshake::new(
                    VeNCryptSecurityHandshake::new(identity.into()),
                )));
            }
            TightSecuritySubtype::UNIX_LOGIN_AUTHENTICATION => {
                return Some(Box::new(TightUnixLoginSecurityHandshake::new(identity)));
            }
            _ => (),
        };
    }

    None
}
