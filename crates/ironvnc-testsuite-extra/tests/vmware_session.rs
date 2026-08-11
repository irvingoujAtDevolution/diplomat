use ironvnc_core::{
    DecodeOwned as _, Encode as _, Encoding as _, PixelFormat, Rectangle, RectangleHeader, VncSlice, WriteBuf,
    WriteCursor, define_encoding_set,
};
use ironvnc_input::{Keysym, MouseButton, TouchPhase};
use ironvnc_rfc6143_impl::{KeyAction, MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction};
use ironvnc_rfc6143_pdu::initialisation::Rfc6143OwnedServerInit;
use ironvnc_rfc6143_pdu::server::FramebufferUpdate;
use ironvnc_session::{PixelLayout, ReadyToProcess, Session, SessionBuilder, SessionEvent, SetDesktopSizeAction};
use ironvnc_vmware_impl::{VmrcEvent, VmrcPreset};
use ironvnc_vmware_pdu::client_messages::{
    AudioAck, CacheInfo, CacheInfoFlags, ClientCaps, KeyEvent, PointerEvent2, ResolutionRequest, VmrcClientMessage,
};
use ironvnc_vmware_pdu::server_messages::{
    Audio, AudioMixer, SessionClose, VmrcCursorPosition, VmrcCursorState, VmrcLedState, VmrcServerCaps,
    VmrcServerMessage,
};

use crate::common::{
    assert_encoded_expected_message, session_digest_framebuffer_update, session_input_message, session_perform_action,
};

fn session_bootstrap() -> (Session, ReadyToProcess) {
    type LedState = VmrcLedState;

    define_encoding_set! {
        pub struct VmrcEncodingSet => enum VmrcEncoding {
            VmrcCursorPosition,
            VmrcCursorState,
            LedState,
        }
    }

    let (mut session, must_poll) = SessionBuilder::new(
        Box::new(Rfc6143OwnedServerInit {
            framebuffer_width: 1,
            framebuffer_height: 1,
            pixel_format: PixelFormat::RGB888LE,
            name: "".into(),
        }),
        PixelLayout::Rgba,
    )
    .with_encoding_set(VmrcEncodingSet)
    .with_preset(VmrcPreset)
    .build()
    .expect("SessionBuilder::build shouldn't fail with valid parameters");

    let ready_to_process = session.poll_end(must_poll);

    (session, ready_to_process)
}

fn session_receive_server_capabilities(
    session: &mut Session,
    server_caps: VmrcServerCaps,
    ready_to_process: ReadyToProcess,
    out: &mut WriteBuf,
) -> ReadyToProcess {
    let server_msg = VmrcServerMessage::Caps(server_caps);
    let (ready_to_process, mut session_events) =
        session_input_message(session, server_msg, ready_to_process, out).unwrap();

    // Call all session callbacks to register required handlers.
    for event in session_events.drain(..) {
        if let SessionEvent::Callback(callback) = event {
            callback.call(session, out).unwrap();
        }
    }

    ready_to_process
}

fn vmrc_event(events: &[SessionEvent]) -> &VmrcEvent {
    events
        .iter()
        .find_map(|event| match event {
            SessionEvent::Custom(extension) => extension.downcast_ref::<VmrcEvent>(),
            _ => None,
        })
        .expect("VMRC event should be queued")
}

fn assert_framebuffer_update_acknowledge_request_id(
    session: &mut Session,
    ready_to_process: ReadyToProcess,
    out: &mut WriteBuf,
    request_id: u8,
    expected_request_id: i8,
) -> ReadyToProcess {
    // We use the `VmrcCursorState` as a placeholder here.
    let payload = VmrcCursorState::empty().encode_vec().unwrap();
    let mut encoding_data = vec![0; payload.len() + VmrcCursorState::TAG_LENGTH];
    let mut cursor = WriteCursor::new(&mut encoding_data);
    VmrcCursorState::write_data(&mut cursor, &payload).unwrap();

    let message = FramebufferUpdate {
        rectangles: vec![Rectangle {
            header: RectangleHeader {
                x_position: 0,
                y_position: 0,
                width: 0,
                height: 0,
                encoding_type: VmrcCursorState::ID,
            },
            encoding_data: VncSlice::from(encoding_data),
        }],
    };

    let mut frame = message.encode_vec().unwrap();

    // The second bit is a padding that VMRC uses for the `request_id` value.
    frame[1] = request_id;

    let must_poll = session.process_frame(&frame, out, ready_to_process).unwrap();
    let ready_to_process = session.poll_end(must_poll);

    let msg = VmrcClientMessage::decode_owned(out.filled()).unwrap();
    if let VmrcClientMessage::Acknowledge(acknowledge) = msg {
        assert_eq!(expected_request_id, acknowledge.request_id);
    }

    ready_to_process
}

