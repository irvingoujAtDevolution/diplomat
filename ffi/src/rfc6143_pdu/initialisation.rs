#[diplomat::bridge]
pub mod ffi {

    #[diplomat::opaque]
    pub struct OwnedServerInit(pub ironvnc::rfc6143_pdu::initialisation::OwnedServerInit);
}
