use ironvnc::ard_impl::{
    ArdLookupAction, ArdMagnifyAction, ArdPageSwipeAction, ArdRotationAction, ArdScrollWheelAction,
    ArdSessionVisibilityAction, ArdSetDisplayAction, ArdSetServerScalingAction,
};
use ironvnc::rfc6143_impl::{
    CutTextAction, KeyAction, MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction,
};

#[diplomat::bridge]
pub mod ffi {

    use super::ActionInner;
    use crate::input::ffi::{Key, MouseButton, TouchPhase};

    #[diplomat::opaque_mut]
    pub struct Action(pub Option<ActionInner>);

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

        /// Send a mouse-wheel action in units of lines. The ARD session preset
        /// transparently converts this into an `ArdScrollWheelEvent` on the wire when
        /// the negotiated protocol is ARD; under RFC 6143 it produces the standard
        /// button-4/5/6/7 click sequence.
        pub fn mouse_wheel(delta_line_x: f32, delta_line_y: f32) -> Box<Action> {
            Box::new(Action(Some(ActionInner::MouseWheel(
                ironvnc::rfc6143_impl::MouseWheelAction {
                    delta_line_x,
                    delta_line_y,
                },
            ))))
        }

        /// Send a high-resolution touchpad/scroll action in units of pixels, with an
        /// explicit phase. Like `mouse_wheel`, this is dispatched to the ARD-specific
        /// handler when an ARD session is active.
        pub fn touch_wheel(delta_pixel_x: f32, delta_pixel_y: f32, state: TouchPhase) -> Box<Action> {
            Box::new(Action(Some(ActionInner::TouchWheel(
                ironvnc::rfc6143_impl::TouchWheelAction {
                    delta_pixel_x,
                    delta_pixel_y,
                    state: state.into(),
                },
            ))))
        }

        /// Switch the active ARD display (only meaningful on multi-monitor ARD hosts).
        pub fn set_ard_display(display_id: u32) -> Box<Action> {
            Box::new(Action(Some(ActionInner::SetArdDisplay(
                ironvnc::ard_impl::ArdSetDisplayAction { display_id },
            ))))
        }

        /// Request server-side framebuffer scaling on an ARD host. `scaling_factor`
        /// less than 1.0 reduces the resolution sent over the wire.
        pub fn set_ard_server_scaling(scaling_factor: f64) -> Box<Action> {
            Box::new(Action(Some(ActionInner::SetArdServerScaling(
                ironvnc::ard_impl::ArdSetServerScalingAction { scaling_factor },
            ))))
        }

        /// Send an ARD magnification gesture. The cursor position is taken from the session's tracked pointer state.
        pub fn ard_magnify(scale_factor: f64) -> Box<Action> {
            Box::new(Action(Some(ActionInner::ArdMagnify(super::ArdMagnifyAction {
                scale_factor,
            }))))
        }

        /// Send an ARD rotation gesture. The cursor position is taken from the session's tracked pointer state.
        pub fn ard_rotation(rotation: f64) -> Box<Action> {
            Box::new(Action(Some(ActionInner::ArdRotation(super::ArdRotationAction {
                rotation,
            }))))
        }

        /// Send an ARD page-swipe gesture. The cursor position is taken from the session's tracked pointer state.
        #[expect(clippy::too_many_arguments, reason = "mirrors the PDU one-to-one")]
        pub fn ard_page_swipe(
            motion: u32,
            swipe_mask: u32,
            progress: f32,
            position_x: f32,
            position_y: f32,
            velocity_x: f32,
            velocity_y: f32,
            velocity_z: f32,
            flag_bits: u32,
            flavor: u32,
        ) -> Box<Action> {
            Box::new(Action(Some(ActionInner::ArdPageSwipe(super::ArdPageSwipeAction {
                motion,
                swipe_mask,
                progress,
                position_x,
                position_y,
                velocity_x,
                velocity_y,
                velocity_z,
                flag_bits,
                flavor,
            }))))
        }

        /// Send an ARD lookup gesture at the session's tracked pointer position.
        pub fn ard_lookup() -> Box<Action> {
            Box::new(Action(Some(ActionInner::ArdLookup(super::ArdLookupAction))))
        }

