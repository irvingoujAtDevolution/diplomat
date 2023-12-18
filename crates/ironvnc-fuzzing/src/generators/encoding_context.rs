use ironvnc_core::PixelFormat;
use ironvnc_graphics::{Framebuffer, Rectangle};

#[derive(Debug, Clone, Arbitrary)]
pub struct EncodingContext<'a> {
    pub pixel_format: PixelFormat,
    pub rectangle: Rectangle,
    pub framebuffer: Framebuffer,
    pub data: &'a [u8],
}
