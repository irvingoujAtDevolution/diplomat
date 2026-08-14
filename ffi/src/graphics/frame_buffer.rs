#[diplomat::bridge]
pub mod ffi {
    use ironvnc::core::ErrorContext;

    use crate::consume;
    use crate::error::ffi::{IronVncError, IronVncErrorKind};
    // Full-screen pixel store (width*height*bpp) — free promptly, don't wait on GC.
    #[diplomat::opaque]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct FrameBuffer(pub ironvnc::graphics::Framebuffer);

    impl FrameBuffer {
        pub fn to_owned_sub_image(&self, x: usize, y: usize, width: usize, height: usize) -> Box<ImgVecRgbU8> {
            Box::new(ImgVecRgbU8(Some(self.0.to_owned_sub_image(x, y, width, height))))
        }
    }

    // Owned RGB8 pixel buffer — can be a full-frame sub-image clone.
    #[diplomat::opaque_mut]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct ImgVecRgbU8(pub Option<ironvnc::graphics::ImgVec<ironvnc::graphics::RGB8>>);

    // Owns its ImgVec pixels after construction.
    #[diplomat::opaque]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct ImgRegion(pub ironvnc::graphics::ImgRegion);

    impl ImgRegion {
        pub fn new(left: usize, top: usize, pixels: &mut ImgVecRgbU8) -> Result<Box<ImgRegion>, Box<IronVncError>> {
            let pixels = consume!(pixels);
            if pixels.width() == 0 || pixels.height() == 0 {
                return Err(ironvnc::core::Error::Other {
                    context: ErrorContext::new("passed invalid ImgVecRgbU8").with_reason(format!(
                        "width ({}) and height ({}) must be non-zero",
                        pixels.width(),
                        pixels.height()
                    )),
                }
                .into());
            }

            let expected_pixels_amount = pixels.width() * pixels.height();
            if pixels.buf().len() != pixels.width() * pixels.height() {
                return Err(ironvnc::core::Error::Other {
                    context: ErrorContext::new("passed invalid ImgVecRgbU8").with_reason(format!(
                        "pixels amount is {}, but expected {expected_pixels_amount}",
                        pixels.buf().len()
                    )),
                }
                .into());
            }

            // INVARIANTS:
            // - `pixels.width()` != 0.
            // - `pixels.height()` != 0.
            // - `pixels.len()` == `pixels.width()` * `pixels.height()`.
            let img_region = ironvnc::graphics::ImgRegion::new(left, top, pixels);
            Ok(Box::new(Self(img_region)))
        }

        #[diplomat::attr(auto, getter = "width")]
        pub fn get_width(&self) -> usize {
            self.0.width().get()
        }

        #[diplomat::attr(auto, getter = "height")]
        pub fn get_height(&self) -> usize {
            self.0.height().get()
        }

        #[diplomat::attr(auto, getter = "top")]
        pub fn get_top(&self) -> usize {
            self.0.top()
        }

        #[diplomat::attr(auto, getter = "left")]
        pub fn get_left(&self) -> usize {
            self.0.left()
        }

        #[diplomat::attr(auto, getter = "rgb_buf")]
        pub fn get_rgb_buf(&self) -> Box<[u8]> {
            let pixels = self.0.pixels();
            let buf = pixels.buf();
            let mut res = Vec::with_capacity(buf.len() * 3);
            buf.iter().for_each(|pixel| {
                res.push(pixel.r);
                res.push(pixel.g);
                res.push(pixel.b);
            });
            res.into_boxed_slice()
        }

        #[diplomat::attr(auto, getter = "rgba_buf")]
        pub fn get_rgba_buf(&self) -> Box<[u8]> {
            let pixels = self.0.pixels();
            let buf = pixels.buf();
            let mut res = Vec::with_capacity(buf.len() * 4);
            buf.iter().for_each(|pixel| {
                res.push(pixel.r);
                res.push(pixel.g);
                res.push(pixel.b);
                res.push(255);
            });
            res.into_boxed_slice()
        }
    }
}
