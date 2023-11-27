use ironard_pdu::{
    ArdAutoFrameUpdate, ArdClientMessage, ArdCursorImageAlpha, ArdCursorPosition, ArdDisplay, ArdDisplay2,
    ArdDisplayInfo, ArdDisplayInfo2, ArdServerDragEvent, ArdSetDisplay, OwnedArdCursorImageAlpha,
    OwnedArdServerDragEvent,
};
use ironvnc_pdu::{Pdu, PduHint};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::{prop_compose, prop_oneof};

mod display_info;
pub use display_info::{ard_display, ard_display2, ard_display_info, ard_display_info2};

use crate::rfb::payload;

pub fn any_payload() -> impl Strategy<Value = (&'static dyn PduHint, Vec<u8>)> {
    prop_oneof![
        payload(ard_client_message()).prop_map(|(_, payload)| (ArdClientMessage::HINT, payload)),
        payload(ard_display()).prop_map(|(_, payload)| (ArdDisplay::HINT, payload)),
        payload(ard_display_info()).prop_map(|(_, payload)| (ArdDisplayInfo::HINT, payload)),
        payload(ard_display2()).prop_map(|(_, payload)| (ArdDisplay2::HINT, payload)),
        payload(ard_display_info2()).prop_map(|(_, payload)| (ArdDisplayInfo2::HINT, payload)),
        payload(ard_cursor_image_alpha()).prop_map(|(_, payload)| (ArdCursorImageAlpha::HINT, payload)),
        payload(ard_cursor_position()).prop_map(|(_, payload)| (ArdCursorPosition::HINT, payload)),
        payload(ard_server_drag_event()).prop_map(|(_, payload)| (ArdServerDragEvent::HINT, payload)),
    ]
    .no_shrink()
}

pub fn ard_client_message() -> impl Strategy<Value = ArdClientMessage> {
    prop_oneof![
        ard_auto_frame_update().prop_map(ArdClientMessage::ArdAutoFrameUpdate),
        ard_set_display().prop_map(ArdClientMessage::ArdSetDisplay)
    ]
}

prop_compose! {
    pub fn ard_auto_frame_update()
        (
            enabled in prop::bool::ANY,
            interval in prop::num::u32::ANY,
            x_pos in prop::num::u16::ANY,
            y_pos in prop::num::u16::ANY,
            width in prop::num::u16::ANY,
            height in prop::num::u16::ANY,
        ) -> ArdAutoFrameUpdate {
        ArdAutoFrameUpdate {
            enabled,
            interval,
            x_pos,
            y_pos,
            width,
            height,
        }
    }
}

prop_compose! {
    pub fn ard_cursor_image_alpha()
        (
            cursor_length in 0..32_usize
        )
        (
            cursor in vec(prop::num::u8::ANY, cursor_length),
            cursor_id in prop::num::u32::ANY
        ) -> OwnedArdCursorImageAlpha {
            ArdCursorImageAlpha {
                cursor_id,
                cursor: cursor.into(),
            }
        }
}

pub fn ard_cursor_position() -> impl Strategy<Value = ArdCursorPosition> {
    Just(ArdCursorPosition {})
}

prop_compose! {
    pub fn ard_set_display()
        (
            global in prop::bool::ANY,
            reserved in prop::num::u16::ANY,
            screen_id in prop::num::u32::ANY,
        ) -> ArdSetDisplay {
            ArdSetDisplay {
                global,
                reserved,
                screen_id,
            }
        }
}

prop_compose! {
    pub fn ard_server_drag_event()
        (data_length in 0..32usize)
        (
            reserved in prop::num::u16::ANY,
            session_id in prop::num::u32::ANY,
            reserved2 in prop::num::u32::ANY,
            data in vec(prop::num::u8::ANY, data_length)
        ) -> OwnedArdServerDragEvent {
            ArdServerDragEvent {
                reserved,
                session_id,
                reserved2,
                data: data.into(),
            }
        }
}
