#![allow(dead_code)] // FIXME: Warnings because of stubbed functions and codepaths
#![allow(unused_variables)] // FIXME: Currently all stubbed, just to maintain the ABI with IronRDP WASM module

use iron_remote_desktop::RotationUnit;
use ironvnc::input::{Keysym, MouseButton, NO_SYMBOL, TouchPhase};
use smallvec::SmallVec;

#[derive(Debug, Clone)]
pub(crate) enum InputEvent {
    Key {
        is_down: bool,
        key: Keysym,
    },
    PointerMoved {
        x: u16,
        y: u16,
    },
    MouseWheelLine {
        delta_line_x: f32,
        delta_line_y: f32,
    },
    // TODO: Use this event for touchpad movements
    MouseWheelPixel {
        delta_pixel_x: f32,
        delta_pixel_y: f32,
        state: TouchPhase,
    },
    MouseButton {
        is_down: bool,
        button: MouseButton,
    },
}

#[derive(Clone)]
pub(crate) struct DeviceEvent(InputEvent);

impl iron_remote_desktop::DeviceEvent for DeviceEvent {
    fn mouse_button_pressed(button: u8) -> Self {
        Self(InputEvent::MouseButton {
            is_down: true,
            button: MouseButton::from_web_button(button).expect("`button` is expected to be a valid value"),
        })
    }

    fn mouse_button_released(button: u8) -> Self {
        Self(InputEvent::MouseButton {
            is_down: false,
            button: MouseButton::from_web_button(button).expect("`button` is expected to be a valid value"),
        })
    }

    fn mouse_move(x: u16, y: u16) -> Self {
        Self(InputEvent::PointerMoved { x, y })
    }

    fn wheel_rotations(vertical: bool, rotation_amount: i16, rotation_unit: RotationUnit) -> Self {
        const LINES_TO_PIXELS_SCALE: f32 = 50.;
        const PAGES_TO_LINES_SCALE: f32 = 38.;

        let pixels_to_lines = |pixels: f32| pixels / LINES_TO_PIXELS_SCALE;
        let pages_to_lines = |pages: f32| pages * PAGES_TO_LINES_SCALE;

        let rotation_amount = f32::from(rotation_amount);
        let rotation_amount = match rotation_unit {
            RotationUnit::Pixel => pixels_to_lines(rotation_amount),
            RotationUnit::Line => rotation_amount,
            RotationUnit::Page => pages_to_lines(rotation_amount),
        };

        let (delta_line_x, delta_line_y) = if vertical {
            (0f32, rotation_amount)
        } else {
            (rotation_amount, 0f32)
        };

        Self(InputEvent::MouseWheelLine {
            delta_line_x,
            delta_line_y,
        })
    }

    fn key_pressed(scancode: u16) -> Self {
        let key = scancode_to_keysym(scancode);
        Self(InputEvent::Key { is_down: true, key })
    }

    fn key_released(scancode: u16) -> Self {
        let key = scancode_to_keysym(scancode);
        Self(InputEvent::Key { is_down: false, key })
    }

    fn unicode_pressed(unicode: char) -> Self {
        Self(InputEvent::Key {
            is_down: true,
            key: Keysym::from_char(unicode),
        })
    }

    fn unicode_released(unicode: char) -> Self {
        Self(InputEvent::Key {
            is_down: false,
            key: Keysym::from_char(unicode),
        })
    }
}

pub(crate) struct InputTransaction(pub(crate) SmallVec<[InputEvent; 3]>);

impl iron_remote_desktop::InputTransaction for InputTransaction {
    type DeviceEvent = DeviceEvent;

    fn create() -> Self {
        Self(SmallVec::new())
    }

    fn add_event(&mut self, event: Self::DeviceEvent) {
        match event.0 {
            InputEvent::Key { key, .. } if key == NO_SYMBOL => {
                // Ignore the key event when it is the "empty keyboard symbol".
            }
            _ => self.0.push(event.0),
        }
    }
}

