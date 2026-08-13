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
mod encryption;
mod gesture;
mod input_events;
mod scroll_wheel;
mod server_init;
mod session_select;
mod session_visibility;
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
pub use encryption::ArdEncryptionHint;
pub use encryption::client_encryption::{ArdClientEncryption, ArdClientEncryptionCommand};
pub use encryption::encrypted_message::{
    ArdEncryptedMessage, ArdEncryptedMessageBody, OwnedArdEncryptedMessage, OwnedArdEncryptedMessageBody,
};
pub use encryption::server_encryption::{ArdServerEncryption, ArdServerEncryptionCommand};
pub use gesture::{ArdLookupEvent, ArdMagnifyEvent, ArdPageSwipeEvent, ArdRotationEvent};
pub use input_events::{ArdEncryptedInputEvent, ArdInputEventHint, ArdKeyEvent, ArdPointerEvent};
pub use scroll_wheel::{
    ARD_SCROLL_WHEEL_EVENT_ID, ArdScrollWheelEvent, NSEVENT_PHASE_BEGAN, NSEVENT_PHASE_CANCELLED, NSEVENT_PHASE_ENDED,
    NSEVENT_PHASE_NONE,
};
pub use server_init::{ArdServerInit, ArdServerInitHint, OwnedArdServerInit};
pub use session_select::{
    ARD_SESSION_SELECT_INFO, ArdSessionSelect, ArdSessionSelectInfo, ArdSessionSelectInfoHint,
    ArdSessionSelectResponse, ArdSessionSelectResponseHint, ArdSessionTarget, OwnedArdSessionSelectInfo,
};
pub use session_visibility::{ArdSessionVisibility, OwnedArdSessionVisibility};
pub use set_display::ArdSetDisplay;
pub use set_server_scaling::ArdSetServerScaling;

pub(crate) const ARD_MSG_GESTURE_EVENT_ID: u8 = 23;
pub const ARD_GESTURE_EVENT_MAGNIFY_ID: u16 = 3;
pub const ARD_GESTURE_EVENT_ROTATION_ID: u16 = 5;
pub const ARD_GESTURE_EVENT_PAGE_SWIPE_ID: u16 = 6;
pub const ARD_GESTURE_EVENT_LOOKUP_ID: u16 = 7;

#[derive(Debug)]
pub enum ArdClientPduHint {
    ArdAutoFrameUpdate,
    ArdLookupEvent,
    ArdMagnifyEvent,
    ArdPageSwipeEvent,
    ArdRotationEvent,
    ArdSessionVisibility,
    ArdSetDisplay,
    ArdScrollWheelEvent,
    ArdSetServerScaling,
}

impl Hint for ArdClientPduHint {
    fn as_str(&self) -> &'static str {
        match &self {
            ArdClientPduHint::ArdAutoFrameUpdate => "ArdAutoFrameUpdate",
            ArdClientPduHint::ArdLookupEvent => "ArdLookupEvent",
            ArdClientPduHint::ArdMagnifyEvent => "ArdMagnifyEvent",
            ArdClientPduHint::ArdPageSwipeEvent => "ArdPageSwipeEvent",
            ArdClientPduHint::ArdRotationEvent => "ArdRotationEvent",
            ArdClientPduHint::ArdSessionVisibility => "ArdSessionVisibility",
            ArdClientPduHint::ArdSetDisplay => "ArdSetDisplay",
            ArdClientPduHint::ArdScrollWheelEvent => "ArdScrollWheelEvent",
            ArdClientPduHint::ArdSetServerScaling => "ArdSetServerScaling",
        }
    }
}
