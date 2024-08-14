#[diplomat::bridge]
pub mod ffi {

    #[diplomat::opaque]
    pub struct VncStr<'a>(pub ironvnc::core::VncStr<'a>);
}
