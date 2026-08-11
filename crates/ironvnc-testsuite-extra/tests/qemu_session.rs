use ironvnc_core::{
    DecodeOwned as _, Encode as _, EncodingId, EncodingSet as _, PixelFormat, Rectangle, RectangleHeader, VncSlice,
    WriteBuf, define_encoding_set,
};
use ironvnc_input::MouseButton;
use ironvnc_qemu_impl::{QemuAudioAction, QemuCapabilities, QemuEvent, QemuExtendedKeyAction, QemuPreset};
use ironvnc_qemu_pdu::client::{QemuAudioFormat, QemuClientMessage};
use ironvnc_qemu_pdu::encoding::{
    Audio, ExtendedKeyEvent, PointerMotionChange, PointerMotionMode, QemuEncodingSet, QemuLedState,
};
use ironvnc_qemu_pdu::server::QemuServerMessage;
use ironvnc_qemu_pdu::{AudioChannels, AudioSampleFormat};
use ironvnc_rfc6143_impl::{MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction, rfc6143_preset};
use ironvnc_rfc6143_pdu::client::{MouseButtonMask, PointerEvent, SetEncodings};
use ironvnc_rfc6143_pdu::encoding::Raw;
use ironvnc_rfc6143_pdu::initialisation::Rfc6143OwnedServerInit;
use ironvnc_rfc6143_pdu::server::FramebufferUpdate;
use ironvnc_session::{PixelLayout, ReadyToProcess, Session, SessionBuilder, SessionEvent, SessionResult};

use crate::common::{
    assert_encoded_expected_message, session_digest_framebuffer_update, session_input_message, session_perform_action,
};

define_encoding_set! {
    struct QemuClientEncodingSet => enum QemuClientEncoding {
        Raw,
        PointerMotionChange,
        ExtendedKeyEvent,
        Audio,
        QemuLedState,
    }
}

fn session_bootstrap() -> (Session, ReadyToProcess) {
    let (mut session, must_poll) = SessionBuilder::new(
        Box::new(Rfc6143OwnedServerInit {
            framebuffer_width: 100,
            framebuffer_height: 100,
            pixel_format: PixelFormat::RGB888LE,
            name: "".into(),
        }),
        PixelLayout::Rgba,
    )
    .with_encoding_set(QemuClientEncodingSet)
    .with_preset(rfc6143_preset)
    .with_preset(QemuPreset)
    .build()
    .expect("SessionBuilder::build shouldn't fail with valid parameters");

    let ready_to_process = session.poll_end(must_poll);
    (session, ready_to_process)
}

fn qemu_event(events: &[SessionEvent]) -> &QemuEvent {
    events
        .iter()
        .find_map(|event| match event {
            SessionEvent::Custom(extension) => extension.downcast_ref::<QemuEvent>(),
            _ => None,
        })
        .expect("QEMU event should be queued")
}

fn session_input_pseudo_rectangle(
    session: &mut Session,
    header: RectangleHeader,
    ready_to_process: ReadyToProcess,
    out: &mut WriteBuf,
) -> SessionResult<(ReadyToProcess, Vec<SessionEvent>)> {
    let frame = FramebufferUpdate {
        rectangles: vec![Rectangle {
            header,
            encoding_data: VncSlice::default(),
        }],
    }
    .encode_vec()?;
    let must_poll = session.process_frame(&frame, out, ready_to_process)?;

    let mut events = Vec::new();
    while let Some(event) = session.pop_event(&must_poll) {
        events.push(event);
    }
    Ok((session.poll_end(must_poll), events))
}

#[test]
fn qemu_combined_encoding_set_is_caller_selected() {
    assert_eq!(
        QemuClientEncodingSet.values(),
        [
            EncodingId::RAW,
            EncodingId::QEMU_POINTER_MOTION_CHANGE,
            EncodingId::QEMU_EXTENDED_KEY_EVENT,
            EncodingId::QEMU_AUDIO,
            EncodingId::QEMU_LED_STATE,
        ]
    );
    assert_eq!(&QemuClientEncodingSet.values()[1..], QemuEncodingSet.values());
}

#[test]
fn qemu_preset_does_not_override_the_caller_selected_encoding_set() {
    let (mut session, must_poll) = SessionBuilder::new(
        Box::new(Rfc6143OwnedServerInit {
            framebuffer_width: 100,
            framebuffer_height: 100,
            pixel_format: PixelFormat::RGB888LE,
            name: "".into(),
        }),
        PixelLayout::Rgba,
    )
    .with_encoding_set(QemuClientEncodingSet)
    .with_preset(rfc6143_preset)
    .with_preset(QemuPreset)
    .build()
    .unwrap();
    let mut out = WriteBuf::new();

    while let Some(event) = session.pop_event(&must_poll) {
        if let SessionEvent::Callback(callback) = event {
            callback.call(&mut session, &mut out).unwrap();
        }
    }

    let set_encodings = SetEncodings::decode_owned(out.filled()).unwrap();
    assert_eq!(set_encodings.encodings, QemuClientEncodingSet.values());
}

