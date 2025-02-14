use ironvnc::connector::{ConnectorError, ConnectorErrorKind};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
#[derive(Clone, Copy)]
pub enum IronRdpErrorKind {
    /// Catch-all error kind
    General,
    /// Incorrect password used
    WrongPassword,
    /// Unable to login to machine
    LogonFailure,
    /// Insufficient permission, server denied access
    AccessDenied,
    /// Something wrong happened when sending or receiving the RDCleanPath message
    RDCleanPath,
    /// Couldn’t connect to proxy
    ProxyConnect,
}

#[wasm_bindgen]
pub struct IronRdpError {
    kind: IronRdpErrorKind,
    source: anyhow::Error,
}

impl IronRdpError {
    pub fn with_kind(mut self, kind: IronRdpErrorKind) -> Self {
        self.kind = kind;
        self
    }
}

#[wasm_bindgen]
impl IronRdpError {
    pub fn backtrace(&self) -> String {
        format!("{:?}", self.source)
    }

    pub fn kind(&self) -> IronRdpErrorKind {
        self.kind
    }
}

impl From<anyhow::Error> for IronRdpError {
    fn from(e: anyhow::Error) -> Self {
        Self {
            kind: IronRdpErrorKind::General,
            source: e,
        }
    }
}

impl From<ConnectorError> for IronRdpError {
    fn from(value: ConnectorError) -> Self {
        let kind = match value.kind {
            ConnectorErrorKind::Payload(_) => IronRdpErrorKind::General,
            ConnectorErrorKind::Reason(_) => IronRdpErrorKind::General,
            ConnectorErrorKind::BadCredentials => IronRdpErrorKind::General,
            ConnectorErrorKind::LogonFailure(_) => IronRdpErrorKind::LogonFailure,
            ConnectorErrorKind::WrongPassword(_) => IronRdpErrorKind::WrongPassword,
            ConnectorErrorKind::General => IronRdpErrorKind::General,
        };

        Self {
            kind,
            source: anyhow::Error::new(value),
        }
    }
}
