use alloc::boxed::Box;
use core::fmt::Debug;

use ironvnc_core::{Error, SecurityType, VncString, WriteBuf};
use ironvnc_rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc_rfc6143_pdu::initialisation::{ClientInit, ServerInit};

use crate::{ConnectorError, ConnectorResult, NextFrameInfo};

pub trait ServerInitDecoderProvider: Send + Sync + Debug {
    fn create(&self, protocol_version: ProtocolVersion, security_type: SecurityType) -> Box<dyn ServerInitDecoder>;
}

pub trait ServerInitDecoder: Send + Sync + Debug {
    /// # Errors
    ///
    /// Returns an error if it's not possible to decode the ServerInit message (e.g., too little data passed).
    fn decode(&self, src: &[u8]) -> Result<Box<dyn ServerInit>, Error>;

    fn next_frame_info(&self) -> Option<NextFrameInfo>;

    fn boxed_clone(&self) -> Box<dyn ServerInitDecoder>;
}

pub trait ClientInitCreator: Send + Sync + Debug {
    fn create(&self, protocol_version: ProtocolVersion) -> Box<dyn ClientInit>;

    fn post_server_init(
        &self,
        _protocol_version: ProtocolVersion,
        _server_init: &dyn ServerInit,
    ) -> ConnectorResult<Option<Box<dyn PostServerInitHandshake>>> {
        Ok(None)
    }
}

/// A protocol-specific exchange that occurs after `ServerInit` and before normal RFB traffic.
pub trait PostServerInitHandshake: Send + Sync + Debug {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize>;

    fn next_frame_info(&self) -> Option<NextFrameInfo>;

    fn is_terminal(&self) -> bool;
}

/// The outcome of decoding a security result from the server.
#[derive(Debug)]
pub enum SecurityResult {
    /// Authentication succeeded.
    Ok,
    /// Authentication failed.
    Failed { reason: Option<VncString> },
    /// Authentication failed because of too many attempts.
    FailedTooManyAttempts { reason: Option<VncString> },
    /// The connector re-enters security negotiation over the current transport.
    Restart,
}

/// Decodes the server's `SecurityResult` message from the wire.
///
/// Implementations control both the framing (via [`SecurityResultDecoder::next_frame_info`]) and the
/// interpretation of the bytes (via [`SecurityResultDecoder::decode`]).
pub trait SecurityResultDecoder: Send + Sync + Debug {
    /// Decode the security result from the given bytes.
    ///
    /// # Errors
    ///
    /// Returns an error if the bytes are malformed or too short.
    fn decode(&self, src: &[u8]) -> Result<SecurityResult, ConnectorError>;

    fn next_frame_info(&self) -> Option<NextFrameInfo>;
}

/// Creates a [`SecurityResultDecoder`] for the current connection.
pub trait SecurityResultDecoderProvider: Send + Sync + Debug {
    fn create(&self, protocol_version: ProtocolVersion, security_type: SecurityType) -> Box<dyn SecurityResultDecoder>;
}
