use ironard_pdu::{
    ArdClientMessage, ArdClientMessageHint, ArdCursorImageAlpha, ArdCursorPosition, ArdDisplay, ArdDisplay2,
    ArdDisplayInfo, ArdDisplayInfo2, ArdServerDragEvent, ArdServerDragEventPduHint, CursorPduHint, DisplayInfoPduHint,
};
use ironvnc_testsuite_core::{ard, assert_decode_encode_round_trip_property, encode_decode_round_trip_tests};
use proptest::proptest;
#[test]
fn any_payload() {
    proptest!(|((hint, payload) in ard::any_payload())| {
        if ironvnc_pdu::hint_is::<ArdClientMessageHint>(hint) {
            assert_decode_encode_round_trip_property::<ArdClientMessage>(&payload);
        } else if let Some(hint) = ironvnc_pdu::hint_downcast::<DisplayInfoPduHint>(hint).copied() {
            match hint {
                DisplayInfoPduHint::ArdDisplay => assert_decode_encode_round_trip_property::<ArdDisplay>(&payload),
                DisplayInfoPduHint::ArdDisplayInfo => assert_decode_encode_round_trip_property::<ArdDisplayInfo>(&payload),
                DisplayInfoPduHint::ArdDisplay2 => assert_decode_encode_round_trip_property::<ArdDisplay2>(&payload),
                DisplayInfoPduHint::ArdDisplayInfo2 => assert_decode_encode_round_trip_property::<ArdDisplayInfo2>(&payload),
            }
        } else if let Some(hint) = ironvnc_pdu::hint_downcast::<CursorPduHint>(hint).copied() {
            match hint {
                CursorPduHint::ArdCursorImageAlpha => assert_decode_encode_round_trip_property::<ArdCursorImageAlpha>(&payload),
                CursorPduHint::ArdCursorPosition => assert_decode_encode_round_trip_property::<ArdCursorPosition>(&payload),
            }
        } else if ironvnc_pdu::hint_is::<ArdServerDragEventPduHint>(hint) {
            assert_decode_encode_round_trip_property::<ArdServerDragEvent>(&payload)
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
}
