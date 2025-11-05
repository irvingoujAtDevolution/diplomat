use irontightvnc_pdu::TightServerInit;
use ironvnc_connector::{NextFrameInfo, ServerInitDecoder, expect_next_frame};
use ironvnc_core::{DecodeOwned as _, Error};
use ironvnc_rfc6143_pdu::initialisation::ServerInit;

#[derive(Debug, Clone)]
pub struct TightServerInitDecoder;

impl ServerInitDecoder for TightServerInitDecoder {
    fn decode(&self, src: &[u8]) -> Result<Box<dyn ServerInit>, Error> {
        Ok(Box::new(TightServerInit::decode_owned(src)?))
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        Some(expect_next_frame!(TightServerInit))
    }

    fn boxed_clone(&self) -> Box<dyn ServerInitDecoder> {
        Box::new(self.clone())
    }
}
