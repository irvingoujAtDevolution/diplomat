#![no_main]

use ironvnc_session::framebuffer::{Color, Framebuffer, Rectangle};
use libfuzzer_sys::fuzz_target;

#[derive(Debug, arbitrary::Arbitrary)]
pub struct FramebufferContext {
    pub rectangle: Rectangle,
    pub framebuffer: Framebuffer,
}

fuzz_target!(|context: FramebufferContext| {
    let FramebufferContext {
        rectangle,
        mut framebuffer,
    } = context;

    if framebuffer.apply(&rectangle).is_ok() {
        let mut rectangle_from_framebuffer = Rectangle::init(
            rectangle.x_position(),
            rectangle.y_position(),
            rectangle.width(),
            rectangle.height(),
            Color::DARK,
        );
        framebuffer.get_rectangle(&mut rectangle_from_framebuffer).unwrap();

        assert_eq!(rectangle_from_framebuffer.pixels(), rectangle.pixels());
    }
});
