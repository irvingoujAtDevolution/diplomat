use ironvnc_graphics::{Framebuffer, Rectangle};

#[derive(Debug, Arbitrary)]
pub struct FramebufferContext {
    pub rectangle: Rectangle,
    pub framebuffer: Framebuffer,
}
