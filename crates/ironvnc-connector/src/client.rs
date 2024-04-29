use alloc::boxed::Box;
use alloc::fmt::Debug;
use alloc::string::String;
use alloc::vec::Vec;

use ironvnc_core::{Decode as _, Encode as _, IntoOwned as _, Secret, SecurityType, WriteBuf};
use ironvnc_rfc6143_pdu::handshake::{
    ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37, SecurityResultV33, SecurityResultV38,
};
use ironvnc_rfc6143_pdu::initialisation::{ClientInit, OwnedServerInit, ServerInit};
use tap::prelude::*;

use crate::security_handshake::{
    AskToControlSecurityHandshake, AskToObserveSecurityHandshake, AuthenticatedData, DhSecurityHandshake,
    MsLogon2SecurityHandshake, NoSecurityHandshake, RsaAesNeSecurityHandshake, RsaAesSecurityHandshake,
    SecurityHandshake, TransportUpgradeType, UltraSecurityHandshake, VeNCryptSecurityHandshake,
    VncAuthenticationHandshake, VncRand,
};
use crate::{Error, NextFrameInfo, Sequence, State};

#[derive(Default, Debug)]
pub enum ClientConnectorState {
    #[default]
    Failed,

    ExchangeVersion,
    ExchangeSecurity {
        version: ProtocolVersion,
    },
    SecurityHandshake {
        version: ProtocolVersion,
        handshake: Box<dyn SecurityHandshake<SecurityType>>,
    },
    TransportUpgrade {
        version: ProtocolVersion,
        security: SecurityType,
        upgrade_type: TransportUpgradeType,
        handshake: Box<dyn SecurityHandshake<SecurityType>>,
    },
    WaitForSecurityResult {
        version: ProtocolVersion,
        security: SecurityType,
        authenticated_data: Option<AuthenticatedData>,
    },
    WaitForServerInit {
        version: ProtocolVersion,
        security: SecurityType,
        authenticated_data: Option<AuthenticatedData>,
    },
    Connected {
        version: ProtocolVersion,
        security: SecurityType,
        server_init: OwnedServerInit,
        authenticated_data: Option<AuthenticatedData>,
    },
}

impl ClientConnectorState {
    pub fn is_exchange_version(&self) -> bool {
        matches!(self, Self::ExchangeVersion)
    }

    pub fn is_exchange_security(&self) -> bool {
        matches!(self, Self::ExchangeSecurity { .. })
    }

    pub fn is_security_handshake(&self) -> bool {
        matches!(self, Self::SecurityHandshake { .. })
    }

    pub fn is_wait_for_security_result(&self) -> bool {
        matches!(self, Self::WaitForSecurityResult { .. })
    }

    pub fn is_wait_for_server_init(&self) -> bool {
        matches!(self, Self::WaitForServerInit { .. })
    }

    pub fn is_connected(&self) -> bool {
        matches!(self, Self::Connected { .. })
    }
}

