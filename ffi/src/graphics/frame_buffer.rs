#[diplomat::bridge]
pub mod ffi {

    use crate::consume;
    use crate::error::ffi::{IronVncError, IronVncErrorKind};
    use crate::utils::ffi::VecU8;

    #[diplomat::opaque]
    pub struct FrameBuffer(pub ironvnc::graphics::Framebuffer);

    impl FrameBuffer {
        pub fn to_owned_sub_image(&self, x: usize, y: usize, width: usize, height: usize) -> Box<ImgVecRgbU8> {
            Box::new(ImgVecRgbU8(Some(self.0.to_owned_sub_image(x, y, width, height))))
        }
    }

    #[diplomat::opaque]
    pub struct ImgVecRgbU8(pub Option<ironvnc::graphics::ImgVec<ironvnc::graphics::RGB8>>);

    #[diplomat::opaque]
    pub struct ImgRegion(pub ironvnc::graphics::ImgRegion);

    impl ImgRegion {
        pub fn new(left: usize, top: usize, pixels: &mut ImgVecRgbU8) -> Result<Box<ImgRegion>, Box<IronVncError>> {
            let pixels = consume!(pixels);
            Ok(Box::new(Self(ironvnc::graphics::ImgRegion::new(left, top, pixels))))
        }

        pub fn get_width(&self) -> usize {
            self.0.width()
        }

        pub fn get_height(&self) -> usize {
            self.0.height()
        }

        pub fn get_top(&self) -> usize {
            self.0.top()
        }

        pub fn get_left(&self) -> usize {
            self.0.left()
        }

        pub fn get_rgb_buf(&self) -> Box<VecU8> {
            let pixels = self.0.pixels();
            let buf = pixels.buf();
            let mut res = Vec::with_capacity(buf.len() * 3);
            buf.iter().for_each(|pixel| {
                res.push(pixel.r);
                res.push(pixel.g);
                res.push(pixel.b);
            });
            Box::new(VecU8(res))
        }

        pub fn get_rgba_buf(&self) -> Box<VecU8> {
            let pixels = self.0.pixels();
            let buf = pixels.buf();
            let mut res = Vec::with_capacity(buf.len() * 4);
            buf.iter().for_each(|pixel| {
                res.push(pixel.r);
                res.push(pixel.g);
                res.push(pixel.b);
                res.push(255);
            });
            Box::new(VecU8(res))
        }
    }
}
