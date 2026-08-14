#[diplomat::bridge]
pub mod ffi {
    // Growable encode buffer reused across wire writes.
    #[diplomat::opaque_mut]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct WriteBuf(pub ironvnc::core::WriteBuf);

    impl WriteBuf {
        pub fn filled<'a>(&'a self) -> &'a [u8] {
            self.0.filled()
        }

        pub fn new() -> Box<WriteBuf> {
            Box::new(WriteBuf(ironvnc::core::WriteBuf::new()))
        }

        pub fn clear(&mut self) {
            self.0.clear();
        }
    }
}
