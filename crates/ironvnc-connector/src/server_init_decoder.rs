use alloc::boxed::Box;
use core::fmt::Debug;

use ironvnc_core::Error;
use ironvnc_rfc6143_pdu::initialisation::ServerInit;

use crate::NextFrameInfo;

pub trait ServerInitDecoder: Send + Sync + Debug {
    fn decode(&self, src: &[u8]) -> Result<Box<dyn ServerInit>, Error>;

    fn next_frame_info(&self) -> Option<NextFrameInfo>;

    fn boxed_clone(&self) -> Box<dyn ServerInitDecoder>;
}