fn scancode_to_keysym(scancode: u16) -> Keysym {
    match scancode {
        0x0001 => Keysym::Escape,
        0x000E => Keysym::BackSpace,
        0x000F => Keysym::Tab,
        0x001C => Keysym::Return,
        0x001D => Keysym::Control_L,
        0x002A => Keysym::Shift_L,
        0x0036 => Keysym::Shift_R,
        0x0037 => Keysym::KP_Multiply,
        0x0038 => Keysym::Alt_L,
        0x003A => Keysym::Caps_Lock,
        0x003B => Keysym::F1,
        0x003C => Keysym::F2,
        0x003D => Keysym::F3,
        0x003E => Keysym::F4,
        0x003F => Keysym::F5,
        0x0040 => Keysym::F6,
        0x0041 => Keysym::F7,
        0x0042 => Keysym::F8,
        0x0043 => Keysym::F9,
        0x0044 => Keysym::F10,
        0x0045 => Keysym::Pause,
        0x0046 => Keysym::Scroll_Lock,
        0x0047 => Keysym::KP_7,
        0x0048 => Keysym::KP_8,
        0x0049 => Keysym::KP_9,
        0x004A => Keysym::KP_Subtract,
        0x004B => Keysym::KP_4,
        0x004C => Keysym::KP_5,
        0x004D => Keysym::KP_6,
        0x004E => Keysym::KP_Add,
        0x004F => Keysym::KP_1,
        0x0050 => Keysym::KP_2,
        0x0051 => Keysym::KP_3,
        0x0052 => Keysym::KP_0,
        0x0053 => Keysym::KP_Decimal,
        0x0054 => Keysym::Print,
        0x0057 => Keysym::F11,
        0x0058 => Keysym::F12,
        0x0059 => Keysym::KP_Equal,
        0x0064 => Keysym::F13,
        0x0065 => Keysym::F14,
        0x0066 => Keysym::F15,
        0x0067 => Keysym::F16,
        0x0068 => Keysym::F17,
        0x0069 => Keysym::F18,
        0x006A => Keysym::F19,
        0x006B => Keysym::F20,
        0x006C => Keysym::F21,
        0x006D => Keysym::F22,
        0x006E => Keysym::F23,
        0x0070 => Keysym::Kana_Lock,
        0x0076 => Keysym::F24,
        0x007E => Keysym::KP_Decimal,
        0xE008 => Keysym::Undo,
        0xE00A => Keysym::XF86_Paste,
        0xE010 => Keysym::XF86_AudioPrev,
        0xE017 => Keysym::XF86_Cut,
        0xE018 => Keysym::XF86_Copy,
        0xE019 => Keysym::XF86_AudioNext,
        0xE01C => Keysym::KP_Enter,
        0xE01D => Keysym::Control_R,
        0xE020 => Keysym::XF86_AudioMute,
        0xE022 => Keysym::XF86_AudioPlay,
        0xE024 => Keysym::XF86_Stop,
        0xE02C => Keysym::XF86_Eject,
        0xE02E => Keysym::XF86_AudioLowerVolume,
        0xE030 => Keysym::XF86_AudioRaiseVolume,
        0xE032 => Keysym::XF86_HomePage,
        0xE035 => Keysym::KP_Divide,
        0xE037 => Keysym::Print,
        0xE038 => Keysym::Alt_R,
        0xE03B => Keysym::Help,
        0xE045 => Keysym::Num_Lock,
        0xE046 => Keysym::Pause,
        0xE047 => Keysym::Home,
        0xE048 => Keysym::Up,
        0xE049 => Keysym::Page_Up,
        0xE04B => Keysym::Left,
        0xE04D => Keysym::Right,
        0xE04F => Keysym::End,
        0xE050 => Keysym::Down,
        0xE051 => Keysym::Page_Down,
        0xE052 => Keysym::Insert,
        0xE053 => Keysym::Delete,
        0xE05B => Keysym::Meta_L,
        0xE05C => Keysym::Meta_R,
        0xE05D => Keysym::Menu,
        0xE05E => Keysym::XF86_PowerOff,
        0xE05F => Keysym::XF86_Sleep,
        0xE063 => Keysym::XF86_WakeUp,
        0xE065 => Keysym::XF86_Search,
        0xE066 => Keysym::XF86_Favorites,
        0xE067 => Keysym::XF86_Refresh,
        0xE068 => Keysym::XF86_Stop,
        0xE069 => Keysym::XF86_Forward,
        0xE06A => Keysym::XF86_Back,
        0xE06C => Keysym::XF86_Mail,
        _ => NO_SYMBOL,
    }
}
