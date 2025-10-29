#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

mod ard_state_change;
mod ard_viewer_info;
mod auto_frame_update;
mod client_init;
mod clipboard;
mod cursor;
mod display_info;
mod drag_event;
mod encoding;
mod input_events;
mod scroll_wheel;
mod server_init;
mod set_display;
mod set_server_scaling;

use ironvnc_core::Hint;

#[rustfmt::skip]
pub use display_info::{ArdDisplay, ArdDisplay2, ArdDisplayInfo, ArdDisplayInfo2, DisplayInfoPduHint};
pub use ard_state_change::{
    ARD_MSG_SERVER_FILE_COPY, ARD_MSG_SERVER_FILE_REQUEST_ID, ArdStateChange, ArdStateChangeEvent, ArdStateChangeHint,
    OwnedArdStateChange,
};
pub use ard_viewer_info::{ArdViewerInfo, ArdViewerInfoHint};
pub use auto_frame_update::ArdAutoFrameUpdate;
pub use client_init::{ArdClientInit, ArdClientInitFlags, ArdClientInitHint};
pub use clipboard::{
    ArdAutoPasteboard, ArdAutoPasteboardMode, ArdClipboardData, ArdClipboardFlavor, ArdClipboardHint, ArdClipboardItem,
    ArdRequestClipboard, ArdSendClipboard, ArdServerClipboardResponse, OwnedArdClipboard, OwnedArdClipboardData,
    OwnedArdClipboardFlavor, OwnedArdClipboardItem, OwnedArdServerClipboardResponse,
};
pub use cursor::{ArdCursorImageAlpha, ArdCursorPosition, CursorPduHint, OwnedArdCursorImageAlpha};
pub use drag_event::{ArdServerDragEvent, ArdServerDragEventPduHint, OwnedArdServerDragEvent};
pub use encoding::{ArdMvs, Zlib16Gray, ZlibHalftone, ZlibThousands};
pub use input_events::{ArdEncryptedInputEvent, ArdInputEventHint, ArdKeyEvent, ArdPointerEvent};
pub use scroll_wheel::{
    ARD_SCROLL_WHEEL_EVENT_ID, ArdScrollWheelEvent, NSEVENT_PHASE_BEGAN, NSEVENT_PHASE_CANCELLED, NSEVENT_PHASE_ENDED,
    NSEVENT_PHASE_NONE,
};
pub use server_init::{ArdServerInit, ArdServerInitHint, OwnedArdServerInit};
pub use set_display::ArdSetDisplay;
pub use set_server_scaling::ArdSetServerScaling;

#[derive(Debug)]
pub enum ArdClientPduHint {
    ArdAutoFrameUpdate,
    ArdSetDisplay,
    ArdScrollWheelEvent,
    ArdSetServerScaling,
}

impl Hint for ArdClientPduHint {
    fn as_str(&self) -> &'static str {
        match &self {
            ArdClientPduHint::ArdAutoFrameUpdate => "ArdAutoFrameUpdate",
            ArdClientPduHint::ArdSetDisplay => "ArdSetDisplay",
            ArdClientPduHint::ArdScrollWheelEvent => "ArdScrollWheelEvent",
            ArdClientPduHint::ArdSetServerScaling => "ArdSetServerScaling",
        }
    }
}