#[test]
fn qemu_audio_server_messages_emit_owned_events() {
    let (mut session, ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    let (ready_to_process, events) =
        session_input_message(&mut session, QemuServerMessage::AudioBegin, ready_to_process, &mut out).unwrap();
    assert_eq!(qemu_event(&events), &QemuEvent::AudioBegin);

    let (ready_to_process, events) = session_input_message(
        &mut session,
        QemuServerMessage::AudioData(VncSlice::from_slice(&[1, 2, 3])),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_eq!(qemu_event(&events), &QemuEvent::AudioData(vec![1, 2, 3]));

    let (_, events) =
        session_input_message(&mut session, QemuServerMessage::AudioEnd, ready_to_process, &mut out).unwrap();
    assert_eq!(qemu_event(&events), &QemuEvent::AudioEnd);
}

#[test]
fn qemu_pseudo_rectangles_update_capabilities_and_emit_events() {
    let (mut session, mut ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    assert_eq!(
        session.ctx().extensions.get::<QemuCapabilities>(),
        Some(&QemuCapabilities::default())
    );

    (ready_to_process, _) = session_input_pseudo_rectangle(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: EncodingId::QEMU_EXTENDED_KEY_EVENT,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert!(
        session
            .ctx()
            .extensions
            .get::<QemuCapabilities>()
            .unwrap()
            .extended_key_event_supported
    );
    out.clear();

    (ready_to_process, _) = session_input_pseudo_rectangle(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: EncodingId::QEMU_AUDIO,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert!(
        session
            .ctx()
            .extensions
            .get::<QemuCapabilities>()
            .unwrap()
            .audio_supported
    );
    out.clear();

    let events;
    (ready_to_process, events) = session_input_pseudo_rectangle(
        &mut session,
        RectangleHeader {
            x_position: PointerMotionMode::Relative.x_position(),
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: EncodingId::QEMU_POINTER_MOTION_CHANGE,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    let capabilities = session.ctx().extensions.get::<QemuCapabilities>().unwrap();
    assert!(capabilities.pointer_motion_change_supported);
    assert_eq!(capabilities.pointer_motion_mode, PointerMotionMode::Relative);
    assert_eq!(
        qemu_event(&events),
        &QemuEvent::PointerMotionModeChanged(PointerMotionMode::Relative)
    );
    out.clear();

    let led_state = QemuLedState::CAPS_LOCK | QemuLedState::NUM_LOCK;
    let (_, events) = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: EncodingId::QEMU_LED_STATE,
        },
        led_state,
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert!(
        session
            .ctx()
            .extensions
            .get::<QemuCapabilities>()
            .unwrap()
            .led_state_supported
    );
    assert_eq!(qemu_event(&events), &QemuEvent::KeyboardLedState(led_state));
}

#[test]
fn qemu_actions_require_capability_negotiation() {
    let (mut session, ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    assert!(session_perform_action(&mut session, QemuAudioAction::Enable, ready_to_process, &mut out).is_err());
    assert!(out.filled().is_empty());

    let (mut session, mut ready_to_process) = session_bootstrap();
    (ready_to_process, _) = session_input_pseudo_rectangle(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: EncodingId::QEMU_AUDIO,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    out.clear();

    (_, _) = session_perform_action(&mut session, QemuAudioAction::Enable, ready_to_process, &mut out).unwrap();
    assert_encoded_expected_message(QemuClientMessage::AudioEnable, &mut out);

    let format = QemuAudioFormat {
        sample_format: AudioSampleFormat::S16,
        channels: AudioChannels::Stereo,
        frequency: 48_000,
    };
    let (mut session, mut ready_to_process) = session_bootstrap();
    (ready_to_process, _) = session_input_pseudo_rectangle(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: EncodingId::QEMU_AUDIO,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    out.clear();
    (_, _) = session_perform_action(
        &mut session,
        QemuAudioAction::SetFormat(format),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_encoded_expected_message(QemuClientMessage::AudioSetFormat(format), &mut out);

    let (mut session, ready_to_process) = session_bootstrap();
    assert!(
        session_perform_action(
            &mut session,
            QemuExtendedKeyAction {
                is_down: true,
                keysym: 0xff0d,
                keycode: 0x1c,
            },
            ready_to_process,
            &mut out,
        )
        .is_err()
    );
    assert!(out.filled().is_empty());

    let (mut session, mut ready_to_process) = session_bootstrap();
    (ready_to_process, _) = session_input_pseudo_rectangle(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: EncodingId::QEMU_EXTENDED_KEY_EVENT,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    out.clear();

    (_, _) = session_perform_action(
        &mut session,
        QemuExtendedKeyAction {
            is_down: true,
            keysym: 0xff0d,
            keycode: 0x1c,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_encoded_expected_message(
        QemuClientMessage::ExtendedKeyEvent {
            down_flag: true,
            keysym: 0xff0d,
            keycode: 0x1c,
        },
        &mut out,
    );
}

#[test]
fn qemu_default_pointer_mode_preserves_standard_absolute_input() {
    let (mut session, ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();
    session.ctx_mut().current_display_mut().scale_factor = 2.;

    (_, _) = session_perform_action(
        &mut session,
        MovePointerAction { x: 10, y: 6 },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert_encoded_expected_message(
        PointerEvent {
            button_mask: MouseButtonMask::empty(),
            x_position: 5,
            y_position: 3,
        },
        &mut out,
    );
}

#[test]
fn qemu_relative_pointer_mode_encodes_deltas_and_zeroes_button_and_wheel_coordinates() {
    let (mut session, mut ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    (ready_to_process, _) = session_input_pseudo_rectangle(
        &mut session,
        RectangleHeader {
            x_position: PointerMotionMode::Relative.x_position(),
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: EncodingId::QEMU_POINTER_MOTION_CHANGE,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    out.clear();
    session.ctx_mut().current_display_mut().scale_factor = 2.;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        MovePointerAction { x: 10, y: 6 },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_encoded_expected_message(
        PointerEvent {
            button_mask: MouseButtonMask::empty(),
            x_position: 0x8004,
            y_position: 0x8002,
        },
        &mut out,
    );

    (ready_to_process, _) = session_perform_action(
        &mut session,
        MovePointerAction { x: 4, y: 10 },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_encoded_expected_message(
        PointerEvent {
            button_mask: MouseButtonMask::empty(),
            x_position: 0x7ffc,
            y_position: 0x8001,
        },
        &mut out,
    );

    (ready_to_process, _) = session_perform_action(
        &mut session,
        MouseButtonAction {
            is_down: true,
            button: MouseButton::Left,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_encoded_expected_message(
        PointerEvent {
            button_mask: MouseButtonMask::LEFT,
            x_position: 0x7fff,
            y_position: 0x7fff,
        },
        &mut out,
    );

    (_, _) = session_perform_action(
        &mut session,
        MouseWheelAction {
            delta_line_x: 0.,
            delta_line_y: 1.,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_encoded_expected_message(
        PointerEvent {
            button_mask: MouseButtonMask::LEFT | MouseButtonMask::WHEEL_UP,
            x_position: 0x7fff,
            y_position: 0x7fff,
        },
        &mut out,
    );
    assert_encoded_expected_message(
        PointerEvent {
            button_mask: MouseButtonMask::LEFT,
            x_position: 0x7fff,
            y_position: 0x7fff,
        },
        &mut out,
    );
}

#[test]
fn qemu_relative_pointer_mode_splits_large_deltas() {
    let (mut session, mut ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    (ready_to_process, _) = session_input_pseudo_rectangle(
        &mut session,
        RectangleHeader {
            x_position: PointerMotionMode::Relative.x_position(),
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: EncodingId::QEMU_POINTER_MOTION_CHANGE,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    out.clear();

    (_, _) = session_perform_action(
        &mut session,
        MovePointerAction { x: u16::MAX, y: 0 },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_encoded_expected_message(
        PointerEvent {
            button_mask: MouseButtonMask::empty(),
            x_position: u16::MAX,
            y_position: 0x7fff,
        },
        &mut out,
    );
    assert_encoded_expected_message(
        PointerEvent {
            button_mask: MouseButtonMask::empty(),
            x_position: 0xfffe,
            y_position: 0x7fff,
        },
        &mut out,
    );
}

#[test]
fn qemu_relative_touch_wheel_zeroes_pointer_coordinates() {
    let (mut session, mut ready_to_process) = session_bootstrap();
    let mut out = WriteBuf::new();

    (ready_to_process, _) = session_input_pseudo_rectangle(
        &mut session,
        RectangleHeader {
            x_position: PointerMotionMode::Relative.x_position(),
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: EncodingId::QEMU_POINTER_MOTION_CHANGE,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    out.clear();

    (_, _) = session_perform_action(
        &mut session,
        TouchWheelAction {
            delta_pixel_x: 50.,
            delta_pixel_y: 0.,
            state: ironvnc_input::TouchPhase::Started,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_encoded_expected_message(
        PointerEvent {
            button_mask: MouseButtonMask::WHEEL_RIGHT,
            x_position: 0x7fff,
            y_position: 0x7fff,
        },
        &mut out,
    );
    assert_encoded_expected_message(
        PointerEvent {
            button_mask: MouseButtonMask::empty(),
            x_position: 0x7fff,
            y_position: 0x7fff,
        },
        &mut out,
    );
}
