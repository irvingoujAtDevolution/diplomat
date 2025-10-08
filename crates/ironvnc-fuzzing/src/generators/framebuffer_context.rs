use arbitrary::Arbitrary;
use ironvnc_graphics::{Framebuffer, ImgRegion};

#[derive(Debug, Arbitrary)]
pub struct FramebufferContext {
    pub rectangle: ImgRegion,
    pub framebuffer: Framebuffer,
}
