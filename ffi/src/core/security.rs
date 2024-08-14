#[diplomat::bridge]
pub mod ffi {

    #[diplomat::opaque]
    pub struct SecurityType(pub ironvnc::core::SecurityType);
}
