use alloc::boxed::Box;

use bytes::{Bytes, BytesMut};
use ironvnc_proto::handshake::{
    ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37, SecurityResultV33, SecurityResultV38,
    SecurityType,
};
use ironvnc_proto::Message;
use tap::prelude::*;

use crate::{Error, NextFrameInfo, SessionResultExt as _, State, StateMachine};

#[derive(Debug, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum ClientConnectorState {
    ExchangeVersion,
    ExchangeSecurity {
        version: ProtocolVersion,
    },
    SecurityHandshake {
        version: ProtocolVersion,
        security: SecurityType,
        handshake: Box<dyn SecurityHandshake>,
    },
    WaitForSecurityResult {
        version: ProtocolVersion,
        security: SecurityType,
    },
    WaitForServerInit {
        version: ProtocolVersion,
        security: SecurityType,
    },
    Connected {
        version: ProtocolVersion,
        security: SecurityType,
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
            Self::ExchangeVersion => "ExchangeVersion",
            Self::ExchangeSecurity { .. } => "ExchangeSecurity",
            Self::SecurityHandshake { .. } => "SecurityHandshake",
            Self::WaitForSecurityResult { .. } => "WaitForSecurityResult",
            Self::WaitForServerInit { .. } => "WaitForServerInit",
            Self::Connected { .. } => "Connected",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, Self::Connected { .. })
    }

    fn boxed_clone(&self) -> Box<dyn State> {
        Box::new(self.clone())
    }
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ClientConnector {
    pub state: ClientConnectorState,
    pub security_selector: Box<dyn SecuritySelector>,
}

impl ClientConnector {
    pub fn new() -> Self {
        Self::default()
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
            ClientConnectorState::ExchangeVersion => None,
            ClientConnectorState::ExchangeSecurity { version } => Some(version),
            ClientConnectorState::SecurityHandshake { version, .. } => Some(version),
            ClientConnectorState::WaitForSecurityResult { version, .. } => Some(version),
            ClientConnectorState::WaitForServerInit { version, .. } => Some(version),
            ClientConnectorState::Connected { version, .. } => Some(version),
        }
    }

    pub fn security_type(&self) -> Option<SecurityType> {
        match self.state {
            ClientConnectorState::ExchangeVersion => None,
            ClientConnectorState::ExchangeSecurity { .. } => None,
            ClientConnectorState::SecurityHandshake { security, .. } => Some(security),
            ClientConnectorState::WaitForSecurityResult { security, .. } => Some(security),
            ClientConnectorState::WaitForServerInit { security, .. } => Some(security),
            ClientConnectorState::Connected { security, .. } => Some(security),
        }
    }
}

impl Default for ClientConnector {
    fn default() -> Self {
        Self {
            state: ClientConnectorState::ExchangeVersion,
            security_selector: Box::new(DefaultSecuritySelector),
        }
    }
}