#[test]
fn vmrc_server_caps_message_with_client_caps() {
    let (mut session, ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    // Server sends CLIENT_CAPS capability.
    session_receive_server_capabilities(&mut session, VmrcServerCaps::CLIENT_CAPS, ready_to_process, &mut out);

    // FreeVNC propagate only these caps, so we should propagate only those as well.
    let expected_client_caps: ClientCaps =
        ClientCaps::HEARTBEAT | ClientCaps::AUDIO_ACK | ClientCaps::SET_RECONNECT_TOKEN;

    let expected_msg = VmrcClientMessage::Caps(expected_client_caps);
    assert_encoded_expected_message(expected_msg, &mut out);
}

#[test]
fn vmrc_server_caps_message_with_update_cache_info() {
    let (mut session, ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    // Server sends UPDATE_CACHE_INFO capability.
    session_receive_server_capabilities(
        &mut session,
        VmrcServerCaps::UPDATE_CACHE_INFO,
        ready_to_process,
        &mut out,
    );

    // FreeVNC sends these values, so we should send exactly the same.
    let expected_cache_info: CacheInfo = CacheInfo {
        flags: CacheInfoFlags::REPLAY | CacheInfoFlags::DISABLE_OFFSCREEN_SURFACE,
        cache_size_entries: 1024,
        cache_size_kb: 102400,
    };

    let expected_msg = VmrcClientMessage::CacheInfo(expected_cache_info);
    assert_encoded_expected_message(expected_msg, &mut out);
}

#[test]
fn vmrc_server_audio_message_with_audio_ack_server_capability() {
    let (mut session, mut ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    let audio_timestamp = 5;

    // Server sends AUDIO_ACK capability.
    ready_to_process =
        session_receive_server_capabilities(&mut session, VmrcServerCaps::AUDIO_ACK, ready_to_process, &mut out);

    // Server sends Audio message.
    let server_msg = VmrcServerMessage::Audio(Audio {
        sample_rate: 44100,
        num_channels: 2,
        sample_size: 16,
        container_size: 1,
        audio_timestamp,
        flags: 0,
        data: VncSlice::default(),
    });
    let (_, session_events) = session_input_message(&mut session, server_msg, ready_to_process, &mut out).unwrap();

    let expected_msg = VmrcClientMessage::AudioAck(AudioAck { audio_timestamp });
    assert_encoded_expected_message(expected_msg, &mut out);
    assert_eq!(
        vmrc_event(&session_events),
        &VmrcEvent::Audio(Audio {
            sample_rate: 44100,
            num_channels: 2,
            sample_size: 16,
            container_size: 1,
            audio_timestamp,
            flags: 0,
            data: VncSlice::default(),
        })
    );
}

#[test]
fn vmrc_server_audio_message_without_audio_ack_server_capability() {
    let (mut session, ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    let server_msg = VmrcServerMessage::Audio(Audio {
        sample_rate: 44100,
        num_channels: 2,
        sample_size: 16,
        container_size: 1,
        audio_timestamp: 5,
        flags: 0,
        data: VncSlice::default(),
    });
    let (_, session_events) = session_input_message(&mut session, server_msg, ready_to_process, &mut out).unwrap();

    // The raw packet remains available to the session consumer without an acknowledgement capability.
    assert!(out.filled().is_empty());
    assert!(matches!(vmrc_event(&session_events), VmrcEvent::Audio(_)));
}

#[test]
fn vmrc_server_audio_mixer_message_exposes_event() {
    let (mut session, ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();
    let audio_mixer = AudioMixer {
        channel_id: 1,
        msg_type: 2,
        data: 3,
        flags: 4,
    };

    let (_, session_events) = session_input_message(
        &mut session,
        VmrcServerMessage::AudioMixer(audio_mixer),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert_eq!(vmrc_event(&session_events), &VmrcEvent::AudioMixer(audio_mixer));
}

#[test]
fn vmrc_server_session_close_terminates_and_exposes_reason() {
    let (mut session, ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();
    let session_close = SessionClose { unknown: 42 };

    let (_, session_events) = session_input_message(
        &mut session,
        VmrcServerMessage::SessionClose(session_close),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert_eq!(vmrc_event(&session_events), &VmrcEvent::SessionClosed(session_close));
    assert!(
        session_events
            .iter()
            .any(|event| matches!(event, SessionEvent::Terminate))
    );
}

#[test]
fn vmrc_server_multi_monitor_capability_exposes_event() {
    let (mut session, ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    let (_, session_events) = session_input_message(
        &mut session,
        VmrcServerMessage::Caps(VmrcServerCaps::MULTI_MON),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert_eq!(vmrc_event(&session_events), &VmrcEvent::MultiMonitorAvailable);
}

#[test]
fn vmrc_cursor_position_encoding() {
    let (mut session, ready_to_process) = session_bootstrap();
    let session_events;
    let mut out = WriteBuf::new();

    let x = 5;
    let y = 10;

    let rectangle_header = RectangleHeader {
        x_position: x,
        y_position: y,
        width: 0,
        height: 0,
        encoding_type: VmrcCursorPosition::ID,
    };

    (_, session_events) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        VmrcCursorPosition,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_event = SessionEvent::PointerMoved { x, y };
    assert_eq!(expected_event, session_events[0]);
}

#[test]
fn vmrc_cursor_state_encoding_state_visible() {
    let (mut session, ready_to_process) = session_bootstrap();
    let session_events;
    let mut out = WriteBuf::new();

    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: VmrcCursorState::ID,
    };

    (_, session_events) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        VmrcCursorState::VISIBLE,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_event = SessionEvent::PointerIconRestored;
    assert_eq!(expected_event, session_events[0]);
}

#[test]
fn vmrc_cursor_state_encoding_state_not_visible() {
    let (mut session, ready_to_process) = session_bootstrap();
    let session_events;
    let mut out = WriteBuf::new();

    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: VmrcCursorState::ID,
    };

    (_, session_events) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        VmrcCursorState::empty(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_event = SessionEvent::PointerHidden;
    assert_eq!(expected_event, session_events[0]);
}

#[test]
fn vmrc_led_state_encoding_exposes_event() {
    let (mut session, ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();
    let led_state = VmrcLedState::CAPS_LOCK | VmrcLedState::NUM_LOCK;

    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: VmrcLedState::ID,
    };

    let (_, session_events) =
        session_digest_framebuffer_update(&mut session, rectangle_header, led_state, ready_to_process, &mut out)
            .unwrap();

    assert_eq!(vmrc_event(&session_events), &VmrcEvent::KeyboardLedState(led_state));
}

#[test]
fn vmrc_framebuffer_update_handler_with_update_acknowledge_capability() {
    let (mut session, mut ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    // Server sends UPDATE_ACKNOWLEDGE capability.
    ready_to_process = session_receive_server_capabilities(
        &mut session,
        VmrcServerCaps::UPDATE_ACKNOWLEDGE,
        ready_to_process,
        &mut out,
    );

    // If the server sets `request_id` to 0, we must set it to 1 in the Acknowledge message.
    // Otherwise, we keep `request_id` value unchanged.

    let request_id = 0;
    let expected_request_id = 1;

    ready_to_process = assert_framebuffer_update_acknowledge_request_id(
        &mut session,
        ready_to_process,
        &mut out,
        request_id,
        expected_request_id,
    );

    out.clear();

    let request_id = 5;
    let expected_request_id = 5;

    assert_framebuffer_update_acknowledge_request_id(
        &mut session,
        ready_to_process,
        &mut out,
        request_id,
        expected_request_id,
    );
}

#[test]
fn vmrc_key_action() {
    const VK_1_KEY: u16 = 0x002;

    let (mut session, mut ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    // Server sends KEY_EVENT capability.
    ready_to_process =
        session_receive_server_capabilities(&mut session, VmrcServerCaps::KEY_EVENT, ready_to_process, &mut out);

    let action = KeyAction {
        is_down: true,
        key: Keysym::_1,
    };
    session_perform_action(&mut session, action, ready_to_process, &mut out).unwrap();

    let expected_msg = VmrcClientMessage::KeyEvent(KeyEvent {
        key: VK_1_KEY,
        down_flag: true,
    });
    assert_encoded_expected_message(expected_msg, &mut out);
}

#[test]
fn vmrc_set_desktop_size_action() {
    let (mut session, mut ready_to_process) = session_bootstrap();
    let mut session_events;
    let mut out = WriteBuf::new();

    // Server sends REQUEST_RESOLUTION capability.
    let server_msg = VmrcServerMessage::Caps(VmrcServerCaps::REQUEST_RESOLUTION);
    (ready_to_process, session_events) =
        session_input_message(&mut session, server_msg, ready_to_process, &mut out).unwrap();

    // Check whether client enables resizing.
    assert_eq!(
        SessionEvent::FramebufferSetResizing { enabled: true },
        session_events[1]
    );

    // Call all session callbacks to register required handlers.
    for event in session_events.drain(..) {
        if let SessionEvent::Callback(callback) = event {
            callback.call(&mut session, &mut out).unwrap();
        }
    }

    let new_width = 10u8;
    let new_height = 10u8;

    let action = SetDesktopSizeAction {
        width: u16::from(new_width),
        height: u16::from(new_height),
        flags: 0,
    };
    session_perform_action(&mut session, action, ready_to_process, &mut out).unwrap();

    let expected_msg = VmrcClientMessage::ResolutionRequest(ResolutionRequest {
        width: i16::from(new_width),
        height: i16::from(new_height),
    });
    assert_encoded_expected_message(expected_msg, &mut out);
}

#[test]
fn vmrc_mouse_button_action() {
    const LEFT_MOUSE_BUTTON_MASK: u32 = 0b0000_0001;

    let (mut session, mut ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    // The server sends its capabilities. Then, the client registers handlers for mouse-related actions.
    ready_to_process =
        session_receive_server_capabilities(&mut session, VmrcServerCaps::empty(), ready_to_process, &mut out);

    let action = MouseButtonAction {
        is_down: true,
        button: MouseButton::Left,
    };
    session_perform_action(&mut session, action, ready_to_process, &mut out).unwrap();

    let expected_msg = VmrcClientMessage::PointerEvent2(PointerEvent2 {
        is_absolute: PointerEvent2::IS_ABSOLUTE,
        mouse_x: 0,
        mouse_y: 0,
        mouse_button_mask: LEFT_MOUSE_BUTTON_MASK,
        wheel_delta_x: 0,
        wheel_delta_y: 0,
    });
    assert_encoded_expected_message(expected_msg, &mut out);
}

#[test]
fn vmrc_move_pointer_action() {
    let (mut session, mut ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    // The server sends its capabilities. Then, the client registers handlers for mouse-related actions.
    ready_to_process =
        session_receive_server_capabilities(&mut session, VmrcServerCaps::empty(), ready_to_process, &mut out);

    let pointer_x = 1;
    let pointer_y = 1;

    let action = MovePointerAction {
        x: pointer_x,
        y: pointer_y,
    };
    session_perform_action(&mut session, action, ready_to_process, &mut out).unwrap();

    let expected_msg = VmrcClientMessage::PointerEvent2(PointerEvent2 {
        is_absolute: PointerEvent2::IS_ABSOLUTE,
        mouse_x: u32::from(pointer_x),
        mouse_y: u32::from(pointer_y),
        mouse_button_mask: 0,
        wheel_delta_x: 0,
        wheel_delta_y: 0,
    });
    assert_encoded_expected_message(expected_msg, &mut out);
}

#[test]
fn vmrc_mouse_wheel_action() {
    let (mut session, mut ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    // The server sends its capabilities. Then, the client registers handlers for mouse-related actions.
    ready_to_process =
        session_receive_server_capabilities(&mut session, VmrcServerCaps::empty(), ready_to_process, &mut out);

    let action = MouseWheelAction {
        delta_line_x: 1.0,
        delta_line_y: -2.0,
    };
    session_perform_action(&mut session, action, ready_to_process, &mut out).unwrap();

    let expected_msg = VmrcClientMessage::PointerEvent2(PointerEvent2 {
        is_absolute: PointerEvent2::IS_ABSOLUTE,
        mouse_x: 0,
        mouse_y: 0,
        mouse_button_mask: 0,
        wheel_delta_x: 1,
        wheel_delta_y: -1,
    });
    assert_encoded_expected_message(expected_msg, &mut out);

    let expected_msg = VmrcClientMessage::PointerEvent2(PointerEvent2 {
        is_absolute: PointerEvent2::IS_ABSOLUTE,
        mouse_x: 0,
        mouse_y: 0,
        mouse_button_mask: 0,
        wheel_delta_x: 0,
        wheel_delta_y: -1,
    });
    assert_encoded_expected_message(expected_msg, &mut out);
}

#[test]
fn vmrc_touch_wheel_action() {
    let (mut session, mut ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    // The server sends its capabilities. Then, the client registers handlers for mouse-related actions.
    ready_to_process =
        session_receive_server_capabilities(&mut session, VmrcServerCaps::empty(), ready_to_process, &mut out);

    let action = TouchWheelAction {
        delta_pixel_x: -100.0,
        delta_pixel_y: 90.0,
        state: TouchPhase::Started,
    };
    session_perform_action(&mut session, action, ready_to_process, &mut out).unwrap();

    // We are mapping pixels to lines using a 1:50 scale.

    let expected_msg = VmrcClientMessage::PointerEvent2(PointerEvent2 {
        is_absolute: PointerEvent2::IS_ABSOLUTE,
        mouse_x: 0,
        mouse_y: 0,
        mouse_button_mask: 0,
        wheel_delta_x: -1,
        wheel_delta_y: 1,
    });
    assert_encoded_expected_message(expected_msg, &mut out);

    let expected_msg = VmrcClientMessage::PointerEvent2(PointerEvent2 {
        is_absolute: PointerEvent2::IS_ABSOLUTE,
        mouse_x: 0,
        mouse_y: 0,
        mouse_button_mask: 0,
        wheel_delta_x: -1,
        wheel_delta_y: 0,
    });
    assert_encoded_expected_message(expected_msg, &mut out);
}
