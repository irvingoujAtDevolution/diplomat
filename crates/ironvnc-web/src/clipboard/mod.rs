//! This module implements browser-based clipboard backend for VNC
//!
//! # Implementation notes
//!
//! A catch with web browsers, is that there is no support for delayed clipboard rendering.
//! We can’t know which format will be requested by the target application ultimately.
//! Because of that, we need to fetch optimistically all available formats.
//!
//! For instance, we query both "text/plain" and "text/html". Indeed, depending on the
//! target application in which the user performs the paste operation, either one could be
//! requested: when pasting into notepad, which does not support "text/html", "text/plain"
//! will be requested, and when pasting into WordPad, "text/html" will be requested.

mod extended;
mod format;
mod text_only;

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Context;
use ironvnc::core::VncString;
use ironvnc_clipboard_types::{Clipboard, ExtendedClipboard};
use wasm_bindgen::prelude::*;

use crate::session::UiEvent;

/// Callbacks, required to interact with JS code from within the backend.
pub(crate) struct JsClipboardCallbacks {
    pub(crate) on_remote_clipboard_changed: js_sys::Function,
    pub(crate) on_force_clipboard_update: js_sys::Function,
    pub(crate) on_remote_received_format_list: Option<js_sys::Function>,
}

trait VncClipboardBackendImpl {
    fn on_process_clipboard_pdu(&mut self, ctx: &mut VncWebClipboardCtx, pdu: Clipboard) -> anyhow::Result<()>;
    fn on_local_clipboard_changed(
        &mut self,
        ctx: &mut VncWebClipboardCtx,
        clipboard_data: ClipboardData,
    ) -> anyhow::Result<()>;
}

/// VNC clipboard implementation for web.
///
/// Web component should call [`VncWebClipboard::on_process_clipboard_pdu`] when it receives a clipboard
/// message from the server, and [`VncWebClipboard::on_local_clipboard_changed`] when the local clipboard
/// has changed. Additionally, [`JsClipboardCallbacks`] callbacks should be provided on the JS side.
///
/// This clipboard implementation will also send [`UiEvent::SendClipboardPdu`] events, in response
/// to which the web component should always send the `CutText` action to the server.
pub struct VncWebClipboard {
    backend_impl: Box<dyn VncClipboardBackendImpl>,
    is_upgraded: bool,
    ctx: VncWebClipboardCtx,
}

impl VncWebClipboard {
    pub fn new(js_callbacks: JsClipboardCallbacks, input_channel: async_channel::Sender<UiEvent>) -> Self {
        Self {
            backend_impl: Box::new(text_only::TextOnlyClipboardBackend),
            is_upgraded: false,
            ctx: VncWebClipboardCtx {
                input_channel,
                js_callbacks,
                local_clipboard: None,
            },
        }
    }

    pub fn on_process_clipboard_pdu(&mut self, pdu: Clipboard) -> anyhow::Result<()> {
        if !self.is_upgraded && matches!(pdu, Clipboard::Extended(ExtendedClipboard::Capabilities { .. })) {
            // Upgrade clipboard to extended mode
            self.backend_impl = Box::new(extended::ExtendedClipboardBackend {
                server_actions: BTreeSet::new(),
                server_formats_limits: BTreeMap::new(),
            });
        }

        self.backend_impl.on_process_clipboard_pdu(&mut self.ctx, pdu)
    }

    pub fn on_local_clipboard_changed(&mut self, clipboard_data: ClipboardData) -> anyhow::Result<()> {
        self.backend_impl
            .on_local_clipboard_changed(&mut self.ctx, clipboard_data)
    }
}

/// Context required both for text-only and extended clipboard backends to operate
struct VncWebClipboardCtx {
    local_clipboard: Option<ClipboardData>,
    input_channel: async_channel::Sender<UiEvent>,
    js_callbacks: JsClipboardCallbacks,
}

impl VncWebClipboardCtx {
    fn on_remote_clipboard_changed(&self, clipboard_data: ClipboardData) {
        self.js_callbacks
            .on_remote_clipboard_changed
            .call1(
                &JsValue::NULL,
                &JsValue::from(crate::wasm_bridge::ClipboardData::from(clipboard_data)),
            )
            .expect("BUG: Failed to call `on_remote_clipboard_changed` JS callback");
    }

