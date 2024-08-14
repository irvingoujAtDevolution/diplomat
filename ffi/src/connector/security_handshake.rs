#[diplomat::bridge]
pub mod ffi {
    #[diplomat::opaque]
    pub struct SecurityHandshake<'a>(pub &'a dyn ironvnc::connector::SecurityHandshake<ironvnc::core::SecurityType>);

    #[diplomat::opaque]
    pub struct AuthenticatedData(pub ironvnc::connector::AuthenticatedData);
}
