use ironard_impl::ArdServerInitDecoder;
use ironard_pdu::{ArdClientInit, ArdClientInitFlags};
use irontightvnc_impl::TightServerInitDecoder;
use ironvnc_connector::{ClientInitCreator, ServerInitDecoder, ServerInitDecoderProvider};
use ironvnc_core::SecurityType;
use ironvnc_rfc6143_impl::Rfc6143ServerInitDecoder;
use ironvnc_rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc_rfc6143_pdu::initialisation::{ClientInit, Rfc6143ClientInit};

#[derive(Debug)]
pub struct IronClientInitCreator;

impl ClientInitCreator for IronClientInitCreator {
    fn create(&self, protocol_version: ProtocolVersion) -> Box<dyn ClientInit> {
        match protocol_version {
            ProtocolVersion::V_ARD => Box::new(ArdClientInit {
                flags: ArdClientInitFlags::SHARED | ArdClientInitFlags::SELECT | ArdClientInitFlags::ENHANCED,
            }),
            _ => Box::new(Rfc6143ClientInit { shared_flag: true }),
        }
    }
}

#[derive(Debug)]
pub struct IronServerInitDecoderProvider;

impl ServerInitDecoderProvider for IronServerInitDecoderProvider {
    fn create(&self, protocol_version: ProtocolVersion, security_type: SecurityType) -> Box<dyn ServerInitDecoder> {
        if protocol_version == ProtocolVersion::V_ARD {
            return Box::new(ArdServerInitDecoder);
        };

        match security_type {
            SecurityType::TIGHT => Box::new(TightServerInitDecoder),
            _ => Box::new(Rfc6143ServerInitDecoder),
        }
    }
}