impl StateMachine for ClientConnector {
    fn step(&mut self, mut input: Bytes, output: &mut BytesMut) -> Result<(), Error> {
        match self.state {
            ClientConnectorState::ExchangeVersion => {
                //= https://www.rfc-editor.org/rfc/rfc6143.html#section-7.1.1
                //# Handshaking begins by the server sending the client a ProtocolVersion
                //# message.  This lets the client know which is the highest RFB protocol
                //# version number supported by the server.
                let server_version = ProtocolVersion::decode(&mut input)
                    .map_err(Error::from)
                    .with_state(&self.state)?;

                debug!(%server_version, "Received");

                let selected_version = match server_version {
                    //= https://www.rfc-editor.org/rfc/rfc6143.html#section-7.1.1
                    //# A client should never request a protocol version higher
                    //# than that offered by the server. It is intended that both clients
                    //# and servers may provide some level of backwards compatibility by this
                    //# mechanism.

                    //= https://www.rfc-editor.org/rfc/rfc6143.html#section-6
                    //= type=implication
                    //# Under no circumstances should an
                    //# implementation use a protocol version number other than one defined
                    //# in this document.
                    ProtocolVersion::V3_3 | ProtocolVersion::V3_7 | ProtocolVersion::V3_8 => server_version,

                    //= https://www.rfc-editor.org/rfc/rfc6143.html#section-6
                    //= type=implication
                    //# Over the years, different implementations of RFB
                    //# have attempted to use different version numbers to add undocumented
                    //# extensions, with the result being that to interoperate, any unknown
                    //# 3.x version must be treated as 3.3, so it is not possible to add a
                    //# 3.9 or higher version in a backward-compatible fashion.

                    //= https://www.rfc-editor.org/rfc/rfc6143.html#section-7.1.1
                    //# Other version numbers are reported by some servers and clients,
                    //# but should be interpreted as 3.3 since they do not implement the
                    //# different handshake in 3.7 or 3.8.
                    _other => ProtocolVersion::V3_3,
                };

                debug!(%selected_version, "Send");

                //= https://www.rfc-editor.org/rfc/rfc6143.html#section-7.1.1
                //# The client then replies with
                //# a similar message giving the version number of the protocol that
                //# should actually be used (which may be different to that quoted by the
                //# server).
                selected_version
                    .encode(output)
                    .map_err(Error::from)
                    .with_state(&self.state)?;

                self.state = ClientConnectorState::ExchangeSecurity {
                    version: selected_version,
                };
            }
            ClientConnectorState::ExchangeSecurity { version } => {
                //= https://www.rfc-editor.org/rfc/rfc6143.html#section-7.1.2
                //# Once the protocol version has been decided, the server and client
                //# must agree on the type of security to be used on the connection.

                let security_types = if version >= ProtocolVersion::V3_7 {
                    match SecurityListV37::decode(&mut input)
                        .map_err(Error::from)
                        .with_state(&self.state)?
                        .tap(|message| debug!(?message, "Received"))
                    {
                        SecurityListV37::Success { security_types } => security_types,
                        SecurityListV37::Failure { reason } => {
                            return Err(Error::new("connection failed")
                                .with_state(&self.state)
                                .with_reason(reason));
                        }
                    }
                } else {
                    match SecurityChoiceV33::decode(&mut input)
                        .map_err(Error::from)
                        .with_state(&self.state)?
                        .tap(|message| debug!(?message, "Received"))
                    {
                        SecurityChoiceV33::Success { security_type } => alloc::vec![security_type],
                        SecurityChoiceV33::Failure { reason } => {
                            return Err(Error::new("connection failed")
                                .with_state(&self.state)
                                .with_reason(reason));
                        }
                    }
                };

                let Some((security_type, security_handshake)) = self.security_selector.select_security(&security_types, version) else {
                    return Err(Error::new("server did not send any supported security type").with_state(&self.state));
                };

                if version >= ProtocolVersion::V3_7 {
                    //= https://www.rfc-editor.org/rfc/rfc6143.html#section-7.1.2
                    //# If the server listed at least one valid security type supported by
                    //# the client, the client sends back a single byte indicating which
                    //# security type is to be used on the connection
                    SecurityChoiceV37 { security_type }
                        .tap(|message| debug!(?message, "Send"))
                        .encode(output)
                        .map_err(Error::from)
                        .with_state(&self.state)?;
                }

                if security_type == SecurityType::NONE {
                    self.state = ClientConnectorState::WaitForSecurityResult {
                        version,
                        security: security_type,
                    }
                } else {
                    self.state = ClientConnectorState::SecurityHandshake {
                        version,
                        security: security_type,
                        handshake: security_handshake,
                    }
                }
            }
            ClientConnectorState::SecurityHandshake {
                version,
                security,
                ref mut handshake,
            } => {
                handshake.step(input, output)?;

                if handshake.state().is_terminal() {
                    self.state = ClientConnectorState::WaitForSecurityResult { version, security }
                }
            }
            ClientConnectorState::WaitForSecurityResult { version, .. } => {
                if version >= ProtocolVersion::V3_8 {
                    match SecurityResultV38::decode(&mut input)
                        .map_err(Error::from)
                        .with_state(&self.state)?
                        .tap(|message| debug!(?message, "Received"))
                    {
                        SecurityResultV38::Ok => {}
                        SecurityResultV38::Failed { reason } => {
                            return Err(Error::new("security handshake failed")
                                .with_state(&self.state)
                                .with_reason(reason))
                        }
                        SecurityResultV38::FailedTooManyAttempts { reason } => {
                            return Err(Error::new("security handshake failed because of too many attempts")
                                .with_state(&self.state)
                                .with_reason(reason))
                        }
                    }
                } else {
                    match SecurityResultV33::decode(&mut input)
                        .map_err(Error::from)
                        .with_state(&self.state)?
                        .tap(|message| debug!(?message, "Received"))
                    {
                        SecurityResultV33::Ok => {}
                        SecurityResultV33::Failed => {
                            return Err(Error::new("security handshake failed").with_state(&self.state));
                        }
                        SecurityResultV33::FailedTooManyAttempts => {
                            return Err(Error::new("security handshake failed because of too many attempts")
                                .with_state(&self.state));
                        }
                    }
                }

                //= https://www.rfc-editor.org/rfc/rfc6143.html#section-7.3.1
                //= type=TODO
                //# Shared-flag is non-zero (true) if the server should try to share the
                //# desktop by leaving other clients connected, and zero (false) if it
                //# should give exclusive access to this client by disconnecting all
                //# other clients.
                return Err(Error::new("ClientInit not yet implemented").with_state(&self.state));
            }
            ClientConnectorState::WaitForServerInit { .. } => {
                return Err(Error::new("ServerInit not yet implemented").with_state(&self.state));
            }
            ClientConnectorState::Connected { .. } => {
                return Err(Error::new("Already connected").with_state(&self.state));
            }
        }

        Ok(())
    }

