#![doc = include_str!("../README.md")]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

mod ard_state_change;
mod ard_viewer_info;
mod auto_frame_update;
mod clipboard;
mod cursor;
mod display_info;
mod drag_event;
mod input_events;
mod scroll_wheel;
mod set_display;
mod set_server_scaling;

use ironvnc_core::{cast_length, check_size, Encoding, EncodingId, Error, Hint, PixelFormat, WriteCursor};

#[rustfmt::skip]
pub use display_info::{ArdDisplay, ArdDisplay2, ArdDisplayInfo, ArdDisplayInfo2, DisplayInfoPduHint};
pub use ard_state_change::{
    ArdStateChange, ArdStateChangeEvent, ArdStateChangeHint, OwnedArdStateChange, ARD_MSG_SERVER_FILE_COPY,
    ARD_MSG_SERVER_FILE_REQUEST_ID,
};
pub use ard_viewer_info::{ArdViewerInfo, ArdViewerInfoHint};
pub use auto_frame_update::ArdAutoFrameUpdate;
pub use clipboard::{
    ArdAutoPasteboard, ArdAutoPasteboardMode, ArdClipboardData, ArdClipboardFlavor, ArdClipboardHint, ArdClipboardItem,
    ArdRequestClipboard, ArdSendClipboard, ArdServerClipboardResponse, OwnedArdClipboard, OwnedArdClipboardData,
    OwnedArdClipboardFlavor, OwnedArdClipboardItem, OwnedArdServerClipboardResponse,
};
pub use cursor::{ArdCursorImageAlpha, ArdCursorPosition, CursorPduHint, OwnedArdCursorImageAlpha};
pub use drag_event::{ArdServerDragEvent, ArdServerDragEventPduHint, OwnedArdServerDragEvent};
pub use input_events::{ArdEncryptedInputEvent, ArdInputEventHint, ArdKeyEvent, ArdPointerEvent};
pub use scroll_wheel::{
    ArdScrollWheelEvent, ARD_SCROLL_WHEEL_EVENT_ID, NSEVENT_PHASE_BEGAN, NSEVENT_PHASE_CANCELLED, NSEVENT_PHASE_ENDED,
    NSEVENT_PHASE_NONE,
};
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

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArdMvs;

impl Encoding for ArdMvs {
    const ID: EncodingId = EncodingId::ARD_MVS;

    const IS_PSEUDO: bool = false;

    const TAG_LENGTH: usize = 4;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_u32(cast_length!(data.len(), "ArdMvs", "length")?);
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: Self::TAG_LENGTH);

        let (tag, _) = bytes.split_first_chunk::<{ Self::TAG_LENGTH }>().unwrap();

        // The tag only contains the length of the payload.
        let len: usize = cast_length!(u32::from_be_bytes(*tag), "ArdMvs", "length")?;

        Ok(Some(Self::TAG_LENGTH + len))
    }
}
