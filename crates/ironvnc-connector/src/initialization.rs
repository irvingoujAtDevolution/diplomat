use alloc::boxed::Box;
use core::fmt::Debug;

use ironvnc_core::{Error, SecurityType};
use ironvnc_rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc_rfc6143_pdu::initialisation::{ClientInit, ServerInit};

use crate::NextFrameInfo;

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
}
