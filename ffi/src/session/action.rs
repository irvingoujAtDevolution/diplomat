use ironvnc::rfc6143_impl::{KeyAction, MovePointerAction};

#[diplomat::bridge]
pub mod ffi {

    use super::ActionInner;

    #[diplomat::opaque]
    pub struct Action(pub Option<super::ActionInner>);

    impl Action {
        pub fn set_desktop_size(width: u16, height: u16, flags: u32) -> Box<Action> {
            Box::new(Action(Some(ActionInner::SetDesktopSizeAction(
                ironvnc::session::SetDesktopSizeAction { width, height, flags },
            ))))
        }

        pub fn key(is_down: bool, key: u32) -> Box<Action> {
            Box::new(Action(Some(ActionInner::Key(ironvnc::rfc6143_impl::KeyAction {
                is_down,
                key: ironvnc::input::Keysym::new(key),
            }))))
        }

        pub fn pointer_moved(x: u16, y: u16) -> Box<Action> {
            Box::new(Action(Some(ActionInner::PointerMoved(
                ironvnc::rfc6143_impl::MovePointerAction { x, y },
            ))))
        }
    }
}

pub enum ActionInner {
    SetDesktopSizeAction(ironvnc::session::SetDesktopSizeAction),
    Key(KeyAction),
    PointerMoved(MovePointerAction),
}
