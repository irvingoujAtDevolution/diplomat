#[diplomat::bridge]
pub mod ffi {
    #[diplomat::opaque]
    pub struct SecurityHandshake<'a>(pub &'a dyn ironvnc::connector::SecurityHandshake<ironvnc::core::SecurityType>);

    #[diplomat::opaque]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct AuthenticatedData(pub ironvnc::connector::AuthenticatedData);

    #[diplomat::opaque]
    pub struct ServerInitDecoder(pub Box<dyn ironvnc::connector::ServerInitDecoder>);
}