impl State for ClientConnectorState {
    fn name(&self) -> &'static str {
        match self {
            Self::Failed => "Failed",
            Self::ExchangeVersion => "ExchangeVersion",
            Self::ExchangeSecurity { .. } => "ExchangeSecurity",
            Self::SecurityHandshake { .. } => "SecurityHandshake",
            Self::TransportUpgrade { .. } => "TransportUpgrade",
            Self::WaitForSecurityResult { .. } => "WaitForSecurityResult",
            Self::WaitForServerInit { .. } => "WaitForServerInit",
            Self::Connected { .. } => "Connected",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, Self::Connected { .. })
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[cfg(feature = "arbitrary")]
impl<'arbitrary> arbitrary::Arbitrary<'arbitrary> for ClientConnectorState {
    fn arbitrary(u: &mut arbitrary::Unstructured<'arbitrary>) -> arbitrary::Result<Self> {
        let state = match u.int_in_range(0..=6)? {
            0 => ClientConnectorState::Failed,
            1 => ClientConnectorState::ExchangeVersion,
            2 => ClientConnectorState::ExchangeSecurity {
                version: arbitrary::Arbitrary::arbitrary(u)?,
            },
            3 => ClientConnectorState::SecurityHandshake {
                version: arbitrary::Arbitrary::arbitrary(u)?,
                handshake: arbitrary::Arbitrary::arbitrary(u)?,
            },
            4 => ClientConnectorState::WaitForSecurityResult {
                version: arbitrary::Arbitrary::arbitrary(u)?,
                security: arbitrary::Arbitrary::arbitrary(u)?,
                authenticated_data: arbitrary::Arbitrary::arbitrary(u)?,
            },
            5 => ClientConnectorState::WaitForServerInit {
                version: arbitrary::Arbitrary::arbitrary(u)?,
                security: arbitrary::Arbitrary::arbitrary(u)?,
                authenticated_data: arbitrary::Arbitrary::arbitrary(u)?,
            },
            6 => ClientConnectorState::Connected {
                version: arbitrary::Arbitrary::arbitrary(u)?,
                security: arbitrary::Arbitrary::arbitrary(u)?,
                authenticated_data: arbitrary::Arbitrary::arbitrary(u)?,
                server_init: ServerInit::arbitrary(u)?.into_owned(), // <- this can’t be automatically derived
            },
            _ => unreachable!(),
        };

        Ok(state)
    }
}

#[derive(Default)]
pub struct GenericAuthIdentity {
    pub password: Option<Secret<String>>,
    pub username: Option<String>,
    pub rand: Option<Box<dyn VncRand>>,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for GenericAuthIdentity {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        Ok(Self {
            password: arbitrary::Arbitrary::arbitrary(u)?,
            username: arbitrary::Arbitrary::arbitrary(u)?,
            rand: None,
        })
    }
}

impl GenericAuthIdentity {
    pub fn new(username: Option<String>, password: Option<Secret<String>>, rand: Option<Box<dyn VncRand>>) -> Self {
        Self {
            username,
            password,
            rand,
        }
    }
}

impl Debug for GenericAuthIdentity {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("GenericAuthIdentity")
            .field("password", &self.password)
            .field("username", &self.username)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ClientConnector {
    pub state: ClientConnectorState,
    pub security_selector: Box<dyn SecuritySelector>,
    pub auth_identity: GenericAuthIdentity,
}

impl ClientConnector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_auth_identity(auth_identity: GenericAuthIdentity) -> Self {
        Self {
            state: ClientConnectorState::ExchangeVersion,
            security_selector: Box::new(DefaultSecuritySelector),
            auth_identity,
        }
    }

    pub fn with_security_selector<T>(mut self, selector: T) -> Self
    where
        T: SecuritySelector + 'static,
    {
        self.security_selector = Box::new(selector);
        self
    }

    pub fn version(&self) -> Option<ProtocolVersion> {
        match self.state {
            ClientConnectorState::Failed => None,
            ClientConnectorState::ExchangeVersion => None,
            ClientConnectorState::ExchangeSecurity { version } => Some(version),
            ClientConnectorState::SecurityHandshake { version, .. } => Some(version),
            ClientConnectorState::TransportUpgrade { version, .. } => Some(version),
            ClientConnectorState::WaitForSecurityResult { version, .. } => Some(version),
            ClientConnectorState::WaitForServerInit { version, .. } => Some(version),
            ClientConnectorState::Connected { version, .. } => Some(version),
        }
    }

    pub fn security_type(&self) -> Option<SecurityType> {
        match self.state {
            ClientConnectorState::Failed => None,
            ClientConnectorState::ExchangeVersion => None,
            ClientConnectorState::ExchangeSecurity { .. } => None,
            ClientConnectorState::SecurityHandshake { ref handshake, .. } => Some(handshake.security_type()),
            ClientConnectorState::TransportUpgrade { security, .. } => Some(security),
            ClientConnectorState::WaitForSecurityResult { security, .. } => Some(security),
            ClientConnectorState::WaitForServerInit { security, .. } => Some(security),
            ClientConnectorState::Connected { security, .. } => Some(security),
        }
    }

    pub fn server_init(&self) -> Option<&OwnedServerInit> {
        if let ClientConnectorState::Connected { server_init, .. } = &self.state {
            Some(server_init)
        } else {
            None
        }
    }

    pub fn transport_upgrade_type(&mut self) -> Option<&mut TransportUpgradeType> {
        if let ClientConnectorState::TransportUpgrade { upgrade_type, .. } = &mut self.state {
            Some(upgrade_type)
        } else {
            None
        }
    }

    pub fn mark_transport_as_upgraded(&mut self) {
        debug_assert!(
            matches!(self.state, ClientConnectorState::TransportUpgrade { .. }),
            "ClientConnect is not in TransportUpgrade state"
        );

        let next_state = match core::mem::take(&mut self.state) {
            ClientConnectorState::TransportUpgrade {
                upgrade_type,
                version,
                security,
                mut handshake,
            } => match upgrade_type {
                TransportUpgradeType::TLS => {
                    handshake.mark_transport_as_upgraded();
                    ClientConnectorState::SecurityHandshake { version, handshake }
                }
                TransportUpgradeType::RA2(_) => ClientConnectorState::WaitForSecurityResult {
                    version,
                    security,
                    authenticated_data: None,
                },
            },
            other => other,
        };

        self.state = next_state;
    }

