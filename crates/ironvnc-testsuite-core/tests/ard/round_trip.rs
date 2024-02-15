use ironard_pdu::{
    ArdAutoFrameUpdate, ArdClientPduHint, ArdCursorImageAlpha, ArdCursorPosition, ArdDisplay, ArdDisplay2,
    ArdDisplayInfo, ArdDisplayInfo2, ArdEncryptedInputEvent, ArdInputEventHint, ArdKeyEvent, ArdPointerEvent,
    ArdScrollWheelEvent, ArdServerDragEvent, ArdServerDragEventPduHint, ArdSetDisplay, ArdSetServerScaling,
    CursorPduHint, DisplayInfoPduHint,
};
use ironvnc_testsuite_core::{ard, assert_decode_encode_round_trip_property, encode_decode_round_trip_tests};
use proptest::proptest;
#[test]
fn any_payload() {
    proptest!(|((hint, payload) in ard::any_payload())| {
        if let Some(hint) = ironvnc_core::hint_downcast::<ArdClientPduHint>(hint) {
            match hint {
                ArdClientPduHint::ArdAutoFrameUpdate => assert_decode_encode_round_trip_property::<ArdAutoFrameUpdate>(&payload),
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
                CursorPduHint::ArdCursorImageAlpha => assert_decode_encode_round_trip_property::<ArdCursorImageAlpha>(&payload),
                CursorPduHint::ArdCursorPosition => assert_decode_encode_round_trip_property::<ArdCursorPosition>(&payload),
            }
        } else if ironvnc_core::hint_is::<ArdServerDragEventPduHint>(hint) {
            assert_decode_encode_round_trip_property::<ArdServerDragEvent>(&payload)
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ArdInputEventHint>(hint).copied() {
            match hint {
                ArdInputEventHint::ArdEncryptedInputEvent => assert_decode_encode_round_trip_property::<ArdEncryptedInputEvent>(&payload),
                ArdInputEventHint::ArdKeyEvent => assert_decode_encode_round_trip_property::<ArdKeyEvent>(&payload),
                ArdInputEventHint::ArdPointerEvent => assert_decode_encode_round_trip_property::<ArdPointerEvent>(&payload),
            }
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}

encode_decode_round_trip_tests! {
    generator_module: ard,
    ard_client_message;
    ard_display;
    ard_display_info;
    ard_display2;
    ard_display_info2;
    ard_cursor_image_alpha;
    ard_cursor_position;
    ard_server_drag_event;
    ard_encrypted_input_event;
    ard_key_event;
    ard_pointer_event;
}
