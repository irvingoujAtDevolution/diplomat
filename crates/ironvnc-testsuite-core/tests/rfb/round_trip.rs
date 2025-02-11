use irontightvnc_pdu::{TightServerInit, TightServerInitPduHint};
use ironvnc_core::{DecodeWithContext, Encode, FindLengthWithCtx, ReadCursor};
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
use ironvnc_rfc6143_pdu::server::{
    Bell, FramebufferUpdate, FramebufferUpdateContext, ServerPduHint, SetColorMapEntries,
};
use ironvnc_testsuite_core::{
    assert_decode_encode_round_trip_property, encode_decode_round_trip_tests, rfb, TestEncodingSet,
};
use proptest::prelude::*;

#[test]
fn framebuffer_update() {
    proptest!(|((pixel_format, message) in rfb::framebuffer_update_with_pixel_format())| {
        let ctx = FramebufferUpdateContext { pixel_format, encoding_set: &TestEncodingSet };

        let buf = message.encode_vec().expect("message payload");

        let expected_length = FramebufferUpdate::find_frame_length_with_ctx(&buf, &ctx).expect("find_frame_length_with_ctx").expect("frame length");
        assert_eq!(buf.len(), expected_length, "expected length");

        let round_tripped_message = FramebufferUpdate::decode_cursor_with_context(&mut ReadCursor::new(&buf), &ctx).expect("message");

        assert_eq!(message, round_tripped_message, "round tripped message");
    })
}

#[test]
fn dh_response() {
    proptest!(|(message in rfb::dh_response())| {
        let key_size = message.client_public_key.len();

        let buf = message.encode_vec().expect("message payload");

        let mut cursor = ReadCursor::new(buf.as_slice());
        let round_tripped_message = DhResponse::read(key_size, &mut cursor).expect("message");

        assert_eq!(message, round_tripped_message, "round tripped message");
    })
}

encode_decode_round_trip_tests! {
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
    client_cut_text_extended;
    client_cut_text;
    vnc_authentication_challenge;
    vnc_authentication_response;
    dh_challenge;
    set_color_map_entries;
    bell;
    server_cut_text;
    server_cut_text_extended;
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

#[test]
fn any_payload() {
    proptest!(|((hint, payload) in rfb::any_payload())| {
        if let Some(hint) = ironvnc_core::hint_downcast::<HandshakePduHint>(hint).copied() {
            match hint {
                HandshakePduHint::ProtocolVersion => assert_decode_encode_round_trip_property::<ProtocolVersion>(&payload),
                HandshakePduHint::SecurityListV37 => assert_decode_encode_round_trip_property::<SecurityListV37>(&payload),
                HandshakePduHint::SecurityChoiceV37 => assert_decode_encode_round_trip_property::<SecurityChoiceV37>(&payload),
                HandshakePduHint::SecurityChoiceV33 => assert_decode_encode_round_trip_property::<SecurityChoiceV33>(&payload),
                HandshakePduHint::SecurityResultV38 => assert_decode_encode_round_trip_property::<SecurityResultV38>(&payload),
                HandshakePduHint::SecurityResultV33 => assert_decode_encode_round_trip_property::<SecurityResultV33>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<InitPduHint>(hint).copied() {
            match hint {
                InitPduHint::ClientInit => assert_decode_encode_round_trip_property::<ClientInit>(&payload),
                InitPduHint::ServerInit => assert_decode_encode_round_trip_property::<ServerInit>(&payload),
            }
        } else if ironvnc_core::hint_is::<TightServerInitPduHint>(hint) {
            assert_decode_encode_round_trip_property::<TightServerInit>(&payload)
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ServerPduHint>(hint).copied() {
            match hint {
                ServerPduHint::SetColorMapEntries => assert_decode_encode_round_trip_property::<SetColorMapEntries>(&payload),
                ServerPduHint::Bell => assert_decode_encode_round_trip_property::<Bell>(&payload),
                ServerPduHint::ServerCutText => assert_decode_encode_round_trip_property::<ServerCutTextExtended>(&payload),
                _ => panic!("Unexpected PDU hint type: {hint:?}"),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ClientPduHint>(hint) {
            match hint {
                ClientPduHint::SetPixelFormat => assert_decode_encode_round_trip_property::<SetPixelFormat>(&payload),
                ClientPduHint::SetEncodings => assert_decode_encode_round_trip_property::<SetEncodings>(&payload),
                ClientPduHint::FramebufferUpdateRequest => assert_decode_encode_round_trip_property::<FramebufferUpdateRequest>(&payload),
                ClientPduHint::KeyEvent => assert_decode_encode_round_trip_property::<KeyEvent>(&payload),
                ClientPduHint::PointerEvent => assert_decode_encode_round_trip_property::<PointerEvent>(&payload),
                ClientPduHint::ClientCutText => assert_decode_encode_round_trip_property::<ClientCutTextExtended>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<VncAuthenticationPduHint>(hint).copied() {
            match hint {
                VncAuthenticationPduHint::Challenge => assert_decode_encode_round_trip_property::<VncAuthenticationChallenge>(&payload),
                VncAuthenticationPduHint::Response => assert_decode_encode_round_trip_property::<VncAuthenticationResponse>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<DhAuthenticationPduHint>(hint).copied() {
            match hint {
                DhAuthenticationPduHint::Challenge => assert_decode_encode_round_trip_property::<DhChallenge>(&payload),
                _ => panic!("Unexpected PDU hint type: {hint:?}"),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ScreenHint>(hint).copied() {
            match hint {
                ScreenHint::Screen => assert_decode_encode_round_trip_property::<Screen>(&payload),
                ScreenHint::ExtendedDesktopSize => assert_decode_encode_round_trip_property::<ExtendedDesktopSize>(&payload),
                ScreenHint::SetDesktopSize => assert_decode_encode_round_trip_property::<SetDesktopSize>(&payload),
                ScreenHint::DesktopSize => assert_decode_encode_round_trip_property::<DesktopSize>(&payload),
            }
        } else if let Some(hint) = ironvnc_core::hint_downcast::<ContinuousUpdatesHint>(hint).copied() {
            match hint {
                ContinuousUpdatesHint::EnableContinuousUpdates => {
                    assert_decode_encode_round_trip_property::<EnableContinuousUpdates>(&payload);
                }
                ContinuousUpdatesHint::EndOfContinuousUpdates => {
                    assert_decode_encode_round_trip_property::<EndOfContinuousUpdates>(&payload);
                }
            }
        } else if ironvnc_core::hint_is::<FenceHint>(hint) {
              assert_decode_encode_round_trip_property::<Fence>(&payload);
        } else if ironvnc_core::hint_is::<CopyRectHint>(hint) {
              assert_decode_encode_round_trip_property::<CopyRect>(&payload);
        } else if ironvnc_core::hint_is::<DesktopNameHint>(hint) {
            assert_decode_encode_round_trip_property::<DesktopName>(&payload);
        } else if ironvnc_core::hint_is::<LastRectHint>(hint) {
            assert_decode_encode_round_trip_property::<LastRect>(&payload);
        } else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}
