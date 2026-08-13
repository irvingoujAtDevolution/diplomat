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
use ironvnc_testsuite_core::{ard, assert_consumed_equal_frame_length_property, frame_length_tests};
use proptest::proptest;

#[test]
fn consume_as_much_as_advertised() {
    proptest!(|((hint, payload) in ard::any_payload())| {
        if let Some(hint) = ironvnc_core::hint_downcast::<ArdClientPduHint>(hint) {
            match hint {
                ArdClientPduHint::ArdAutoFrameUpdate => assert_consumed_equal_frame_length_property::<ArdAutoFrameUpdate>(&payload),
                ArdClientPduHint::ArdLookupEvent => assert_consumed_equal_frame_length_property::<ArdLookupEvent>(&payload),
                ArdClientPduHint::ArdMagnifyEvent => assert_consumed_equal_frame_length_property::<ArdMagnifyEvent>(&payload),
                ArdClientPduHint::ArdPageSwipeEvent => assert_consumed_equal_frame_length_property::<ArdPageSwipeEvent>(&payload),
                ArdClientPduHint::ArdRotationEvent => assert_consumed_equal_frame_length_property::<ArdRotationEvent>(&payload),
                ArdClientPduHint::ArdSessionVisibility => {
                    assert_consumed_equal_frame_length_property::<ArdSessionVisibility<'_>>(&payload)
                }
                ArdClientPduHint::ArdSetDisplay => assert_consumed_equal_frame_length_property::<ArdSetDisplay>(&payload),
                ArdClientPduHint::ArdScrollWheelEvent => assert_consumed_equal_frame_length_property::<ArdScrollWheelEvent>(&payload),
                ArdClientPduHint::ArdSetServerScaling => assert_consumed_equal_frame_length_property::<ArdSetServerScaling>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<DisplayInfoPduHint>(hint).copied() {
            match hint {
                DisplayInfoPduHint::ArdDisplay => assert_consumed_equal_frame_length_property::<ArdDisplay>(&payload),
                DisplayInfoPduHint::ArdDisplayInfo => assert_consumed_equal_frame_length_property::<ArdDisplayInfo>(&payload),
                DisplayInfoPduHint::ArdDisplay2 => assert_consumed_equal_frame_length_property::<ArdDisplay2>(&payload),
                DisplayInfoPduHint::ArdDisplayInfo2 => assert_consumed_equal_frame_length_property::<ArdDisplayInfo2>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<CursorPduHint>(hint).copied() {
            match hint {
                CursorPduHint::ArdCursorImageAlpha => assert_consumed_equal_frame_length_property::<ArdCursorImageAlpha<'_>>(&payload),
                CursorPduHint::ArdCursorPosition => assert_consumed_equal_frame_length_property::<ArdCursorPosition>(&payload),
            }
        } else if ironvnc_core::hint_is::<ArdServerDragEventPduHint>(hint) {
            assert_consumed_equal_frame_length_property::<ArdServerDragEvent<'_>>(&payload)
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ArdInputEventHint>(hint).copied() {
            match hint {
                ArdInputEventHint::ArdEncryptedInputEvent => assert_consumed_equal_frame_length_property::<ArdEncryptedInputEvent>(&payload),
                ArdInputEventHint::ArdKeyEvent => assert_consumed_equal_frame_length_property::<ArdKeyEvent>(&payload),
                ArdInputEventHint::ArdPointerEvent => assert_consumed_equal_frame_length_property::<ArdPointerEvent>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ArdClipboardHint>(hint).copied() {
            match hint {
                ArdClipboardHint::SendClipboard => assert_consumed_equal_frame_length_property::<ArdSendClipboard<'_>>(&payload),
                ArdClipboardHint::Flavor => assert_consumed_equal_frame_length_property::<ArdClipboardFlavor<'_>>(&payload),
                ArdClipboardHint::Item => assert_consumed_equal_frame_length_property::<ArdClipboardItem<'_>>(&payload),
                ArdClipboardHint::Data => assert_consumed_equal_frame_length_property::<ArdClipboardData<'_>>(&payload),
                ArdClipboardHint::ServerResponse => assert_consumed_equal_frame_length_property::<ArdServerClipboardResponse<'_>>(&payload),
                ArdClipboardHint::RequestClipboard => assert_consumed_equal_frame_length_property::<ArdRequestClipboard>(&payload),
                ArdClipboardHint::AutoPasteboard => assert_consumed_equal_frame_length_property::<ArdAutoPasteboard>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ArdEncryptionHint>(hint).copied() {
            match hint {
                ArdEncryptionHint::ArdClientEncryption => assert_consumed_equal_frame_length_property::<ArdClientEncryption>(&payload),
                ArdEncryptionHint::ArdServerEncryption => assert_consumed_equal_frame_length_property::<ArdServerEncryption>(&payload),
                ArdEncryptionHint::ArdEncryptedMessage => assert_consumed_equal_frame_length_property::<ArdEncryptedMessage<'_>>(&payload),
                ArdEncryptionHint::ArdEncryptedMessageBody => assert_consumed_equal_frame_length_property::<ArdEncryptedMessageBody<'_>>(&payload),
            }
        } else if ironvnc_core::hint_is::<ArdViewerInfoHint>(hint) {
            assert_consumed_equal_frame_length_property::<ArdViewerInfo>(&payload);
        } else if ironvnc_core::hint_is::<ArdStateChangeHint>(hint) {
            assert_consumed_equal_frame_length_property::<ArdStateChange<'_>>(&payload);
        } else if ironvnc_core::hint_is::<ArdServerInitHint>(hint) {
            assert_consumed_equal_frame_length_property::<ArdServerInit<'_>>(&payload)
        } else if ironvnc_core::hint_is::<ArdClientInitHint>(hint) {
            assert_consumed_equal_frame_length_property::<ArdClientInit>(&payload)
        } else if ironvnc_core::hint_is::<ArdAvcHint>(hint) {
            assert_consumed_equal_frame_length_property::<ArdAvc<'_>>(&payload)
        } else if ironvnc_core::hint_is::<ArdAvcSettingsResponseHint>(hint) {
            assert_consumed_equal_frame_length_property::<ArdAvcSettingsResponse<'_>>(&payload)
        } else if ironvnc_core::hint_is::<VcMediaControlInfoFaceTimeVideoHint>(hint) {
            assert_consumed_equal_frame_length_property::<VcMediaControlInfoFaceTimeVideo>(&payload)
        } else if ironvnc_core::hint_is::<HevcHeaderHint>(hint) {
            assert_consumed_equal_frame_length_property::<HevcHeader>(&payload)
        } else if ironvnc_core::hint_is::<FragmentationNaluHint>(hint) {
            assert_consumed_equal_frame_length_property::<FragmentationNalu>(&payload)
        } else if ironvnc_core::hint_is::<DecodingOrderHint>(hint) {
            assert_consumed_equal_frame_length_property::<DecodingOrder>(&payload)
        } else if ironvnc_core::hint_is::<AggregationPacketHint>(hint) {
            assert_consumed_equal_frame_length_property::<AggregationPacket<'_>>(&payload)
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}

frame_length_tests! {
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
