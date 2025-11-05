use ironvnc_connector::{NextFrameInfo, ServerInitDecoder, expect_next_frame};
use ironvnc_core::{DecodeOwned as _, Error};
use ironvnc_rfc6143_pdu::initialisation::{Rfc6143ServerInit, ServerInit};

#[derive(Debug, Clone)]
pub struct Rfc6143ServerInitDecoder;

impl ServerInitDecoder for Rfc6143ServerInitDecoder {
    fn decode(&self, src: &[u8]) -> Result<Box<dyn ServerInit>, Error> {
        Ok(Box::new(Rfc6143ServerInit::decode_owned(src)?))
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        Some(expect_next_frame!(Rfc6143ServerInit))
    }

    fn boxed_clone(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(self.clone())
    }
}
