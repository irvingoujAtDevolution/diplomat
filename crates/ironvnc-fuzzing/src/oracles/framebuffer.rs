use ironvnc_graphics::{ImgRegion, COLOR_DARK};

use crate::generators::FramebufferContext;

pub fn oracle(context: FramebufferContext) {
    let FramebufferContext {
        rectangle,
        mut framebuffer,
    } = context;

    if framebuffer.apply(&rectangle).is_ok() {
        let mut rectangle_from_framebuffer = ImgRegion::init(
            rectangle.left(),
            rectangle.top(),
            rectangle.width(),
            rectangle.height(),
            COLOR_DARK,
        );
        framebuffer.copy_region_into(&mut rectangle_from_framebuffer).unwrap();

        assert_eq!(rectangle_from_framebuffer.pixels(), rectangle.pixels());
    }
}
