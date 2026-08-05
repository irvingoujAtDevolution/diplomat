#[diplomat::bridge]
pub mod ffi {

    #[diplomat::opaque]
    pub struct SecurityType(pub ironvnc::core::SecurityType);

    impl SecurityType {
        /// Returns the numeric RFB security-type value (e.g. 19 = VeNCrypt, 5 = RSA-AES, 2 = VNC auth).
        #[diplomat::attr(auto, getter = "value")]
        pub fn get_value(&self) -> u8 {
            u8::from(self.0)
        }
    }
}
