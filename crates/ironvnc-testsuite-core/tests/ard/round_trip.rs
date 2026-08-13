use ironard_avc_pdu::{
    AggregationPacket, AggregationPacketHint, ArdAvc, ArdAvcHint, ArdAvcSettingsResponse, ArdAvcSettingsResponseHint,
    DecodingOrder, DecodingOrderHint, FragmentationNalu, FragmentationNaluHint, HevcHeader, HevcHeaderHint,
    VcMediaControlInfoFaceTimeVideo, VcMediaControlInfoFaceTimeVideoHint,
};
use ironard_pdu::{
    ArdAutoFrameUpdate, ArdAutoPasteboard, ArdClientEncryption, ArdClientInit, ArdClientInitHint, ArdClientPduHint,
    ArdClipboardData, ArdClipboardFlavor, ArdClipboardHint, ArdClipboardItem, ArdCursorImageAlpha, ArdCursorPosition,
    ArdDisplay, ArdDisplay2, ArdDisplayInfo, ArdDisplayInfo2, ArdEncryptedInputEvent, ArdEncryptedMessage,
    ArdEncryptedMessageBody, ArdEncryptionHint, ArdInputEventHint, ArdKeyEvent, ArdLookupEvent, ArdMagnifyEvent,
    ArdPageSwipeEvent, ArdPointerEvent, ArdRequestClipboard, ArdRotationEvent, ArdScrollWheelEvent, ArdSendClipboard,
    ArdServerClipboardResponse, ArdServerDragEvent, ArdServerDragEventPduHint, ArdServerEncryption, ArdServerInit,
    ArdServerInitHint, ArdSessionVisibility, ArdSetDisplay, ArdSetServerScaling, ArdStateChange, ArdStateChangeHint,
    ArdViewerInfo, ArdViewerInfoHint, CursorPduHint, DisplayInfoPduHint,
};
use ironvnc_testsuite_core::{ard, assert_decode_encode_round_trip_property, encode_decode_round_trip_tests};
use proptest::proptest;

fn assert_gesture_header(message: impl ironvnc_core::Encode, expected: [u8; 8]) {
    let encoded = message.encode_vec().expect("gesture event should encode");
    assert_eq!(&encoded[..8], expected);
}

#[test]
fn gesture_events_use_ard_wire_subtypes_and_sizes() {
    assert_gesture_header(
        ArdMagnifyEvent {
            scale_factor: 1.0,
            x: 0,
            y: 0,
        },
        [23, 0, 0, 16, 0, 1, 0, 3],
    );
    assert_gesture_header(
        ArdRotationEvent {
            rotation: 1.0,
            x: 0,
            y: 0,
        },
        [23, 0, 0, 16, 0, 1, 0, 5],
    );
    assert_gesture_header(
        ArdPageSwipeEvent {
            motion: 0,
            swipe_mask: 0,
            progress: 0.0,
            position_x: 0.0,
            position_y: 0.0,
            velocity_x: 0.0,
            velocity_y: 0.0,
            velocity_z: 0.0,
            flag_bits: 0,
            flavor: 0,
            mouse_x: 0,
            mouse_y: 0,
        },
        [23, 0, 0, 48, 0, 1, 0, 6],
    );
    assert_gesture_header(ArdLookupEvent { x: 0, y: 0 }, [23, 0, 0, 8, 0, 1, 0, 7]);
}