    fn on_remote_received_format_list(&self) {
        if let Some(callback) = self.js_callbacks.on_remote_received_format_list.as_ref() {
            callback
                .call0(&JsValue::NULL)
                .expect("BUG: Failed to call `on_remote_received_format_list` JS callback");
        }
    }

    fn on_force_clipboard_update(&self) {
        self.js_callbacks
            .on_force_clipboard_update
            .call0(&JsValue::NULL)
            .expect("BUG: Failed to call `on_force_clipboard_update` JS callback");
    }

    fn send_text_clipboard_pdu(&self, text: VncString) -> anyhow::Result<()> {
        self.input_channel
            .try_send(UiEvent::SendClipboardPdu(Clipboard::new_text(String::from_utf8(
                text.into_bytes(),
            )?)))
            .context("Failed to send text clipboard pdu")
    }

    fn send_extended_clipboard_pdu(&self, pdu: Clipboard) -> anyhow::Result<()> {
        self.input_channel
            .try_send(UiEvent::SendClipboardPdu(pdu))
            .context("Failed to send extended clipboard pdu")
    }
}

/// Object which represents complete clipboard transaction with multiple MIME types.
#[derive(Debug, Default, Clone)]
pub(crate) struct ClipboardData {
    items: Vec<ClipboardItem>,
}

impl ClipboardData {
    pub(crate) fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub(crate) fn add(&mut self, item: ClipboardItem) {
        self.items.push(item);
    }

    pub(crate) fn items(&self) -> &[ClipboardItem] {
        &self.items
    }
}

impl iron_remote_desktop::ClipboardData for ClipboardData {
    type Item = ClipboardItem;

    fn create() -> Self {
        Self::new()
    }

    fn add_text(&mut self, mime_type: &str, text: &str) {
        self.items.push(ClipboardItem {
            mime_type: mime_type.to_owned(),
            value: ClipboardItemValue::Text(text.to_owned()),
        })
    }

    fn add_binary(&mut self, mime_type: &str, binary: &[u8]) {
        self.items.push(ClipboardItem {
            mime_type: mime_type.to_owned(),
            value: ClipboardItemValue::Binary(binary.to_owned()),
        })
    }

    fn items(&self) -> &[Self::Item] {
        &self.items
    }
}

impl FromIterator<ClipboardItem> for ClipboardData {
    fn from_iter<T: IntoIterator<Item = ClipboardItem>>(iter: T) -> Self {
        Self {
            items: iter.into_iter().collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum ClipboardItemValue {
    Text(String),
    Binary(Vec<u8>),
}

impl ClipboardItemValue {
    pub(crate) fn as_bytes(&self) -> &[u8] {
        match self {
            ClipboardItemValue::Text(text) => text.as_bytes(),
            ClipboardItemValue::Binary(binary) => binary.as_slice(),
        }
    }
}

/// Object which represents single clipboard format represented standard MIME type.
#[derive(Debug, Clone)]
pub(crate) struct ClipboardItem {
    pub(crate) mime_type: String,
    pub(crate) value: ClipboardItemValue,
}

impl ClipboardItem {
    pub(crate) fn new_text(mime_type: impl Into<String>, text: String) -> Self {
        Self {
            mime_type: mime_type.into(),
            value: ClipboardItemValue::Text(text),
        }
    }

    pub(crate) fn new_binary(mime_type: impl Into<String>, payload: Vec<u8>) -> Self {
        Self {
            mime_type: mime_type.into(),
            value: ClipboardItemValue::Binary(payload),
        }
    }
}

impl iron_remote_desktop::ClipboardItem for ClipboardItem {
    fn mime_type(&self) -> &str {
        &self.mime_type
    }

    #[allow(refining_impl_trait)]
    fn value(&self) -> JsValue {
        match &self.value {
            ClipboardItemValue::Text(text) => JsValue::from_str(text),
            ClipboardItemValue::Binary(binary) => JsValue::from(js_sys::Uint8Array::from(binary.as_slice())),
        }
    }
}
