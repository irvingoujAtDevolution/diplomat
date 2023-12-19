use ironvnc_graphics::{ImgRegion, COLOR_DARK};
use ironvnc_testsuite_core::graphics::framebuffer_with_rectangle;
use proptest::proptest;

#[test]
fn framebuffer_apply() {
    proptest!(|((rectangle, mut framebuffer) in framebuffer_with_rectangle())| {
        let mut old_rectangle = ImgRegion::init(rectangle.left(), rectangle.top(), rectangle.width(), rectangle.height(), COLOR_DARK);
        framebuffer.copy_region_into(&mut old_rectangle).unwrap();

        framebuffer.apply(&rectangle).unwrap();

        let mut new_rectangle = ImgRegion::init(rectangle.left(), rectangle.top(), rectangle.width(), rectangle.height(), COLOR_DARK);
        framebuffer.copy_region_into(&mut new_rectangle).unwrap();

        assert_eq!(new_rectangle, rectangle);

        framebuffer.apply(&old_rectangle).unwrap();

        let mut start_rectangle = ImgRegion::init(rectangle.left(), rectangle.top(), rectangle.width(), rectangle.height(), COLOR_DARK);
        framebuffer.copy_region_into(&mut start_rectangle).unwrap();

        assert_eq!(start_rectangle, old_rectangle);
    });
}
