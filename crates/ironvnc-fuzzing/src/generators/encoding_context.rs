use arbitrary::Arbitrary;
use ironvnc_core::PixelFormat;
use ironvnc_graphics::{Framebuffer, Region};

#[derive(Debug, Clone, Arbitrary)]
pub struct EncodingContext<'a> {
    pub pixel_format: PixelFormat,
    pub region: Region,
    pub framebuffer: Framebuffer,
    pub data: &'a [u8],
}