    fn next_frame_info(&self, bytes: &[u8]) -> NextFrameInfo {
        match self.state {
            ClientConnectorState::ExchangeVersion => ProtocolVersion::find_frame_length(bytes)
                .map(NextFrameInfo::Length)
                .unwrap_or(NextFrameInfo::UnknownLength),
            ClientConnectorState::ExchangeSecurity { version, .. } => {
                if version >= ProtocolVersion::V3_7 {
                    SecurityListV37::find_frame_length(bytes)
                        .map(NextFrameInfo::Length)
                        .unwrap_or(NextFrameInfo::UnknownLength)
                } else {
                    SecurityChoiceV33::find_frame_length(bytes)
                        .map(NextFrameInfo::Length)
                        .unwrap_or(NextFrameInfo::UnknownLength)
                }
            }
            ClientConnectorState::SecurityHandshake { ref handshake, .. } => handshake.next_frame_info(bytes),
            ClientConnectorState::WaitForSecurityResult { version, .. } => {
                if version >= ProtocolVersion::V3_8 {
                    SecurityResultV38::find_frame_length(bytes)
                        .map(NextFrameInfo::Length)
                        .unwrap_or(NextFrameInfo::UnknownLength)
                } else {
                    SecurityResultV33::find_frame_length(bytes)
                        .map(NextFrameInfo::Length)
                        .unwrap_or(NextFrameInfo::UnknownLength)
                }
            }
            ClientConnectorState::WaitForServerInit { .. } => {
                // TODO: ServerInit::find_frame_length(bytes)
                NextFrameInfo::UnknownLength
            }
            ClientConnectorState::Connected { .. } => NextFrameInfo::Unexpected,
        }
    }

    fn next_frame_hint(&self) -> &'static str {
        match self.state {
            ClientConnectorState::ExchangeVersion => ProtocolVersion::NAME,
            ClientConnectorState::ExchangeSecurity { version } => {
                if version >= ProtocolVersion::V3_7 {
                    SecurityListV37::NAME
                } else {
                    SecurityChoiceV33::NAME
                }
            }
            ClientConnectorState::SecurityHandshake { ref handshake, .. } => handshake.next_frame_hint(),
            ClientConnectorState::WaitForSecurityResult { version, .. } => {
                if version >= ProtocolVersion::V3_8 {
                    SecurityResultV38::NAME
                } else {
                    SecurityResultV33::NAME
                }
            }
            ClientConnectorState::WaitForServerInit { .. } => "ServerInit", // TODO: ServerInit::NAME,
            ClientConnectorState::Connected { .. } => "(unexpected)",
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

pub trait SecuritySelector: Send + Sync + core::fmt::Debug {
    fn select_security(
        &self,
        types: &[SecurityType],
        version: ProtocolVersion,
    ) -> Option<(SecurityType, Box<dyn SecurityHandshake>)>;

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

pub trait SecurityHandshake: StateMachine + core::fmt::Debug {
    fn boxed_clone(&self) -> Box<dyn SecurityHandshake>;
}

impl Clone for Box<dyn SecurityHandshake> {
    fn clone(&self) -> Self {
        self.boxed_clone()
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for Box<dyn SecurityHandshake> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(1)? {
            0 => Ok(Box::new(NoSecurityHandshake)),
            _ => unreachable!(),
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct DefaultSecuritySelector;

impl SecuritySelector for DefaultSecuritySelector {
    fn select_security(
        &self,
        types: &[SecurityType],
        _: ProtocolVersion,
    ) -> Option<(SecurityType, Box<dyn SecurityHandshake>)> {
        if types.contains(&SecurityType::VNC_AUTHENTICATION) {
            // TODO: VNC Authentication Handshake
            None
        } else if types.contains(&SecurityType::NONE) {
            Some((SecurityType::NONE, Box::new(NoSecurityHandshake)))
        } else {
            None
        }
    }

    fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
        Box::new(Self)
    }
}

#[derive(Copy, Clone, Debug)]
pub struct NoSecurityHandshake;

impl StateMachine for NoSecurityHandshake {
    fn step(&mut self, _: Bytes, _: &mut BytesMut) -> Result<(), Error> {
        Err(Error::new("no security handshake expected"))
    }

    fn next_frame_info(&self, _: &[u8]) -> NextFrameInfo {
        NextFrameInfo::Unexpected
    }

    fn next_frame_hint(&self) -> &'static str {
        "(unexpected)"
    }

    fn state(&self) -> &dyn State {
        &()
    }
}

impl SecurityHandshake for NoSecurityHandshake {
    fn boxed_clone(&self) -> Box<dyn SecurityHandshake> {
        Box::new(Self)
    }
}
