#[diplomat::bridge]
pub mod ffi {
    use crate::utils::ffi::SliceU8;

    #[diplomat::opaque_mut]
    pub struct WriteBuf(pub ironvnc::core::WriteBuf);

    impl WriteBuf {
        pub fn filled<'a>(&'a self) -> Box<SliceU8<'a>> {
            Box::new(SliceU8(self.0.filled()))
        }

        pub fn new() -> Box<WriteBuf> {
            Box::new(WriteBuf(ironvnc::core::WriteBuf::new()))
        }

        pub fn clear(&mut self) {
            self.0.clear();
        }
    }
}
