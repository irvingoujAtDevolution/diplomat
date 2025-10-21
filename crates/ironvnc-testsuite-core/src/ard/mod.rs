use ironard_pdu::{
    ArdAutoFrameUpdate, ArdAutoPasteboard, ArdAutoPasteboardMode, ArdClientInit, ArdClientInitFlags, ArdClipboardData,
    ArdClipboardFlavor, ArdClipboardItem, ArdCursorImageAlpha, ArdCursorPosition, ArdDisplay, ArdDisplay2,
    ArdDisplayInfo, ArdDisplayInfo2, ArdEncryptedInputEvent, ArdKeyEvent, ArdPointerEvent, ArdRequestClipboard,
    ArdScrollWheelEvent, ArdSendClipboard, ArdServerClipboardResponse, ArdServerDragEvent, ArdServerInit,
    ArdSetDisplay, ArdSetServerScaling, ArdStateChange, ArdStateChangeEvent, ArdViewerInfo, OwnedArdClipboard,
    OwnedArdClipboardData, OwnedArdClipboardFlavor, OwnedArdClipboardItem, OwnedArdCursorImageAlpha,
    OwnedArdServerClipboardResponse, OwnedArdServerDragEvent, OwnedArdServerInit, OwnedArdStateChange,
};
use ironvnc_core::{Hint, StaticHint as _, VncSlice};
use proptest::array::{uniform16, uniform32};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::{prop_compose, prop_oneof};

use crate::rfb::{payload, pointer_event, unsound_pixel_format, vnc_string};

mod display_info;
pub use self::display_info::{ard_display, ard_display_info, ard_display_info2, ard_display2};

pub mod mvs_regressions_data;

