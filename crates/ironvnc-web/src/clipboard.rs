#![allow(unused_variables)] // FIXME: Currently all stubbed, just to maintain the ABI with IronRDP WASM module

use wasm_bindgen::prelude::*;

/// Object which represents complete clipboard transaction with multiple MIME types.
#[wasm_bindgen]
#[derive(Debug, Default, Clone)]
pub struct ClipboardTransaction {}

#[wasm_bindgen]
impl ClipboardTransaction {
    pub fn new() -> Self {
        Self {}
    }

    pub fn add_content(&mut self, content: ClipboardContent) {}

    pub fn is_empty(&self) -> bool {
        true
    }

    #[wasm_bindgen(js_name = content)]
    pub fn js_contents(&self) -> js_sys::Array {
        js_sys::Array::new()
    }
}

/// Object which represents single clipboard format represented standard MIME type.
#[wasm_bindgen]
#[derive(Debug, Clone)]
pub struct ClipboardContent {}

#[wasm_bindgen]
impl ClipboardContent {
    pub fn new_text(mime_type: &str, text: &str) -> Self {
        Self {}
    }

    pub fn new_binary(mime_type: &str, binary: &[u8]) -> Self {
        Self {}
    }

    #[wasm_bindgen(js_name = mime_type)]
    pub fn js_mime_type(&self) -> String {
        "text/plain".to_owned()
    }

    #[wasm_bindgen(js_name = value)]
    pub fn js_value(&self) -> JsValue {
        JsValue::from_str("clipboard is not yet supported")
    }
}
