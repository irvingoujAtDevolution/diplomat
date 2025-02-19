#[diplomat::bridge]
pub mod ffi {

    #[diplomat::opaque]
    pub struct ServerInit(pub Box<dyn ironvnc::rfc6143_pdu::initialisation::ServerInit>);
}