#[test]
fn any_payload() {
    proptest!(|((hint, payload) in ard::any_payload())| {
        if let Some(hint) = ironvnc_core::hint_downcast::<ArdClientPduHint>(hint) {
            match hint {
                ArdClientPduHint::ArdAutoFrameUpdate => assert_decode_encode_round_trip_property::<ArdAutoFrameUpdate>(&payload),
                ArdClientPduHint::ArdLookupEvent => assert_decode_encode_round_trip_property::<ArdLookupEvent>(&payload),
                ArdClientPduHint::ArdMagnifyEvent => assert_decode_encode_round_trip_property::<ArdMagnifyEvent>(&payload),
                ArdClientPduHint::ArdPageSwipeEvent => assert_decode_encode_round_trip_property::<ArdPageSwipeEvent>(&payload),
                ArdClientPduHint::ArdRotationEvent => assert_decode_encode_round_trip_property::<ArdRotationEvent>(&payload),
                ArdClientPduHint::ArdSessionVisibility => {
                    assert_decode_encode_round_trip_property::<ArdSessionVisibility<'_>>(&payload)
                }
                ArdClientPduHint::ArdSetDisplay => assert_decode_encode_round_trip_property::<ArdSetDisplay>(&payload),
                ArdClientPduHint::ArdScrollWheelEvent => assert_decode_encode_round_trip_property::<ArdScrollWheelEvent>(&payload),
                ArdClientPduHint::ArdSetServerScaling => assert_decode_encode_round_trip_property::<ArdSetServerScaling>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<DisplayInfoPduHint>(hint).copied() {
            match hint {
                DisplayInfoPduHint::ArdDisplay => assert_decode_encode_round_trip_property::<ArdDisplay>(&payload),
                DisplayInfoPduHint::ArdDisplayInfo => assert_decode_encode_round_trip_property::<ArdDisplayInfo>(&payload),
                DisplayInfoPduHint::ArdDisplay2 => assert_decode_encode_round_trip_property::<ArdDisplay2>(&payload),
                DisplayInfoPduHint::ArdDisplayInfo2 => assert_decode_encode_round_trip_property::<ArdDisplayInfo2>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<CursorPduHint>(hint).copied() {
            match hint {
                CursorPduHint::ArdCursorImageAlpha => assert_decode_encode_round_trip_property::<ArdCursorImageAlpha<'_>>(&payload),
                CursorPduHint::ArdCursorPosition => assert_decode_encode_round_trip_property::<ArdCursorPosition>(&payload),
            }
        } else if ironvnc_core::hint_is::<ArdServerDragEventPduHint>(hint) {
            assert_decode_encode_round_trip_property::<ArdServerDragEvent<'_>>(&payload)
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ArdInputEventHint>(hint).copied() {
            match hint {
                ArdInputEventHint::ArdEncryptedInputEvent => assert_decode_encode_round_trip_property::<ArdEncryptedInputEvent>(&payload),
                ArdInputEventHint::ArdKeyEvent => assert_decode_encode_round_trip_property::<ArdKeyEvent>(&payload),
                ArdInputEventHint::ArdPointerEvent => assert_decode_encode_round_trip_property::<ArdPointerEvent>(&payload),
            }
        }  else if let Some(hint) = ironvnc_core::hint_downcast::<ArdClipboardHint>(hint).copied() {
            match hint {
                ArdClipboardHint::SendClipboard => {assert_decode_encode_round_trip_property::<ArdSendClipboard<'_>>(&payload)}
                ArdClipboardHint::Flavor => assert_decode_encode_round_trip_property::<ArdClipboardFlavor<'_>>(&payload),
                ArdClipboardHint::Item => assert_decode_encode_round_trip_property::<ArdClipboardItem<'_>>(&payload),
                ArdClipboardHint::Data => assert_decode_encode_round_trip_property::<ArdClipboardData<'_>>(&payload),
                ArdClipboardHint::ServerResponse => assert_decode_encode_round_trip_property::<ArdServerClipboardResponse<'_>>(&payload),
                ArdClipboardHint::RequestClipboard => assert_decode_encode_round_trip_property::<ArdRequestClipboard>(&payload),
                ArdClipboardHint::AutoPasteboard => assert_decode_encode_round_trip_property::<ArdAutoPasteboard>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ArdEncryptionHint>(hint).copied() {
            match hint {
                ArdEncryptionHint::ArdClientEncryption => assert_decode_encode_round_trip_property::<ArdClientEncryption>(&payload),
                ArdEncryptionHint::ArdServerEncryption => assert_decode_encode_round_trip_property::<ArdServerEncryption>(&payload),
                ArdEncryptionHint::ArdEncryptedMessage => assert_decode_encode_round_trip_property::<ArdEncryptedMessage<'_>>(&payload),
                ArdEncryptionHint::ArdEncryptedMessageBody => assert_decode_encode_round_trip_property::<ArdEncryptedMessageBody<'_>>(&payload),
            }
        } else if ironvnc_core::hint_is::<ArdViewerInfoHint>(hint) {
            assert_decode_encode_round_trip_property::<ArdViewerInfo>(&payload);
        } else if ironvnc_core::hint_is::<ArdStateChangeHint>(hint) {
            assert_decode_encode_round_trip_property::<ArdStateChange<'_>>(&payload);
        } else if ironvnc_core::hint_is::<ArdServerInitHint>(hint){
            assert_decode_encode_round_trip_property::<ArdServerInit<'_>>(&payload);
        } else if ironvnc_core::hint_is::<ArdClientInitHint>(hint) {
            assert_decode_encode_round_trip_property::<ArdClientInit>(&payload)
        } else if ironvnc_core::hint_is::<ArdAvcHint>(hint) {
            assert_decode_encode_round_trip_property::<ArdAvc<'_>>(&payload)
        } else if ironvnc_core::hint_is::<ArdAvcSettingsResponseHint>(hint) {
            assert_decode_encode_round_trip_property::<ArdAvcSettingsResponse<'_>>(&payload)
        } else if ironvnc_core::hint_is::<VcMediaControlInfoFaceTimeVideoHint>(hint) {
            assert_decode_encode_round_trip_property::<VcMediaControlInfoFaceTimeVideo>(&payload)
        } else if ironvnc_core::hint_is::<HevcHeaderHint>(hint) {
            assert_decode_encode_round_trip_property::<HevcHeader>(&payload)
        } else if ironvnc_core::hint_is::<FragmentationNaluHint>(hint) {
                assert_decode_encode_round_trip_property::<FragmentationNalu>(&payload)
        } else if ironvnc_core::hint_is::<DecodingOrderHint>(hint) {
            assert_decode_encode_round_trip_property::<DecodingOrder>(&payload)
        } else if ironvnc_core::hint_is::<AggregationPacketHint>(hint) {
            assert_decode_encode_round_trip_property::<AggregationPacket<'_>>(&payload)
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}

encode_decode_round_trip_tests! {
    generator_module: ard,
    ard_display;
    ard_auto_frame_update;
    ard_lookup_event;
    ard_magnify_event;
    ard_page_swipe_event;
    ard_rotation_event;
    ard_session_visibility;
    ard_set_display;
    ard_scroll_wheel_event;
    ard_set_server_scaling;
    ard_display_info;
    ard_display2;
    ard_display_info2;
    ard_cursor_image_alpha;
    ard_cursor_position;
    ard_server_drag_event;
    ard_encrypted_input_event;
    ard_key_event;
    ard_pointer_event;
    ard_send_clipboard;
    ard_clipboard_flavor;
    ard_clipboard_item;
    ard_server_clipboard_response;
    ard_request_clipboard;
    ard_viewer_info;
    ard_state_change;
    ard_auto_pasteboard;
    ard_client_encryption;
    ard_server_encryption;
    ard_encrypted_message;
    ard_encrypted_message_body;
    ard_server_init;
    ard_client_init;
    ard_avc;
    ard_avc_settings_response;
    vc_media_control_info_facetime_video;
    hevc_header;
    fragmentation_nalu;
    decoding_order;
    aggregation_packet;
}
