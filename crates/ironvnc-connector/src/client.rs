use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Debug;

use ironvnc_core::{Decode as _, Encode as _, Secret, SecurityType, VncRand, WriteBuf};
use ironvnc_rfc6143_pdu::handshake::{ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37};
use ironvnc_rfc6143_pdu::initialisation::ServerInit;
use tracing::{debug, warn};

use crate::{
    AuthenticatedData, ClientInitCreator, ConnectorError, ConnectorErrorExt as _, ConnectorResult, NextFrameInfo,
    PostServerInitHandshake, PreconnectionBlob, SecurityHandshake, SecurityResult, SecurityResultDecoder,
    SecurityResultDecoderProvider, Sequence, ServerInitDecoder, ServerInitDecoderProvider, ServerRsaPublicKey, State,
    TransportUpgrade,
};

#[derive(Default, Debug)]
pub enum ClientConnectorState {
    #[default]
    Failed,

    SendPreconnectionBlob {
        blob: PreconnectionBlob,
    },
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
        upgrade_type: Box<dyn TransportUpgrade>,
        handshake: Box<dyn SecurityHandshake<SecurityType>>,
    },
    WaitForSecurityResult {
        version: ProtocolVersion,
        security: SecurityType,
        authenticated_data: Option<AuthenticatedData>,
        security_result_decoder: Box<dyn SecurityResultDecoder>,
    },
    WaitForServerInit {
        version: ProtocolVersion,
        security: SecurityType,
        server_init_decoder: Box<dyn ServerInitDecoder>,
        authenticated_data: Option<AuthenticatedData>,
    },
    PostServerInit {
        version: ProtocolVersion,
        security: SecurityType,
        server_init: Box<dyn ServerInit>,
        authenticated_data: Option<AuthenticatedData>,
        handshake: Box<dyn PostServerInitHandshake>,
    },
    Connected {
        version: ProtocolVersion,
        security: SecurityType,
        server_init: Box<dyn ServerInit>,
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
            Self::SendPreconnectionBlob { .. } => "SendPreconnectionBlob",
            Self::ExchangeVersion => "ExchangeVersion",
            Self::ExchangeSecurity { .. } => "ExchangeSecurity",
            Self::SecurityHandshake { .. } => "SecurityHandshake",
            Self::TransportUpgrade { .. } => "TransportUpgrade",
            Self::WaitForSecurityResult { .. } => "WaitForSecurityResult",
            Self::WaitForServerInit { .. } => "WaitForServerInit",
            Self::PostServerInit { .. } => "PostServerInit",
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

#[derive(Default)]
pub struct GenericAuthIdentity {
    pub password: Option<Secret<String>>,
    pub username: Option<String>,
    pub rand: Option<Box<dyn VncRand>>,
    /// When `true`, security handshakes that exchange a server RSA key (RSA-AES / RA2) pause after
    /// receiving it so the client can verify/pin the key before the handshake continues (before any
    /// credentials are sent). Defaults to `false`, preserving the non-interactive behavior for
    /// consumers that don't opt in.
    pub verify_server_key: bool,
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for GenericAuthIdentity {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        Ok(Self {
            password: arbitrary::Arbitrary::arbitrary(u)?,
            username: arbitrary::Arbitrary::arbitrary(u)?,
            rand: None,
            verify_server_key: arbitrary::Arbitrary::arbitrary(u)?,
        })
    }
}

impl GenericAuthIdentity {
    pub fn new(username: Option<String>, password: Option<Secret<String>>, rand: Option<Box<dyn VncRand>>) -> Self {
        Self {
            username,
            password,
            rand,
            verify_server_key: false,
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
pub struct ClientConnector {
    pub state: ClientConnectorState,
    pub security_selector: Box<dyn SecuritySelector>,
    pub auth_identity: GenericAuthIdentity,
    pub client_init_creator: Box<dyn ClientInitCreator>,
    pub server_init_decoder_provider: Box<dyn ServerInitDecoderProvider>,
    pub security_result_decoder_provider: Box<dyn SecurityResultDecoderProvider>,
}

impl ClientConnector {
    pub fn new(
        auth_identity: GenericAuthIdentity,
        security_selector: Box<dyn SecuritySelector>,
        client_init_creator: Box<dyn ClientInitCreator>,
        server_init_decoder_provider: Box<dyn ServerInitDecoderProvider>,
        security_result_decoder_provider: Box<dyn SecurityResultDecoderProvider>,
    ) -> Self {
        Self {
            state: ClientConnectorState::ExchangeVersion,
            security_selector,
            auth_identity,
            client_init_creator,
            server_init_decoder_provider,
            security_result_decoder_provider,
        }
    }

    /// Configures a version 2 preconnection PDU to be sent before receiving the server's RFB
    /// protocol version.
    ///
    /// This must be called before starting the connector.
    pub fn set_preconnection_blob(&mut self, blob: PreconnectionBlob) -> ConnectorResult<()> {
        if !matches!(self.state, ClientConnectorState::ExchangeVersion) {
            return Err(ConnectorError::general(
                "preconnection blob can only be configured before starting the connector",
            ));
        }

        self.state = ClientConnectorState::SendPreconnectionBlob { blob };
        Ok(())
    }

    pub fn version(&self) -> Option<ProtocolVersion> {
        match self.state {
            ClientConnectorState::Failed => None,
            ClientConnectorState::SendPreconnectionBlob { .. } => None,
            ClientConnectorState::ExchangeVersion => None,
            ClientConnectorState::ExchangeSecurity { version } => Some(version),
            ClientConnectorState::SecurityHandshake { version, .. } => Some(version),
            ClientConnectorState::TransportUpgrade { version, .. } => Some(version),
            ClientConnectorState::WaitForSecurityResult { version, .. } => Some(version),
            ClientConnectorState::WaitForServerInit { version, .. } => Some(version),
            ClientConnectorState::PostServerInit { version, .. } => Some(version),
            ClientConnectorState::Connected { version, .. } => Some(version),
        }
    }

    pub fn security_type(&self) -> Option<SecurityType> {
        match self.state {
            ClientConnectorState::Failed => None,
            ClientConnectorState::SendPreconnectionBlob { .. } => None,
            ClientConnectorState::ExchangeVersion => None,
            ClientConnectorState::ExchangeSecurity { .. } => None,
            ClientConnectorState::SecurityHandshake { ref handshake, .. } => Some(handshake.security_type()),
            ClientConnectorState::TransportUpgrade { security, .. } => Some(security),
            ClientConnectorState::WaitForSecurityResult { security, .. } => Some(security),
            ClientConnectorState::WaitForServerInit { security, .. } => Some(security),
            ClientConnectorState::PostServerInit { security, .. } => Some(security),
            ClientConnectorState::Connected { security, .. } => Some(security),
        }
    }

    pub fn server_init(&self) -> Option<Box<dyn ServerInit>> {
        if let ClientConnectorState::Connected { server_init, .. } = &self.state {
            Some(server_init.boxed_clone())
        } else {
            None
        }
    }

    pub fn transport_upgrade_type(&mut self) -> Option<&mut Box<dyn TransportUpgrade>> {
        if let ClientConnectorState::TransportUpgrade { upgrade_type, .. } = &mut self.state {
            Some(upgrade_type)
        } else {
            None
        }
    }

    /// Returns the server's RSA public key while a `SecurityHandshake` is paused awaiting the
    /// client's approval of it (opt-in via [`GenericAuthIdentity::verify_server_key`]). `None`
    /// otherwise. While this is `Some`, the driver must approve (see
    /// [`ClientConnector::approve_server_key`]) or abandon the connection before stepping again.
    pub fn pending_server_key(&self) -> Option<ServerRsaPublicKey> {
        if let ClientConnectorState::SecurityHandshake { handshake, .. } = &self.state {
            handshake.pending_server_key()
        } else {
            None
        }
    }

    /// Approves the server key currently reported by [`ClientConnector::pending_server_key`],
    /// releasing the handshake pause so the next `step` continues. No-op if not paused.
    pub fn approve_server_key(&mut self) {
        if let ClientConnectorState::SecurityHandshake { handshake, .. } = &mut self.state {
            handshake.approve_server_key();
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
            } => match upgrade_type.security_type() {
                SecurityType::VENCRYPT | SecurityType::DSM_PLUGIN | SecurityType::DSM_PLUGIN_OLD => {
                    handshake.mark_transport_as_upgraded();
                    ClientConnectorState::SecurityHandshake { version, handshake }
                }
                SecurityType::RSA_AES => {
                    let security_result_decoder = self.security_result_decoder_provider.create(version, security);
                    ClientConnectorState::WaitForSecurityResult {
                        version,
                        security,
                        authenticated_data: None,
                        security_result_decoder,
                    }
                }
                other => {
                    warn!("can't upgrade transport for {other} authentication method");
                    ClientConnectorState::Failed
                }
            },
            other => other,
        };

        self.state = next_state;
    }

    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * The method is called with the connector in wrong connector state
    ///   (i.e. [`ClientConnector::next_frame_info`] returns `Some`).
    /// * Security handshake step fails.
    /// * The connector is in the transport upgrade state (i.e. transport hasn't been upgraded).
    /// * The connector is in a failed state.
    /// * The connector is already in the connected state.
    pub fn step_no_input(&mut self, out: &mut WriteBuf) -> ConnectorResult<usize> {
        self.step(&[], out)
    }
}

impl Sequence for ClientConnector {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        let (written, next_state) = match core::mem::take(&mut self.state) {
            ClientConnectorState::Failed => return Err(ConnectorError::general("connector in failed state")),

            ClientConnectorState::SendPreconnectionBlob { blob } => {
                let written = blob.write_to(output)?;
                (written, ClientConnectorState::ExchangeVersion)
            }
            ClientConnectorState::ExchangeVersion => {
                //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.1
                //# Handshaking begins by the server sending the client a ProtocolVersion
                //# message.  This lets the client know which is the highest RFB protocol
                //# version number supported by the server.
                let server_version = ProtocolVersion::decode(input).map_err(ConnectorError::payload)?;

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
                let written = selected_version.encode_buf(output).map_err(ConnectorError::payload)?;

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

                // decode_security_types already returns ConnectorError with context.
                let security_types = decode_security_types(input, version)?;

                let handshake = self
                    .security_selector
                    .select_security(&security_types, version, &mut self.auth_identity)?
                    .ok_or_else(|| ConnectorError::general("server did not send any supported security type"))?;

                let security_type = handshake.security_type();

                debug!(%security_type, "Selected security type");

                let written = encode_selected_security_type(output, security_type, version)?;

                let next_state = if security_type == SecurityType::NONE {
                    let security_result_decoder = self.security_result_decoder_provider.create(version, security_type);
                    ClientConnectorState::WaitForSecurityResult {
                        version,
                        security: security_type,
                        authenticated_data: None,
                        security_result_decoder,
                    }
                } else {
                    ClientConnectorState::SecurityHandshake { version, handshake }
                };

                (written, next_state)
            }
            ClientConnectorState::SecurityHandshake { version, mut handshake } => {
                let written = handshake.step(input, output)?;

                let security = handshake.security_type();
                if let Some(upgrade_type) = handshake.transport_upgrade_type() {
                    (
                        written,
                        ClientConnectorState::TransportUpgrade {
                            version,
                            security,
                            upgrade_type,
                            handshake,
                        },
                    )
                } else if handshake.state().is_terminal() {
                    let authenticated_data = handshake.authenticated_data();
                    if handshake.skips_security_result() {
                        let client_init = self.client_init_creator.create(version);
                        let server_init_decoder = self.server_init_decoder_provider.create(version, security);
                        let written = written
                            + client_init
                                .encode_buf(output)
                                .inspect(|message| debug!(?message, "Send"))
                                .map_err(ConnectorError::payload)?;

                        (
                            written,
                            ClientConnectorState::WaitForServerInit {
                                version,
                                security,
                                authenticated_data,
                                server_init_decoder,
                            },
                        )
                    } else {
                        let security_result_decoder = self.security_result_decoder_provider.create(version, security);
                        (
                            written,
                            ClientConnectorState::WaitForSecurityResult {
                                version,
                                security,
                                authenticated_data,
                                security_result_decoder,
                            },
                        )
                    }
                } else {
                    (written, ClientConnectorState::SecurityHandshake { version, handshake })
                }
            }
            ClientConnectorState::TransportUpgrade { .. } => {
                return Err(ConnectorError::general(
                    "Authentication failed: transport hasn't been upgraded",
                ));
            }
            ClientConnectorState::WaitForSecurityResult {
                version,
                security,
                authenticated_data,
                security_result_decoder,
            } => {
                let result = security_result_decoder.decode(input)?;
                debug!(?result, "Received SecurityResult");

                match result {
                    SecurityResult::Ok => {
                        let client_init = self.client_init_creator.create(version);
                        let server_init_decoder = self.server_init_decoder_provider.create(version, security);
                        (
                            client_init
                                .encode_buf(output)
                                .inspect(|message| debug!(?message, "Send"))
                                .map_err(ConnectorError::payload)?,
                            ClientConnectorState::WaitForServerInit {
                                version,
                                security,
                                authenticated_data,
                                server_init_decoder,
                            },
                        )
                    }
                    SecurityResult::Restart => (0, ClientConnectorState::ExchangeSecurity { version }),
                    SecurityResult::Failed { reason } => {
                        return Err(match reason {
                            Some(r) => ConnectorError::from_server_authentication_failure_reason(
                                "security handshake failed",
                                r,
                            ),
                            None => ConnectorError::logon_failure("security handshake failed"),
                        });
                    }
                    SecurityResult::FailedTooManyAttempts { reason } => {
                        return Err(match reason {
                            Some(r) => ConnectorError::from_server_authentication_failure_reason(
                                "security handshake failed because of too many attempts",
                                r,
                            ),
                            None => {
                                ConnectorError::logon_failure("security handshake failed because of too many attempts")
                            }
                        });
                    }
                }
            }
            ClientConnectorState::WaitForServerInit {
                version,
                security,
                server_init_decoder,
                authenticated_data,
            } => {
                let server_init = server_init_decoder.decode(input).map_err(ConnectorError::payload)?;

                debug!(message = ?server_init, "Received");

                // Check that the color shifts are not too big for the advertised number of bits per pixel.
                // It doesn’t make sense to shift more bits than a single pixel can hold.
                // Rationale: it would eliminate the color component completely.
                // This is something we would like to know about, but not bad enough for a fatal error.
                let pixel_format = server_init.pixel_format();

                if pixel_format.red_shift >= pixel_format.bits_per_pixel.as_u8() {
                    warn!(
                        "server advertised red shift ({}) >= BPP ({})",
                        pixel_format.red_shift,
                        pixel_format.bits_per_pixel.as_u8(),
                    );
                }
                if pixel_format.green_shift >= pixel_format.bits_per_pixel.as_u8() {
                    warn!(
                        "server advertised green shift ({}) >= BPP ({})",
                        pixel_format.red_shift,
                        pixel_format.bits_per_pixel.as_u8(),
                    );
                }
                if pixel_format.blue_shift >= pixel_format.bits_per_pixel.as_u8() {
                    warn!(
                        "server advertised blue shift ({}) >= BPP ({})",
                        pixel_format.red_shift,
                        pixel_format.bits_per_pixel.as_u8(),
                    );
                }

                let post_server_init = self
                    .client_init_creator
                    .post_server_init(version, server_init.as_ref())?;
                if let Some(handshake) = post_server_init {
                    (
                        0,
                        ClientConnectorState::PostServerInit {
                            version,
                            security,
                            server_init,
                            authenticated_data,
                            handshake,
                        },
                    )
                } else {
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
            }
            ClientConnectorState::PostServerInit {
                version,
                security,
                server_init,
                authenticated_data,
                mut handshake,
            } => {
                let written = handshake.step(input, output)?;
                let next_state = if handshake.is_terminal() {
                    ClientConnectorState::Connected {
                        version,
                        security,
                        server_init,
                        authenticated_data,
                    }
                } else {
                    ClientConnectorState::PostServerInit {
                        version,
                        security,
                        server_init,
                        authenticated_data,
                        handshake,
                    }
                };
                (written, next_state)
            }
            ClientConnectorState::Connected { .. } => return Err(ConnectorError::general("already connected")),
        };

        self.state = next_state;

        Ok(written)
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match self.state {
            ClientConnectorState::Failed => None,
            ClientConnectorState::SendPreconnectionBlob { .. } => None,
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
            ClientConnectorState::WaitForSecurityResult {
                ref security_result_decoder,
                ..
            } => security_result_decoder.next_frame_info(),
            ClientConnectorState::WaitForServerInit {
                ref server_init_decoder,
                ..
            } => server_init_decoder.next_frame_info(),
            ClientConnectorState::PostServerInit { ref handshake, .. } => handshake.next_frame_info(),
            ClientConnectorState::Connected { .. } => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

/// # Errors
///
/// Returns an error in one of the following cases:
/// * The `input` data is malformed.
/// * The connection fails due to the server returning a failure.
pub fn decode_security_types(input: &[u8], version: ProtocolVersion) -> ConnectorResult<Vec<SecurityType>> {
    let security_types = if version >= ProtocolVersion::V3_7 {
        match SecurityListV37::decode(input)
            .inspect(|message| debug!(?message, "Received"))
            .map_err(ConnectorError::payload)?
        {
            SecurityListV37::Success { security_types } => security_types,
            SecurityListV37::Failure { reason } => {
                return Err(ConnectorError::reason("connection failed", reason.into_owned()));
            }
        }
    } else {
        match SecurityChoiceV33::decode(input)
            .inspect(|message| debug!(?message, "Received"))
            .map_err(ConnectorError::payload)?
        {
            SecurityChoiceV33::Success { security_type } => alloc::vec![security_type],
            SecurityChoiceV33::Failure { reason } => {
                return Err(ConnectorError::reason("connection failed", reason.into_owned()));
            }
        }
    };

    Ok(security_types)
}

/// # Errors
///
/// Returns an error if [`SecurityChoiceV37::encode_buf`] fails.
pub fn encode_selected_security_type(
    output: &mut WriteBuf,
    security_type: SecurityType,
    version: ProtocolVersion,
) -> ConnectorResult<usize> {
    let written = if version >= ProtocolVersion::V3_7 {
        //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.2
        //# If the server listed at least one valid security type supported by
        //# the client, the client sends back a single byte indicating which
        //# security type is to be used on the connection
        SecurityChoiceV37 { security_type }
            .encode_buf(output)
            .inspect(|message| debug!(?message, "Send"))
            .map_err(ConnectorError::payload)?
    } else {
        0
    };

    Ok(written)
}

pub trait SecuritySelector: Send + Sync + Debug {
    /// # Errors
    ///
    /// Returns an error if the implementation of this method fails.
    fn select_security(
        &self,
        types: &[SecurityType],
        version: ProtocolVersion,
        auth_identity: &mut GenericAuthIdentity,
    ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>>;

    fn boxed_clone(&self) -> Box<dyn SecuritySelector>;
}

impl Clone for Box<dyn SecuritySelector> {
    fn clone(&self) -> Self {
        self.boxed_clone()
    }
}

#[cfg(test)]
mod tests {
    use alloc::borrow::ToOwned as _;
    use alloc::boxed::Box;

    use ironvnc_core::{SecurityType, WriteBuf};
    use ironvnc_rfc6143_pdu::initialisation::ClientInit;

    use super::{
        ClientConnector, ClientInitCreator, ConnectorResult, GenericAuthIdentity, PreconnectionBlob, ProtocolVersion,
        SecurityHandshake, SecurityResultDecoder, SecurityResultDecoderProvider, SecuritySelector, ServerInitDecoder,
        ServerInitDecoderProvider,
    };
    use crate::Sequence as _;

    #[derive(Debug)]
    struct Unused;

    impl SecuritySelector for Unused {
        fn select_security(
            &self,
            _types: &[SecurityType],
            _version: ProtocolVersion,
            _auth_identity: &mut GenericAuthIdentity,
        ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>> {
            unreachable!("the test only sends the preconnection PDU")
        }

        fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
            Box::new(Self)
        }
    }

    impl ClientInitCreator for Unused {
        fn create(&self, _protocol_version: ProtocolVersion) -> Box<dyn ClientInit> {
            unreachable!("the test only sends the preconnection PDU")
        }
    }

    impl ServerInitDecoderProvider for Unused {
        fn create(
            &self,
            _protocol_version: ProtocolVersion,
            _security_type: SecurityType,
        ) -> Box<dyn ServerInitDecoder> {
            unreachable!("the test only sends the preconnection PDU")
        }
    }

    impl SecurityResultDecoderProvider for Unused {
        fn create(
            &self,
            _protocol_version: ProtocolVersion,
            _security_type: SecurityType,
        ) -> Box<dyn SecurityResultDecoder> {
            unreachable!("the test only sends the preconnection PDU")
        }
    }

    #[test]
    fn sends_preconnection_blob_before_reading_the_rfb_version() {
        let mut connector = ClientConnector::new(
            GenericAuthIdentity::default(),
            Box::new(Unused),
            Box::new(Unused),
            Box::new(Unused),
            Box::new(Unused),
        );
        connector
            .set_preconnection_blob(PreconnectionBlob::new(0, "route".to_owned()))
            .unwrap();

        assert!(connector.next_frame_info().is_none());

        let mut output = WriteBuf::new();
        assert_eq!(connector.step_no_input(&mut output).unwrap(), 30);
        assert_eq!(&output.filled()[8..12], &2u32.to_le_bytes());
        assert!(connector.next_frame_info().is_some());
    }
}
