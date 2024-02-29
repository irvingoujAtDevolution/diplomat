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
mod transaction;

use std::collections::BTreeMap;

use anyhow::Context;
use ironvnc::core::VncString;
use ironvnc::rfc6143_pdu::clipboard::{ActionsFlags, ExtendedClipboard, VncClipboard};
pub(crate) use transaction::ClipboardTransaction;
use wasm_bindgen::prelude::*;

use crate::session::UiEvent;

/// Callbacks, required to interact with JS code from within the backend.
pub(crate) struct JsClipboardCallbacks {
    pub(crate) on_remote_clipboard_changed: js_sys::Function,
    pub(crate) on_force_clipboard_update: js_sys::Function,
    pub(crate) on_remote_received_format_list: Option<js_sys::Function>,
}

trait VncClipboardBackendImpl {
    fn on_process_clipboard_pdu(&mut self, ctx: &mut VncWebClipboardCtx, pdu: VncClipboard<'_>) -> anyhow::Result<()>;
    fn on_local_clipboard_changed(
        &mut self,
        ctx: &mut VncWebClipboardCtx,
        transaction: ClipboardTransaction,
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

    pub fn on_process_clipboard_pdu(&mut self, pdu: VncClipboard<'_>) -> anyhow::Result<()> {
        if !self.is_upgraded && matches!(pdu, VncClipboard::Extended(ExtendedClipboard::Capabilities { .. })) {
            // Upgrade clipboard to extended mode
            self.backend_impl = Box::new(extended::ExtendedClipboardBackend {
                server_actions: ActionsFlags::empty(),
                server_formats_limits: BTreeMap::new(),
            });
        }

        self.backend_impl.on_process_clipboard_pdu(&mut self.ctx, pdu)
    }

    pub fn on_local_clipboard_changed(&mut self, transaction: ClipboardTransaction) -> anyhow::Result<()> {
        self.backend_impl.on_local_clipboard_changed(&mut self.ctx, transaction)
    }
}

/// Context required both for text-only and extended clipboard backends to operate
struct VncWebClipboardCtx {
    local_clipboard: Option<ClipboardTransaction>,
    input_channel: async_channel::Sender<UiEvent>,
    js_callbacks: JsClipboardCallbacks,
}

impl VncWebClipboardCtx {
    fn on_remote_clipboard_changed(&self, transaction: ClipboardTransaction) {
        self.js_callbacks
            .on_remote_clipboard_changed
            .call1(&JsValue::NULL, &JsValue::from(transaction))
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
            .try_send(UiEvent::SendClipboardPdu(VncClipboard::Text(text)))
            .context("Failed to send text clipboard pdu")
    }

    fn send_extended_clipboard_pdu(&self, pdu: ExtendedClipboard<'static>) -> anyhow::Result<()> {
        self.input_channel
            .try_send(UiEvent::SendClipboardPdu(VncClipboard::Extended(pdu)))
            .context("Failed to send extended clipboard pdu")
    }
}
