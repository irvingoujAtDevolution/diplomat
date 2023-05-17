use ironvnc_session::framebuffer::{Color, Rectangle};
use ironvnc_session_generators::encoding::framebuffer_with_rectangle;
use proptest::proptest;

#[test]
fn framebuffer_apply() {
    proptest!(|((rectangle, mut framebuffer) in framebuffer_with_rectangle())| {
        let mut old_rectangle = Rectangle::init(rectangle.x_position(), rectangle.y_position(), rectangle.width(), rectangle.height(), Color::DARK);
        framebuffer.get_rectangle(&mut old_rectangle).unwrap();

        framebuffer.apply(&rectangle).unwrap();

        let mut new_rectangle = Rectangle::init(rectangle.x_position(), rectangle.y_position(), rectangle.width(), rectangle.height(), Color::DARK);
        framebuffer.get_rectangle(&mut new_rectangle).unwrap();

        assert_eq!(new_rectangle, rectangle);

        framebuffer.apply(&old_rectangle).unwrap();

        let mut start_rectangle = Rectangle::init(rectangle.x_position(), rectangle.y_position(), rectangle.width(), rectangle.height(), Color::DARK);
        framebuffer.get_rectangle(&mut start_rectangle).unwrap();

        assert_eq!(start_rectangle, old_rectangle);
    });
}