    pub fn step_no_input(&mut self, out: &mut WriteBuf) -> Result<usize, Error> {
        self.step(&[], out)
    }
}

impl Default for ClientConnector {
    fn default() -> Self {
        Self {
            state: ClientConnectorState::ExchangeVersion,
            security_selector: Box::new(DefaultSecuritySelector),
            auth_identity: Default::default(),
        }
    }
}

impl Sequence for ClientConnector {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> Result<usize, Error> {
        let (written, next_state) = match core::mem::take(&mut self.state) {
            ClientConnectorState::Failed => return Err(Error::new("connector in failed state")),

            ClientConnectorState::ExchangeVersion => {
                //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.1
                //# Handshaking begins by the server sending the client a ProtocolVersion
                //# message.  This lets the client know which is the highest RFB protocol
                //# version number supported by the server.
                let server_version = ProtocolVersion::decode(input)?;

                debug!(%server_version, "Received");

                let selected_version = match server_version {
                    //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.1
                    //# A client should never request a protocol version higher
                    //# than that offered by the server. It is intended that both clients
                    //# and servers may provide some level of backwards compatibility by this
                    //# mechanism.

                    //= https://www.rfc-editor.org/rfc/rfc6143#section-6
                    //= type=implication
                    //# Under no circumstances should an
                    //# implementation use a protocol version number other than one defined
                    //# in this document.
                    ProtocolVersion::V3_3 | ProtocolVersion::V3_7 | ProtocolVersion::V3_8 | ProtocolVersion::V_ARD => {
                        server_version
                    }

                    // If server is RealVNC(protocol version 005.000), we have to respond with 003.008 as otherwise it disconnects
                    ProtocolVersion::V_REALVNC => ProtocolVersion::V3_8,

                    //= https://www.rfc-editor.org/rfc/rfc6143#section-6
                    //= type=implication
                    //# Over the years, different implementations of RFB
                    //# have attempted to use different version numbers to add undocumented
                    //# extensions, with the result being that to interoperate, any unknown
                    //# 3.x version must be treated as 3.3, so it is not possible to add a
                    //# 3.9 or higher version in a backward-compatible fashion.

                    //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.1
                    //# Other version numbers are reported by some servers and clients,
                    //# but should be interpreted as 3.3 since they do not implement the
                    //# different handshake in 3.7 or 3.8.
                    _other => ProtocolVersion::V3_3,
                };

                debug!(%selected_version, "Send");

                //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.1
                //# The client then replies with
                //# a similar message giving the version number of the protocol that
                //# should actually be used (which may be different to that quoted by the
                //# server).
                let written = selected_version.encode_buf(output)?;

                (
                    written,
                    ClientConnectorState::ExchangeSecurity {
                        version: selected_version,
                    },
                )
            }
            ClientConnectorState::ExchangeSecurity { version } => {
                //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.2
                //# Once the protocol version has been decided, the server and client
                //# must agree on the type of security to be used on the connection.

                let security_types = decode_security_types(input, version)?;

                let Some(handshake) =
                    self.security_selector
                        .select_security(&security_types, version, &mut self.auth_identity)
                else {
                    return Err(Error::new("server did not send any supported security type"));
                };

                let security_type = handshake.security_type();

                debug!(%security_type, "Selected security type");

                let written = encode_selected_security_type(output, security_type, version)?;

                let next_state = if security_type == SecurityType::NONE {
                    ClientConnectorState::WaitForSecurityResult {
                        version,
                        security: security_type,
                        authenticated_data: None,
                    }
                } else {
                    ClientConnectorState::SecurityHandshake { version, handshake }
                };

                (written, next_state)
            }
            ClientConnectorState::SecurityHandshake { version, mut handshake } => {
                let written = handshake.step(input, output)?;

                let security = handshake.security_type();
                let next_state = if let Some(upgrade_type) = handshake.transport_upgrade_type() {
                    ClientConnectorState::TransportUpgrade {
                        version,
                        security,
                        upgrade_type,
                        handshake,
                    }
                } else if handshake.state().is_terminal() {
                    ClientConnectorState::WaitForSecurityResult {
                        version,
                        security,
                        authenticated_data: handshake.authenticated_data(),
                    }
                } else {
                    ClientConnectorState::SecurityHandshake { version, handshake }
                };

                (written, next_state)
            }
            ClientConnectorState::TransportUpgrade { .. } => {
                return Err(Error::new("Authentication failed: transport hasn't been upgraded"))
            }
            ClientConnectorState::WaitForSecurityResult {
                version,
                security,
                authenticated_data,
            } => {
                let mut encode_client_init = || -> Result<usize, Error> {
                    ClientInit { shared_flag: true }
                        .tap(|message| debug!(?message, "Send"))
                        .encode_buf(output)
                        .map_err(Error::from)
                };

                if version >= ProtocolVersion::V3_8 {
                    match SecurityResultV38::decode(input)?.tap(|message| debug!(?message, "Received")) {
                        SecurityResultV38::Ok => (
                            encode_client_init()?,
                            ClientConnectorState::WaitForServerInit {
                                version,
                                security,
                                authenticated_data,
                            },
                        ),
                        SecurityResultV38::Failed { reason } => {
                            return Err(Error::new("security handshake failed").with_reason(reason))
                        }
                        SecurityResultV38::FailedTooManyAttempts { reason } => {
                            return Err(Error::new("security handshake failed because of too many attempts")
                                .with_reason(reason))
                        }
                    }
                } else {
                    match SecurityResultV33::decode(input)?.tap(|message| debug!(?message, "Received")) {
                        SecurityResultV33::Ok => (
                            encode_client_init()?,
                            ClientConnectorState::WaitForServerInit {
                                version,
                                security,
                                authenticated_data,
                            },
                        ),
                        SecurityResultV33::Failed => {
                            return Err(Error::new("security handshake failed"));
                        }
                        SecurityResultV33::FailedTooManyAttempts => {
                            return Err(Error::new("security handshake failed because of too many attempts"));
                        }
                    }
                }
            }
            ClientConnectorState::WaitForServerInit {
                version,
                security,
                authenticated_data,
            } => {
                let server_init = ServerInit::decode(input)?.into_owned();

                debug!(message = ?server_init, "Received");

                // Check that the color shifts are not too big for the advertised number of bits per pixel.
                // It doesn’t make sense to shift more bits than a single pixel can hold.
                // Rationale: it would eliminate the color component completely.
                // This is something we would like to know about, but not bad enough for a fatal error.
                if server_init.pixel_format.red_shift >= server_init.pixel_format.bits_per_pixel.as_u8() {
                    warn!(
                        "server advertised red shift ({}) >= BPP ({})",
                        server_init.pixel_format.red_shift,
                        server_init.pixel_format.bits_per_pixel.as_u8(),
                    );
                }
                if server_init.pixel_format.green_shift >= server_init.pixel_format.bits_per_pixel.as_u8() {
                    warn!(
                        "server advertised green shift ({}) >= BPP ({})",
                        server_init.pixel_format.red_shift,
                        server_init.pixel_format.bits_per_pixel.as_u8(),
                    );
                }
                if server_init.pixel_format.blue_shift >= server_init.pixel_format.bits_per_pixel.as_u8() {
                    warn!(
                        "server advertised blue shift ({}) >= BPP ({})",
                        server_init.pixel_format.red_shift,
                        server_init.pixel_format.bits_per_pixel.as_u8(),
                    );
                }

                (
                    0,
                    ClientConnectorState::Connected {
                        version,
                        security,
                        server_init,
                        authenticated_data,
                    },
                )
            }
            ClientConnectorState::Connected { .. } => return Err(Error::new("already connected")),
        };

