use ironard_pdu::ArdServerInit;
use ironvnc_connector::{NextFrameInfo, ServerInitDecoder, expect_next_frame};
use ironvnc_core::{DecodeOwned, Error};
use ironvnc_rfc6143_pdu::initialisation::ServerInit;

#[derive(Debug, Clone)]
pub(super) struct ArdServerInitDecoder;

impl ServerInitDecoder for ArdServerInitDecoder {
    fn decode(&self, src: &[u8]) -> Result<Box<dyn ServerInit>, Error> {
        Ok(Box::new(ArdServerInit::decode_owned(src)?))
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        Some(expect_next_frame!(ArdServerInit))
    }

    fn boxed_clone(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(self.clone())
    }
}
