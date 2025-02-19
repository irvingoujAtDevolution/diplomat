#[diplomat::bridge]
pub mod ffi {
    use crate::connector::client::ffi::TransportUpgrade;
    use crate::connector::security_handshake::ffi::{AuthenticatedData, SecurityHandshake, ServerInitDecoder};
    use crate::core::security::ffi::SecurityType;
    use crate::error::ffi::{IronVncError, IronVncErrorKind};
    use crate::rfc6143_pdu::ffi::ProtocolVersion;
    use crate::rfc6143_pdu::initialisation::ffi::ServerInit;

    #[diplomat::opaque]
    pub struct ClientConnectorState<'a>(pub &'a ironvnc::connector::ClientConnectorState);

    pub enum ClientConnectorStateEnum {
        Failed,
        ExchangeVersion,
        ExchangeSecurity,
        SecurityHandshake,
        TransportUpgrade,
        WaitForSecurityResult,
        WaitForServerInit,
        Connected,
    }

    impl<'a> ClientConnectorState<'a> {
        pub fn get_enum_type(&'a self) -> ClientConnectorStateEnum {
            match self.0 {
                ironvnc::connector::ClientConnectorState::Failed { .. } => ClientConnectorStateEnum::Failed,
                ironvnc::connector::ClientConnectorState::ExchangeVersion { .. } => {
                    ClientConnectorStateEnum::ExchangeVersion
                }
                ironvnc::connector::ClientConnectorState::ExchangeSecurity { .. } => {
                    ClientConnectorStateEnum::ExchangeSecurity
                }
                ironvnc::connector::ClientConnectorState::SecurityHandshake { .. } => {
                    ClientConnectorStateEnum::SecurityHandshake
                }
                ironvnc::connector::ClientConnectorState::TransportUpgrade { .. } => {
                    ClientConnectorStateEnum::TransportUpgrade
                }
                ironvnc::connector::ClientConnectorState::WaitForSecurityResult { .. } => {
                    ClientConnectorStateEnum::WaitForSecurityResult
                }
                ironvnc::connector::ClientConnectorState::WaitForServerInit { .. } => {
                    ClientConnectorStateEnum::WaitForServerInit
                }
                ironvnc::connector::ClientConnectorState::Connected { .. } => ClientConnectorStateEnum::Connected,
            }
        }

        pub fn get_exchange_security(&self) -> Result<Box<ClientConnectorStateExchangeSecurity>, Box<IronVncError>> {
            match self.0 {
                ironvnc::connector::ClientConnectorState::ExchangeSecurity { version } => {
                    Ok(Box::new(ClientConnectorStateExchangeSecurity { version: *version }))
                }
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }

        pub fn get_connected(&self) -> Result<Box<ClientConnectorStateConnected>, Box<IronVncError>> {
            match self.0 {
                ironvnc::connector::ClientConnectorState::Connected {
                    version,
                    security,
                    authenticated_data,
                    server_init,
                } => Ok(Box::new(ClientConnectorStateConnected {
                    version: *version,
                    security: *security,
                    authenticated_data: authenticated_data.clone(),
                    server_init: server_init.as_ref().boxed_clone(),
                })),
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }
    }

    #[diplomat::opaque]
    pub struct ClientConnectorStateExchangeSecurity {
        version: ironvnc::rfc6143_pdu::handshake::ProtocolVersion,
    }

    impl ClientConnectorStateExchangeSecurity {
        pub fn get_version(&self) -> Box<ProtocolVersion> {
            Box::new(ProtocolVersion(self.version))
        }
    }

    #[diplomat::opaque]
    pub struct ClientConnectorStateSecurityHandshake {
        version: ironvnc::rfc6143_pdu::handshake::ProtocolVersion,
        handshake: Box<dyn ironvnc::connector::SecurityHandshake<ironvnc::core::SecurityType>>,
    }

    impl ClientConnectorStateSecurityHandshake {
        pub fn get_version(&self) -> Box<ProtocolVersion> {
            Box::new(ProtocolVersion(self.version))
        }

        pub fn get_handshake<'a>(&'a self) -> Box<SecurityHandshake<'a>> {
            Box::new(SecurityHandshake(self.handshake.as_ref()))
        }
    }

    #[diplomat::opaque]
    pub struct ClientConnectorStateTransportUpgrade {
        version: ironvnc::rfc6143_pdu::handshake::ProtocolVersion,
        security: ironvnc::core::SecurityType,
        upgrade_type: Box<dyn ironvnc::connector::TransportUpgrade>,
        handshake: Box<dyn ironvnc::connector::SecurityHandshake<ironvnc::core::SecurityType>>,
    }

    impl ClientConnectorStateTransportUpgrade {
        pub fn get_version(&self) -> Box<ProtocolVersion> {
            Box::new(ProtocolVersion(self.version))
        }

        pub fn get_security(&self) -> Box<SecurityType> {
            Box::new(SecurityType(self.security))
        }

        pub fn get_upgrade_type<'a>(&'a self) -> Box<TransportUpgrade<'a>> {
            Box::new(TransportUpgrade(self.upgrade_type.as_ref()))
        }

        pub fn get_handshake<'a>(&'a self) -> Box<SecurityHandshake<'a>> {
            Box::new(SecurityHandshake(self.handshake.as_ref()))
        }
    }

    #[diplomat::opaque]
    pub struct ClientConnectorStateWaitForSecurityResult {
        version: ironvnc::rfc6143_pdu::handshake::ProtocolVersion,
        security: ironvnc::core::SecurityType,
        server_init_decoder: Box<dyn ironvnc::connector::ServerInitDecoder>,
        authenticated_data: Option<ironvnc::connector::AuthenticatedData>,
    }

    impl ClientConnectorStateWaitForSecurityResult {
        pub fn get_version(&self) -> Box<ProtocolVersion> {
            Box::new(ProtocolVersion(self.version))
        }

        pub fn get_security(&self) -> Box<SecurityType> {
            Box::new(SecurityType(self.security))
        }

        pub fn get_server_init_decoder(&self) -> Box<ServerInitDecoder> {
            Box::new(ServerInitDecoder(self.server_init_decoder.boxed_clone()))
        }

        pub fn get_authenticated_data(&self) -> Option<Box<AuthenticatedData>> {
            self.authenticated_data
                .clone()
                .map(|data| Box::new(AuthenticatedData(data)))
        }
    }

    #[diplomat::opaque]
    pub struct ClientConnectorStateWaitForServerInit {
        version: ironvnc::rfc6143_pdu::handshake::ProtocolVersion,
        security: ironvnc::core::SecurityType,
        server_init_decoder: Box<dyn ironvnc::connector::ServerInitDecoder>,
        authenticated_data: Option<ironvnc::connector::AuthenticatedData>,
    }

    impl ClientConnectorStateWaitForServerInit {
        pub fn get_version(&self) -> Box<ProtocolVersion> {
            Box::new(ProtocolVersion(self.version))
        }

        pub fn get_security(&self) -> Box<SecurityType> {
            Box::new(SecurityType(self.security))
        }

        pub fn get_server_init_decoder(&self) -> Box<ServerInitDecoder> {
            Box::new(ServerInitDecoder(self.server_init_decoder.boxed_clone()))
        }

        pub fn get_authenticated_data(&self) -> Option<Box<AuthenticatedData>> {
            self.authenticated_data
                .clone()
                .map(|data| Box::new(AuthenticatedData(data)))
        }
    }

    #[diplomat::opaque]
    pub struct ClientConnectorStateConnected {
        version: ironvnc::rfc6143_pdu::handshake::ProtocolVersion,
        security: ironvnc::core::SecurityType,
        authenticated_data: Option<ironvnc::connector::AuthenticatedData>,
        server_init: Box<dyn ironvnc::rfc6143_pdu::initialisation::ServerInit>,
    }

    impl ClientConnectorStateConnected {
        pub fn get_version(&self) -> Box<ProtocolVersion> {
            Box::new(ProtocolVersion(self.version))
        }

        pub fn get_security(&self) -> Box<SecurityType> {
            Box::new(SecurityType(self.security))
        }

        pub fn get_authenticated_data(&self) -> Option<Box<AuthenticatedData>> {
            self.authenticated_data
                .clone()
                .map(|data| Box::new(AuthenticatedData(data)))
        }

        pub fn get_server_init(&self) -> Box<ServerInit> {
            Box::new(ServerInit(self.server_init.boxed_clone()))
        }
    }
}
