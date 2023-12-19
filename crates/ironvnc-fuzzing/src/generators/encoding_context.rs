use ironvnc_core::PixelFormat;
use ironvnc_graphics::{Framebuffer, ImgRegion};

#[derive(Debug, Clone, Arbitrary)]
pub struct EncodingContext<'a> {
    pub pixel_format: PixelFormat,
    pub rectangle: ImgRegion,
    pub framebuffer: Framebuffer,
    pub data: &'a [u8],
}