pub fn any_payload() -> impl Strategy<Value = (&'static dyn Hint, Vec<u8>)> {
    prop_oneof![
        payload(ard_auto_frame_update()).prop_map(|(_, payload)| (ArdAutoFrameUpdate::HINT, payload)),
        payload(ard_set_display()).prop_map(|(_, payload)| (ArdSetDisplay::HINT, payload)),
        payload(ard_scroll_wheel_event()).prop_map(|(_, payload)| (ArdScrollWheelEvent::HINT, payload)),
        payload(ard_set_server_scaling()).prop_map(|(_, payload)| (ArdSetServerScaling::HINT, payload)),
        payload(ard_display()).prop_map(|(_, payload)| (ArdDisplay::HINT, payload)),
        payload(ard_display_info()).prop_map(|(_, payload)| (ArdDisplayInfo::HINT, payload)),
        payload(ard_display2()).prop_map(|(_, payload)| (ArdDisplay2::HINT, payload)),
        payload(ard_display_info2()).prop_map(|(_, payload)| (ArdDisplayInfo2::HINT, payload)),
        payload(ard_cursor_image_alpha()).prop_map(|(_, payload)| (ArdCursorImageAlpha::HINT, payload)),
        payload(ard_cursor_position()).prop_map(|(_, payload)| (ArdCursorPosition::HINT, payload)),
        payload(ard_server_drag_event()).prop_map(|(_, payload)| (ArdServerDragEvent::HINT, payload)),
        payload(ard_encrypted_input_event()).prop_map(|(_, payload)| (ArdEncryptedInputEvent::HINT, payload)),
        payload(ard_key_event()).prop_map(|(_, payload)| (ArdKeyEvent::HINT, payload)),
        payload(ard_pointer_event()).prop_map(|(_, payload)| (ArdPointerEvent::HINT, payload)),
        payload(ard_send_clipboard()).prop_map(|(_, payload)| (ArdSendClipboard::HINT, payload)),
        payload(ard_clipboard_flavor()).prop_map(|(_, payload)| (ArdClipboardFlavor::HINT, payload)),
        payload(ard_clipboard_item()).prop_map(|(_, payload)| (ArdClipboardItem::HINT, payload)),
        payload(ard_clipboard_data()).prop_map(|(_, payload)| (ArdClipboardData::HINT, payload)),
        payload(ard_server_clipboard_response()).prop_map(|(_, payload)| (ArdServerClipboardResponse::HINT, payload)),
        payload(ard_request_clipboard()).prop_map(|(_, payload)| (ArdRequestClipboard::HINT, payload)),
        payload(ard_viewer_info()).prop_map(|(_, payload)| (ArdViewerInfo::HINT, payload)),
        payload(ard_state_change()).prop_map(|(_, payload)| (ArdStateChange::HINT, payload)),
        payload(ard_auto_pasteboard()).prop_map(|(_, payload)| (ArdAutoPasteboard::HINT, payload)),
        payload(ard_server_init()).prop_map(|(_, payload)| (ArdServerInit::HINT, payload)),
        payload(ard_client_init()).prop_map(|(_, payload)| (ArdClientInit::HINT, payload)),
    ]
    .no_shrink()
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
    Just(ArdCursorPosition)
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
    pub fn ard_set_server_scaling()
        (
            scaling_factor in prop::num::f64::POSITIVE
        ) -> ArdSetServerScaling {
            ArdSetServerScaling {
                scaling_factor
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

prop_compose! {
    pub fn ard_scroll_wheel_event()
        (
            version in prop::num::u16::ANY,
            tp in prop::num::u16::ANY,
            delta_x in prop::num::i16::ANY,
            delta_y in prop::num::i16::ANY,
            delta_z in prop::num::i16::ANY,
            fixed_delta_x in prop::num::u32::ANY,
            fixed_delta_y in prop::num::u32::ANY,
            fixed_delta_z in prop::num::u32::ANY,
            point_delta_x in prop::num::u32::ANY,
            point_delta_y in prop::num::u32::ANY,
            point_delta_z in prop::num::u32::ANY,
            scroll_phase in prop::num::u32::ANY,
            momentum_phase in prop::num::u32::ANY,
            scroll_count in prop::num::u32::ANY,
            flags in prop::num::u32::ANY,
            x in prop::num::u16::ANY,
            y in prop::num::u16::ANY,
        ) -> ArdScrollWheelEvent {
            ArdScrollWheelEvent {
                version,
                tp,
                delta_x,
                delta_y,
                delta_z,
                fixed_delta_x,
                fixed_delta_y,
                fixed_delta_z,
                point_delta_x,
                point_delta_y,
                point_delta_z,
                scroll_phase,
                momentum_phase,
                scroll_count,
                flags,
                x,
                y,
            }
        }
}

pub fn ard_encrypted_input_event() -> impl Strategy<Value = ArdEncryptedInputEvent> {
    uniform16(prop::num::u8::ANY).prop_map(|encrypted_data| ArdEncryptedInputEvent { encrypted_data })
}

pub fn ard_key_event() -> impl Strategy<Value = ArdKeyEvent> {
    (
        prop::bool::ANY,
        prop::num::u32::ANY,
        prop::num::u16::ANY,
        prop::num::u32::ANY,
    )
        .prop_map(|(is_down, key, apple_key, time_interval)| ArdKeyEvent {
            is_down,
            key,
            apple_key,
            time_interval,
        })
}

pub fn ard_pointer_event() -> impl Strategy<Value = ArdPointerEvent> {
    (pointer_event(), prop::num::u32::ANY)
        .prop_map(|(pointer, time_interval)| ArdPointerEvent { pointer, time_interval })
}

pub fn ard_send_clipboard() -> impl Strategy<Value = OwnedArdClipboard> {
    (0..32usize)
        .prop_flat_map(|compressed_size| {
            (
                prop::bool::ANY,
                prop::num::u32::ANY,
                vec(prop::num::u8::ANY, compressed_size).prop_map(VncSlice::from_bytes),
            )
        })
        .prop_map(|(promised, uncompressed_size, compressed_data)| OwnedArdClipboard {
            promised,
            uncompressed_size,
            compressed_data,
        })
}

pub fn ard_clipboard_flavor() -> impl Strategy<Value = OwnedArdClipboardFlavor> {
    (vnc_string(), vnc_string()).prop_map(|(tag_class, tag_type)| OwnedArdClipboardFlavor { tag_class, tag_type })
}

pub fn ard_clipboard_item() -> impl Strategy<Value = OwnedArdClipboardItem> {
    (0..5usize, 0..32usize)
        .prop_flat_map(|(flavors_count, flavor_data_size)| {
            (
                vnc_string(),
                prop::num::u32::ANY,
                vec(ard_clipboard_flavor(), flavors_count),
                vec(prop::num::u8::ANY, flavor_data_size).prop_map(VncSlice::from_bytes),
            )
        })
        .prop_map(
            |(identifier, flavor_flags, flavors, flavor_data)| OwnedArdClipboardItem {
                identifier,
                flavor_flags,
                flavors,
                flavor_data,
            },
        )
}

pub fn ard_clipboard_data() -> impl Strategy<Value = OwnedArdClipboardData> {
    (0..5usize)
        .prop_flat_map(|items_count| vec(ard_clipboard_item(), items_count))
        .prop_map(|items| OwnedArdClipboardData { items })
}

pub fn ard_server_clipboard_response() -> impl Strategy<Value = OwnedArdServerClipboardResponse> {
    (0..32usize)
        .prop_flat_map(|compressed_size| {
            (
                prop::bool::ANY,
                prop::num::u32::ANY,
                prop::num::u32::ANY,
                vec(prop::num::u8::ANY, compressed_size).prop_map(VncSlice::from_bytes),
            )
        })
        .prop_map(
            |(promised, session_id, uncompressed_size, compressed_data)| OwnedArdServerClipboardResponse {
                promised,
                session_id,
                uncompressed_size,
                compressed_data,
            },
        )
}

pub fn ard_request_clipboard() -> impl Strategy<Value = ArdRequestClipboard> {
    (prop::bool::ANY, prop::num::u32::ANY)
        .prop_map(|(promised, session_id)| ArdRequestClipboard { promised, session_id })
}

pub fn ard_viewer_info() -> impl Strategy<Value = ArdViewerInfo> {
    (
        prop::num::u16::ANY,
        prop::num::u32::ANY,
        prop::num::u32::ANY,
        prop::num::u32::ANY,
        prop::num::u32::ANY,
        prop::num::u32::ANY,
        prop::num::u32::ANY,
        prop::num::u32::ANY,
        uniform32(prop::num::u8::ANY),
    )
        .prop_map(
            |(
                version,
                viewer_app_id,
                viewer_app_major_version,
                viewer_app_minor_version,
                viewer_app_patch_version,
                osx_major_version,
                osx_minor_version,
                osx_patch_version,
                viewer_command,
            )| ArdViewerInfo {
                version,
                viewer_app_id,
                viewer_app_major_version,
                viewer_app_minor_version,
                viewer_app_patch_version,
                osx_major_version,
                osx_minor_version,
                osx_patch_version,
                viewer_command,
            },
        )
}

pub fn ard_state_change() -> impl Strategy<Value = ArdStateChange<'static>> {
    (0..16usize)
        .prop_flat_map(|data_size| {
            (
                prop::num::u16::ANY,
                prop::num::u16::ANY.prop_map(ArdStateChangeEvent),
                vec(prop::num::u8::ANY, data_size).prop_map(VncSlice::from_bytes),
            )
        })
        .prop_map(|(flags, event_type, data)| OwnedArdStateChange {
            flags,
            event_type,
            data,
        })
}

pub fn ard_auto_pasteboard() -> impl Strategy<Value = ArdAutoPasteboard> {
    let mode = prop_oneof![Just(ArdAutoPasteboardMode::Sync), Just(ArdAutoPasteboardMode::Manual)];

    (mode, prop::num::u16::ANY, prop::num::u16::ANY).prop_map(|(mode, reserved1, reserved2)| ArdAutoPasteboard {
        mode,
        reserved1,
        reserved2,
    })
}

pub fn ard_client_init() -> impl Strategy<Value = ArdClientInit> {
    (prop::bool::ANY, prop::bool::ANY, prop::bool::ANY).prop_map(
        |(with_shared_flag, with_select_flag, with_enhance_flag)| {
            let mut flags = ArdClientInitFlags::empty();

            if with_shared_flag {
                flags |= ArdClientInitFlags::SHARED;
            };

            if with_select_flag {
                flags |= ArdClientInitFlags::SELECT;
            };

            if with_enhance_flag {
                flags |= ArdClientInitFlags::ENHANCED;
            }

            ArdClientInit { flags }
        },
    )
}

pub fn ard_server_init() -> impl Strategy<Value = OwnedArdServerInit> {
    (
        (1..u16::MAX).no_shrink(),
        (1..u16::MAX).no_shrink(),
        unsound_pixel_format(),
        prop::num::u16::ANY.no_shrink(),
        prop::num::u32::ANY.no_shrink(),
        uniform16(prop::num::u8::ANY).no_shrink(),
        vnc_string(),
    )
        .prop_map(
            |(framebuffer_width, framebuffer_height, pixel_format, reserved, server_flags, server_commands, name)| {
                ArdServerInit {
                    framebuffer_width,
                    framebuffer_height,
                    pixel_format,
                    reserved,
                    server_flags,
                    server_commands,
                    name,
                }
            },
        )
}
