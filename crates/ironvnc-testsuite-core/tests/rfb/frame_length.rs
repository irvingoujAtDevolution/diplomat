use irontightvnc_pdu::{TightServerInit, TightServerInitPduHint};
use ironvnc_core::{Encode, ReadCursor};
use ironvnc_rfbext_pdu::client::ClientCutTextExtended;
use ironvnc_rfbext_pdu::continuous_updates::{ContinuousUpdatesHint, EnableContinuousUpdates, EndOfContinuousUpdates};
use ironvnc_rfbext_pdu::copy_rect::{CopyRect, CopyRectHint};
use ironvnc_rfbext_pdu::desktop_name::{DesktopName, DesktopNameHint};
use ironvnc_rfbext_pdu::fence::{Fence, FenceHint};
use ironvnc_rfbext_pdu::last_rect::{LastRect, LastRectHint};
use ironvnc_rfbext_pdu::screen::{DesktopSize, ExtendedDesktopSize, Screen, ScreenHint, SetDesktopSize};
use ironvnc_rfbext_pdu::server::ServerCutTextExtended;
use ironvnc_rfc6143_pdu::client::{
    ClientPduHint, FramebufferUpdateRequest, KeyEvent, PointerEvent, SetEncodings, SetPixelFormat,
};
use ironvnc_rfc6143_pdu::handshake::{
    HandshakePduHint, ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37, SecurityResultV33,
    SecurityResultV38,
};
use ironvnc_rfc6143_pdu::initialisation::{ClientInit, InitPduHint, ServerInit};
use ironvnc_rfc6143_pdu::security::{
    DhAuthenticationPduHint, DhChallenge, DhResponse, VncAuthenticationChallenge, VncAuthenticationPduHint,
    VncAuthenticationResponse,
};
use ironvnc_rfc6143_pdu::server::{Bell, ServerPduHint, SetColorMapEntries};
use ironvnc_testsuite_core::rfb::{self, any_payload};
use ironvnc_testsuite_core::{assert_consumed_equal_frame_length_property, frame_length_tests};
use proptest::prelude::*;

#[test]
fn assert_consumed_equal_frame_length_property_dh_response() {
    proptest!(|(message in rfb::dh_response())| {
        let key_size = message.client_public_key.len();
        let frame_length = message.frame_length();

        let src = message.encode_vec().expect("message payload");

        let mut cursor = ReadCursor::new(&src);
        let cursor_len_before = cursor.len();
        DhResponse::read(key_size, &mut cursor).expect("message");
        let cursor_len_after = cursor.len();

        // Make sure we consumed as much bytes as expected
        assert_eq!(cursor_len_before - cursor_len_after, frame_length, "frame length");
        assert_eq!(cursor.pos(), frame_length, "cursor position");
    })
}

