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

use ironvnc_core::{
    cast_length, check_fixed_part_size, check_size, ensure_size, impl_pdu_pod, ClientPdu, Decode, Encode, Encoding,
    EncodingId, Error, FindLength, GetHint, Hint, PixelFormat, ReadCursor, TypeTag as _, WriteCursor,
};

#[rustfmt::skip]
pub use display_info::{ArdDisplay, ArdDisplay2, ArdDisplayInfo, ArdDisplayInfo2, DisplayInfoPduHint};
pub use ard_state_change::{ArdStateChange, ArdStateChangeEvent, ArdStateChangeHint, OwnedArdStateChange};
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

// TODO(@CBenoit): consider removing this type
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum ArdClientMessage {
    ArdAutoFrameUpdate(ArdAutoFrameUpdate),
    ArdSetDisplay(ArdSetDisplay),
    ArdScrollWheelEvent(ArdScrollWheelEvent),
    ArdSetServerScaling(ArdSetServerScaling),
}

impl_pdu_pod!(ArdClientMessage);

impl ClientPdu for ArdClientMessage {}

impl GetHint for ArdClientMessage {
    fn hint(&self) -> &'static dyn Hint {
        match self {
            ArdClientMessage::ArdAutoFrameUpdate(_) => &ArdClientPduHint::ArdAutoFrameUpdate,
            ArdClientMessage::ArdSetDisplay(_) => &ArdClientPduHint::ArdSetDisplay,
            ArdClientMessage::ArdScrollWheelEvent(_) => &ArdClientPduHint::ArdScrollWheelEvent,
            ArdClientMessage::ArdSetServerScaling(_) => &ArdClientPduHint::ArdSetServerScaling,
        }
    }
}

impl FindLength for ArdClientMessage {
    const FIXED_PART_SIZE: usize = 1 /* message-type */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        match bytes[0] {
            ArdAutoFrameUpdate::MESSAGE_TYPE => ArdAutoFrameUpdate::find_frame_length(bytes),
            ArdSetDisplay::MESSAGE_TYPE => ArdSetDisplay::find_frame_length(bytes),
            ArdScrollWheelEvent::MESSAGE_TYPE => ArdScrollWheelEvent::find_frame_length(bytes),
            ArdSetServerScaling::MESSAGE_TYPE => ArdSetServerScaling::find_frame_length(bytes),
            unexpected => Err(Error::UnexpectedMessageType {
                name: "ArdClientMessage",
                got: unexpected,
            }),
        }
    }
}

impl Encode for ArdClientMessage {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            ArdClientMessage::ArdAutoFrameUpdate(ard_auto_frame_update) => ard_auto_frame_update.encode_cursor(dst),
            ArdClientMessage::ArdSetDisplay(ard_set_display) => ard_set_display.encode_cursor(dst),
            ArdClientMessage::ArdScrollWheelEvent(ard_scroll_wheel_event) => ard_scroll_wheel_event.encode_cursor(dst),
            ArdClientMessage::ArdSetServerScaling(ard_set_server_scaling) => ard_set_server_scaling.encode_cursor(dst),
        }
    }

    fn frame_length(&self) -> usize {
        match self {
            ArdClientMessage::ArdAutoFrameUpdate(ard_auto_frame_update) => ard_auto_frame_update.frame_length(),
            ArdClientMessage::ArdSetDisplay(ard_set_display) => ard_set_display.frame_length(),
            ArdClientMessage::ArdScrollWheelEvent(ard_scroll_wheel_event) => ard_scroll_wheel_event.frame_length(),
            ArdClientMessage::ArdSetServerScaling(ard_set_server_scaling) => ard_set_server_scaling.frame_length(),
        }
    }
}

impl<'de> Decode<'de> for ArdClientMessage {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_size!(name: "ArdClientMessage", in: src, size: Self::FIXED_PART_SIZE);

        let message = match src.peek_u8() {
            ArdAutoFrameUpdate::MESSAGE_TYPE => {
                ArdClientMessage::ArdAutoFrameUpdate(ArdAutoFrameUpdate::decode_cursor(src)?)
            }
            ArdSetDisplay::MESSAGE_TYPE => ArdClientMessage::ArdSetDisplay(ArdSetDisplay::decode_cursor(src)?),
            ArdScrollWheelEvent::MESSAGE_TYPE => {
                ArdClientMessage::ArdScrollWheelEvent(ArdScrollWheelEvent::decode_cursor(src)?)
            }
            ArdSetServerScaling::MESSAGE_TYPE => {
                ArdClientMessage::ArdSetServerScaling(ArdSetServerScaling::decode_cursor(src)?)
            }
            unexpected => {
                return Err(Error::UnexpectedMessageType {
                    name: "ArdClientMessage",
                    got: unexpected,
                })
            }
        };

        Ok(message)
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

        // TODO(@CBenoit): use `split_array_ref` when stabilized: https://github.com/rust-lang/rust/issues/90091
        // Alternatively, `split_first_chunk`: https://github.com/rust-lang/rust/pull/117561
        let tag: [u8; Self::TAG_LENGTH] = bytes[..Self::TAG_LENGTH].try_into().unwrap();

        // The tag only contains the length of the payload.
        let len: usize = cast_length!(u32::from_be_bytes(tag), "ArdMvs", "length")?;

        Ok(Some(Self::TAG_LENGTH + len))
    }
}
