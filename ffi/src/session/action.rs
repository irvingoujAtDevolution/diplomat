use ironvnc::rfc6143_impl::{KeyAction, MouseButtonAction, MovePointerAction};

#[diplomat::bridge]
pub mod ffi {

    use super::ActionInner;
    use crate::input::ffi::{Key, MouseButton};

    #[diplomat::opaque]
    pub struct Action(pub Option<super::ActionInner>);

    impl Action {
        pub fn set_desktop_size(width: u16, height: u16, flags: u32) -> Box<Action> {
            Box::new(Action(Some(ActionInner::SetDesktopSizeAction(
                ironvnc::session::SetDesktopSizeAction { width, height, flags },
            ))))
        }

        pub fn key(is_down: bool, key: &Key) -> Box<Action> {
            Box::new(Action(Some(ActionInner::Key(ironvnc::rfc6143_impl::KeyAction {
                is_down,
                key: key.keysym,
            }))))
        }

        pub fn pointer_moved(x: u16, y: u16) -> Box<Action> {
            Box::new(Action(Some(ActionInner::PointerMoved(
                ironvnc::rfc6143_impl::MovePointerAction { x, y },
            ))))
        }

        pub fn mouse_button(is_down: bool, button: MouseButton) -> Box<Action> {
            Box::new(Action(Some(ActionInner::MouseButton(
                ironvnc::rfc6143_impl::MouseButtonAction {
                    button: button.into(),
                    is_down,
                },
            ))))
        }
    }
}

pub enum ActionInner {
    SetDesktopSizeAction(ironvnc::session::SetDesktopSizeAction),
    Key(KeyAction),
    PointerMoved(MovePointerAction),
    MouseButton(MouseButtonAction),
}
