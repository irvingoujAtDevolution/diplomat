use ironvnc_graphics::{Rectangle, COLOR_DARK};
use ironvnc_testsuite_core::graphics::framebuffer_with_rectangle;
use proptest::proptest;

#[test]
fn framebuffer_apply() {
    proptest!(|((rectangle, mut framebuffer) in framebuffer_with_rectangle())| {
        let mut old_rectangle = Rectangle::init(rectangle.x_position(), rectangle.y_position(), rectangle.width(), rectangle.height(), COLOR_DARK);
        framebuffer.copy_region_into(&mut old_rectangle).unwrap();

        framebuffer.apply(&rectangle).unwrap();

        let mut new_rectangle = Rectangle::init(rectangle.x_position(), rectangle.y_position(), rectangle.width(), rectangle.height(), COLOR_DARK);
        framebuffer.copy_region_into(&mut new_rectangle).unwrap();

        assert_eq!(new_rectangle, rectangle);

        framebuffer.apply(&old_rectangle).unwrap();

        let mut start_rectangle = Rectangle::init(rectangle.x_position(), rectangle.y_position(), rectangle.width(), rectangle.height(), COLOR_DARK);
        framebuffer.copy_region_into(&mut start_rectangle).unwrap();

        assert_eq!(start_rectangle, old_rectangle);
    });
}
