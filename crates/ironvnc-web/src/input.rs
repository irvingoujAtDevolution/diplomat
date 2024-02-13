#![allow(unused_variables)] // FIXME: Currently all stubbed, just to maintain the ABI with IronRDP WASM module

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
#[derive(Clone)]
pub struct DeviceEvent();

#[wasm_bindgen]
impl DeviceEvent {
    pub fn new_mouse_button_pressed(button: u8) -> Self {
        Self()
    }

    pub fn new_mouse_button_released(button: u8) -> Self {
        Self()
    }

    pub fn new_mouse_move(x: u16, y: u16) -> Self {
        Self()
    }

    pub fn new_wheel_rotations(vertical: bool, rotation_units: i16) -> Self {
        Self()
    }

    pub fn new_key_pressed(scancode: u16) -> Self {
        Self()
    }

    pub fn new_key_released(scancode: u16) -> Self {
        Self()
    }

    pub fn new_unicode_pressed(character: char) -> Self {
        Self()
    }

    pub fn new_unicode_released(character: char) -> Self {
        Self()
    }
}

#[wasm_bindgen]
pub struct InputTransaction();

#[wasm_bindgen]
impl InputTransaction {
    pub fn new() -> Self {
        Self()
    }

    pub fn add_event(&mut self, event: DeviceEvent) {}
}
