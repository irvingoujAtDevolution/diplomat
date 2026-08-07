use ironvnc_graphics::{Framebuffer, Region};

pub trait PixelBuffer: Send {
    fn width(&self) -> usize;
    fn height(&self) -> usize;
    fn draw(&self, framebuffer: &mut Framebuffer) -> anyhow::Result<Region>;
}