        /// Show or hide the ARD host's local session. A hidden session displays `text` to the
        /// local user.
        pub fn set_ard_session_visibility(show: bool, text: &str) -> Box<Action> {
            Box::new(Action(Some(ActionInner::ArdSessionVisibility(
                ironvnc::ard_impl::ArdSessionVisibilityAction {
                    show,
                    text: text.to_owned(),
                },
            ))))
        }

        /// Hide the ARD host's local session and display a lock message.
        pub fn lock_ard_screen(text: &str) -> Box<Action> {
            Box::new(Action(Some(ActionInner::ArdSessionVisibility(
                ironvnc::ard_impl::ArdSessionVisibilityAction::lock(text.to_owned()),
            ))))
        }

        /// Show the ARD host's local session after it was locked.
        pub fn unlock_ard_screen() -> Box<Action> {
            Box::new(Action(Some(ActionInner::ArdSessionVisibility(
                ironvnc::ard_impl::ArdSessionVisibilityAction::unlock(),
            ))))
        }

        /// ARD-specific scroll-wheel action that mirrors the wire `ArdScrollWheelEvent`
        /// PDU field-for-field. Intended for Cocoa-side consumers that have an `NSEvent`
        /// in hand and want to forward every dimension (precise pixel deltas, phase,
        /// momentum phase, scroll count, flags) directly. `delta_*` are rounded line
        /// deltas; `point_delta_*` are typically `NSEvent.scrollingDeltaX/Y` reinterpreted
        /// as `f32::to_bits`; `scroll_phase` / `momentum_phase` are `NSEventPhase.rawValue`.
        /// The cursor position is taken from the session's tracked pointer state.
        #[expect(clippy::too_many_arguments, reason = "mirrors the PDU one-to-one")]
        pub fn ard_scroll_wheel(
            delta_x: i16,
            delta_y: i16,
            delta_z: i16,
            fixed_delta_x: u32,
            fixed_delta_y: u32,
            fixed_delta_z: u32,
            point_delta_x: u32,
            point_delta_y: u32,
            point_delta_z: u32,
            scroll_phase: u32,
            momentum_phase: u32,
            scroll_count: u32,
            flags: u32,
        ) -> Box<Action> {
            Box::new(Action(Some(ActionInner::ArdScrollWheel(
                ironvnc::ard_impl::ArdScrollWheelAction {
                    delta_x,
                    delta_y,
                    delta_z,
                    fixed_delta_x,
                    fixed_delta_y,
                    fixed_delta_z,
                    point_delta_x,
                    point_delta_y,
                    point_delta_z,
                    scroll_phase,
                    momentum_phase,
                    scroll_count,
                    flags,
                },
            ))))
        }

        /// Send a text clipboard payload to the server (client → server direction).
        ///
        /// Wraps the RFC 6143 `CutTextAction`, which the ARD preset overrides with
        /// its own UTF-8-aware compressed-clipboard PDU (Apple's `com.apple.ostype` /
        /// `utf8` flavor). On non-ARD servers the action falls back to the legacy
        /// `ClientCutText` PDU, which is ISO-8859-1 by spec — characters outside that
        /// range may be clobbered by the receiving server. ASCII round-trips cleanly
        /// on both paths.
        pub fn send_clipboard_text(text: &str) -> Box<Action> {
            Box::new(Action(Some(ActionInner::CutText(
                ironvnc::rfc6143_impl::CutTextAction { text: text.to_owned() },
            ))))
        }
    }
}

pub enum ActionInner {
    SetDesktopSizeAction(ironvnc::session::SetDesktopSizeAction),
    Key(KeyAction),
    PointerMoved(MovePointerAction),
    MouseButton(MouseButtonAction),
    MouseWheel(MouseWheelAction),
    TouchWheel(TouchWheelAction),
    SetArdDisplay(ArdSetDisplayAction),
    SetArdServerScaling(ArdSetServerScalingAction),
    ArdMagnify(ArdMagnifyAction),
    ArdRotation(ArdRotationAction),
    ArdPageSwipe(ArdPageSwipeAction),
    ArdLookup(ArdLookupAction),
    ArdSessionVisibility(ArdSessionVisibilityAction),
    ArdScrollWheel(ArdScrollWheelAction),
    CutText(CutTextAction),
    ArdAvcNewVideoPacket(ironvnc::ard_avc_impl::ArdAvcNewVideoPacketAction),
    ArdAvcNewAudioPacket(ironvnc::ard_avc_impl::ArdAvcNewAudioPacketAction),
}