        self.state = next_state;

        Ok(written)
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match self.state {
            ClientConnectorState::Failed => None,
            ClientConnectorState::ExchangeVersion => Some(expect_next_frame!(ProtocolVersion)),
            ClientConnectorState::ExchangeSecurity { version, .. } => {
                if version >= ProtocolVersion::V3_7 {
                    Some(expect_next_frame!(SecurityListV37))
                } else {
                    Some(expect_next_frame!(SecurityChoiceV33))
                }
            }
            ClientConnectorState::SecurityHandshake { ref handshake, .. } => handshake.next_frame_info(),
            ClientConnectorState::TransportUpgrade { .. } => None,
            ClientConnectorState::WaitForSecurityResult { version, .. } => {
                if version >= ProtocolVersion::V3_8 {
                    Some(expect_next_frame!(SecurityResultV38))
                } else {
                    Some(expect_next_frame!(SecurityResultV33))
                }
            }
            ClientConnectorState::WaitForServerInit { .. } => Some(expect_next_frame!(ServerInit)),
            ClientConnectorState::Connected { .. } => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

pub trait SecuritySelector: Send + Sync + Debug {
    fn select_security(
        &self,
        types: &[SecurityType],
        version: ProtocolVersion,
        auth_identity: &mut GenericAuthIdentity,
    ) -> Option<Box<dyn SecurityHandshake<SecurityType>>>;

    fn boxed_clone(&self) -> Box<dyn SecuritySelector>;
}

impl Clone for Box<dyn SecuritySelector> {
    fn clone(&self) -> Self {
        self.boxed_clone()
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for Box<dyn SecuritySelector> {
    fn arbitrary(_: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        Ok(Box::new(DefaultSecuritySelector))
    }
}

#[derive(Copy, Clone, Debug)]
pub struct DefaultSecuritySelector;

impl SecuritySelector for DefaultSecuritySelector {
    fn select_security(
        &self,
        types: &[SecurityType],
        version: ProtocolVersion,
        auth_identity: &mut GenericAuthIdentity,
    ) -> Option<Box<dyn SecurityHandshake<SecurityType>>> {
        // QUESTION: Why shouldn't  we return an Result?
        if types.contains(&SecurityType::VENCRYPT) {
            Some(Box::new(VeNCryptSecurityHandshake::new(auth_identity.try_into().ok()?)))
        } else if types.contains(&SecurityType::RSA_AES) {
            Some(Box::new(
                RsaAesSecurityHandshake::new(auth_identity.try_into().ok()?).ok()?,
            ))
        } else if types.contains(&SecurityType::RSA_AES_UNENCRYPTED) {
            Some(Box::new(
                RsaAesNeSecurityHandshake::new(auth_identity.try_into().ok()?).ok()?,
            ))
        } else if types.contains(&SecurityType::MSLOGONII_AUTHENTICATION) {
            Some(Box::new(MsLogon2SecurityHandshake::new(auth_identity.try_into().ok()?)))
        } else if types.contains(&SecurityType::DIFFIE_HELLMAN_AUTHENTICATION) && auth_identity.username.is_some() {
            Some(Box::new(DhSecurityHandshake::new(auth_identity.try_into().ok()?)))
        } else if types.contains(&SecurityType::ARD_ASK_TO_OBSERVE) && auth_identity.username.is_some() {
            Some(Box::new(AskToObserveSecurityHandshake::new(
                auth_identity.try_into().ok()?,
            )))
        } else if types.contains(&SecurityType::ARD_ASK_TO_CONTROL) && auth_identity.username.is_some() {
            Some(Box::new(AskToControlSecurityHandshake::new(
                auth_identity.try_into().ok()?,
            )))
        } else if types.contains(&SecurityType::ULTRA) {
            Some(Box::new(UltraSecurityHandshake::new(
                auth_identity.try_into().ok()?,
                self.boxed_clone(),
                version,
            )))
        } else if types.contains(&SecurityType::VNC_AUTHENTICATION) && auth_identity.password.is_some() {
            Some(Box::new(VncAuthenticationHandshake::new(
                auth_identity.try_into().ok()?,
            )))
        } else if types.contains(&SecurityType::NONE) {
            Some(Box::new(NoSecurityHandshake))
        } else {
            None
        }
    }

    fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
        Box::new(Self)
    }
}

pub fn decode_security_types(input: &[u8], version: ProtocolVersion) -> Result<Vec<SecurityType>, Error> {
    let security_types = if version >= ProtocolVersion::V3_7 {
        match SecurityListV37::decode(input)?.tap(|message| debug!(?message, "Received")) {
            SecurityListV37::Success { security_types } => security_types,
            SecurityListV37::Failure { reason } => {
                return Err(Error::new("connection failed").with_reason(reason));
            }
        }
    } else {
        match SecurityChoiceV33::decode(input)?.tap(|message| debug!(?message, "Received")) {
            SecurityChoiceV33::Success { security_type } => alloc::vec![security_type],
            SecurityChoiceV33::Failure { reason } => {
                return Err(Error::new("connection failed").with_reason(reason));
            }
        }
    };

    Ok(security_types)
}

pub fn encode_selected_security_type(
    output: &mut WriteBuf,
    security_type: SecurityType,
    version: ProtocolVersion,
) -> Result<usize, Error> {
    let written = if version >= ProtocolVersion::V3_7 {
        //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.2
        //# If the server listed at least one valid security type supported by
        //# the client, the client sends back a single byte indicating which
        //# security type is to be used on the connection
        SecurityChoiceV37 { security_type }
            .tap(|message| debug!(?message, "Send"))
            .encode_buf(output)?
    } else {
        0
    };

    Ok(written)
}
