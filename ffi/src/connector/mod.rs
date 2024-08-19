pub mod client;
pub mod connector_state;
pub mod security_handshake;

#[diplomat::bridge]
pub mod ffi {

    use crate::error::ffi::IronVncError;
    use crate::utils::ffi::OptionalUsize;

    #[diplomat::opaque]
    pub struct NextFrameInfo(pub ironvnc::connector::NextFrameInfo);

    impl NextFrameInfo {
        pub fn frame_length(&self, data: &[u8]) -> Result<Box<OptionalUsize>, Box<IronVncError>> {
            Ok(self.0.frame_length(data).map(|opt| Box::new(OptionalUsize(opt)))?)
        }

        pub fn hint(&self) -> Box<DynHint> {
            Box::new(DynHint(self.0.hint()))
        }
    }

    #[diplomat::opaque]
    pub struct DynHint(pub &'static dyn ironvnc::core::Hint);
}