#[test]
fn consume_as_much_as_advertised() {
    proptest!(|((hint, payload) in any_payload())| {
        if let Some(hint) = ironvnc_core::hint_downcast::<HandshakePduHint>(hint).copied() {
            match hint {
                HandshakePduHint::ProtocolVersion => assert_consumed_equal_frame_length_property::<ProtocolVersion>(&payload),
                HandshakePduHint::SecurityListV37 => assert_consumed_equal_frame_length_property::<SecurityListV37>(&payload),
                HandshakePduHint::SecurityChoiceV37 => assert_consumed_equal_frame_length_property::<SecurityChoiceV37>(&payload),
                HandshakePduHint::SecurityChoiceV33 => assert_consumed_equal_frame_length_property::<SecurityChoiceV33>(&payload),
                HandshakePduHint::SecurityResultV38 => assert_consumed_equal_frame_length_property::<SecurityResultV38>(&payload),
                HandshakePduHint::SecurityResultV33 => assert_consumed_equal_frame_length_property::<SecurityResultV33>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<InitPduHint>(hint).copied() {
            match hint {
                InitPduHint::ClientInit => assert_consumed_equal_frame_length_property::<ClientInit>(&payload),
                InitPduHint::ServerInit => assert_consumed_equal_frame_length_property::<ServerInit>(&payload),
            }
        } else if ironvnc_core::hint_is::<TightServerInitPduHint>(hint) {
            assert_consumed_equal_frame_length_property::<TightServerInit>(&payload)
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ServerPduHint>(hint).copied() {
            match hint {
                ServerPduHint::SetColorMapEntries => assert_consumed_equal_frame_length_property::<SetColorMapEntries>(&payload),
                ServerPduHint::Bell => assert_consumed_equal_frame_length_property::<Bell>(&payload),
                ServerPduHint::ServerCutText => assert_consumed_equal_frame_length_property::<ServerCutTextExtended>(&payload),
                _ => panic!("Unexpected PDU hint type: {hint:?}"),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ClientPduHint>(hint) {
            match hint {
                ClientPduHint::SetPixelFormat => assert_consumed_equal_frame_length_property::<SetPixelFormat>(&payload),
                ClientPduHint::SetEncodings => assert_consumed_equal_frame_length_property::<SetEncodings>(&payload),
                ClientPduHint::FramebufferUpdateRequest => assert_consumed_equal_frame_length_property::<FramebufferUpdateRequest>(&payload),
                ClientPduHint::KeyEvent => assert_consumed_equal_frame_length_property::<KeyEvent>(&payload),
                ClientPduHint::PointerEvent => assert_consumed_equal_frame_length_property::<PointerEvent>(&payload),
                ClientPduHint::ClientCutText => assert_consumed_equal_frame_length_property::<ClientCutTextExtended>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<VncAuthenticationPduHint>(hint).copied() {
            match hint {
                VncAuthenticationPduHint::Challenge => assert_consumed_equal_frame_length_property::<VncAuthenticationChallenge>(&payload),
                VncAuthenticationPduHint::Response => assert_consumed_equal_frame_length_property::<VncAuthenticationResponse>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<DhAuthenticationPduHint>(hint).copied() {
            match hint {
                DhAuthenticationPduHint::Challenge => assert_consumed_equal_frame_length_property::<DhChallenge>(&payload),
                _ => panic!("Unexpected PDU hint type: {hint:?}"),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ScreenHint>(hint).copied() {
            match hint {
                ScreenHint::Screen => assert_consumed_equal_frame_length_property::<Screen>(&payload),
                ScreenHint::ExtendedDesktopSize => assert_consumed_equal_frame_length_property::<ExtendedDesktopSize>(&payload),
                ScreenHint::SetDesktopSize => assert_consumed_equal_frame_length_property::<SetDesktopSize>(&payload),
                ScreenHint::DesktopSize => assert_consumed_equal_frame_length_property::<DesktopSize>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ContinuousUpdatesHint>(hint).copied() {
            match hint {
                ContinuousUpdatesHint::EnableContinuousUpdates => {
                    assert_consumed_equal_frame_length_property::<EnableContinuousUpdates>(&payload);
                }
                ContinuousUpdatesHint::EndOfContinuousUpdates => {
                    assert_consumed_equal_frame_length_property::<EndOfContinuousUpdates>(&payload);
                }
            }
        } else if ironvnc_core::hint_is::<FenceHint>(hint) {
            assert_consumed_equal_frame_length_property::<Fence>(&payload);
        } else if ironvnc_core::hint_is::<CopyRectHint>(hint) {
            assert_consumed_equal_frame_length_property::<CopyRect>(&payload);
        } else if ironvnc_core::hint_is::<DesktopNameHint>(hint) {
            assert_consumed_equal_frame_length_property::<DesktopName>(&payload);
        } else if ironvnc_core::hint_is::<LastRectHint>(hint) {
            assert_consumed_equal_frame_length_property::<LastRect>(&payload);
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}

frame_length_tests! {
    generator_module: rfb,
    protocol_version;
    security_list_v37;
    security_choice_v37;
    security_choice_v33;
    security_result_v38;
    security_result_v33;
    client_init;
    server_init;
    tight_server_init;
    set_pixel_format;
    set_encodings;
    framebuffer_update_request;
    key_event;
    pointer_event;
    client_cut_text;
    client_cut_text_extended;
    server_cut_text;
    server_cut_text_extended;
    set_color_map_entries;
    bell;
    vnc_authentication_challenge;
    vnc_authentication_response;
    dh_challenge;
    dh_response;
    screen;
    extended_desktop_size;
    set_desktop_size;
    desktop_size;
    enable_continuous_updates;
    end_of_continuous_updates;
    fence;
    copy_rect;
    desktop_name;
    last_rect;
}
