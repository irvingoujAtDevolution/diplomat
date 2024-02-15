#![allow(dead_code)] // FIXME: Warnings because of stubbed functions and codepaths
#![allow(unused_variables)] // FIXME: Currently all stubbed, just to maintain the ABI with IronRDP WASM module

use ironvnc::input::{Keysym, MouseButton, TouchPhase};
use smallvec::SmallVec;
use wasm_bindgen::prelude::*;

#[derive(Debug, Clone)]
pub enum InputEvent {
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

#[wasm_bindgen]
#[derive(Clone)]
pub struct DeviceEvent(InputEvent);

#[wasm_bindgen]
impl DeviceEvent {
    pub fn new_mouse_button_pressed(button: u8) -> Self {
        Self(InputEvent::MouseButton {
            is_down: true,
            button: MouseButton::from_web_button(button).unwrap(),
        })
    }

    pub fn new_mouse_button_released(button: u8) -> Self {
        Self(InputEvent::MouseButton {
            is_down: false,
            button: MouseButton::from_web_button(button).unwrap(),
        })
    }

    pub fn new_mouse_move(x: u16, y: u16) -> Self {
        Self(InputEvent::PointerMoved { x, y })
    }

    pub fn new_wheel_rotations(vertical: bool, rotation_units: i16) -> Self {
        let (delta_line_x, delta_line_y) = if vertical {
            (0f32, f32::from(rotation_units))
        } else {
            (f32::from(rotation_units), 0f32)
        };

        Self(InputEvent::MouseWheelLine {
            delta_line_x,
            delta_line_y,
        })
    }

    pub fn new_key_pressed(scancode: u16) -> Self {
        todo!()
    }

    pub fn new_key_released(scancode: u16) -> Self {
        todo!()
    }

    pub fn new_unicode_pressed(character: char) -> Self {
        todo!()
    }

    pub fn new_unicode_released(character: char) -> Self {
        todo!()
    }
}

#[wasm_bindgen]
pub struct InputTransaction(pub(crate) SmallVec<[InputEvent; 3]>);

#[wasm_bindgen]
impl InputTransaction {
    pub fn new() -> Self {
        Self(SmallVec::new())
    }

    pub fn add_event(&mut self, event: DeviceEvent) {
        self.0.push(event.0);
    }
}
