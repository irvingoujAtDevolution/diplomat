pub mod handshake;
pub mod initialisation;
#[diplomat::bridge]
pub mod ffi {
    use ironvnc::core::{Decode as _, Encode as _};

    use crate::core::write_buf::ffi::WriteBuf;
    use crate::error::ffi::IronVncError;

    #[diplomat::opaque]
    pub struct ProtocolVersion(pub ironvnc::rfc6143_pdu::handshake::ProtocolVersion);

    impl ProtocolVersion {
        pub fn decode(data: &[u8]) -> Result<Box<ProtocolVersion>, Box<IronVncError>> {
            Ok(ironvnc::rfc6143_pdu::handshake::ProtocolVersion::decode(data)
                .map(ProtocolVersion)
                .map(Box::new)?)
        }

        #[diplomat::attr(auto, getter = "version_const")]
        pub fn get_version_const(&self) -> ProtocolVersionConst {
            match self.0 {
                ironvnc::rfc6143_pdu::handshake::ProtocolVersion::V3_3 => ProtocolVersionConst::V3_3,
                ironvnc::rfc6143_pdu::handshake::ProtocolVersion::V3_7 => ProtocolVersionConst::V3_7,
                ironvnc::rfc6143_pdu::handshake::ProtocolVersion::V3_8 => ProtocolVersionConst::V3_8,
                ironvnc::rfc6143_pdu::handshake::ProtocolVersion::V_ARD => ProtocolVersionConst::VArd,
                ironvnc::rfc6143_pdu::handshake::ProtocolVersion::V_REALVNC => ProtocolVersionConst::VRealvnc,
                _other => ProtocolVersionConst::Other,
            }
        }

        pub fn encode_buf(&self, output: &mut WriteBuf) -> Result<usize, Box<IronVncError>> {
            Ok(self.0.encode_buf(&mut output.0)?)
        }
    }

    pub enum ProtocolVersionConst {
        V3_3,
        V3_7,
        V3_8,
        VArd,
        VRealvnc,
        Other,
    }
}
