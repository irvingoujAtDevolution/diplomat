use alloc::vec::Vec;

use ironvnc_core::{
    Decode as _, Encode as _, EncodingId, Error, ErrorContext, FindLength as _, RectangleHeader, TypeTag as _, WriteBuf,
};
use ironvnc_input::TouchPhase;
use ironvnc_qemu_pdu::client::{QemuAudioFormat, QemuClientMessage};
use ironvnc_qemu_pdu::encoding::{PointerMotionMode, QemuLedState};
use ironvnc_qemu_pdu::server::QemuServerMessage;
use ironvnc_rfc6143_impl::{
    MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction, make_pointer_event_from_mouse_action,
    make_pointer_event_from_pointer_move_action, on_mouse_button as on_rfc_mouse_button,
    on_mouse_wheel as on_rfc_mouse_wheel, on_pointer_move as on_rfc_pointer_move, on_touch_wheel as on_rfc_touch_wheel,
};
use ironvnc_rfc6143_pdu::client::{MouseButtonMask, PointerEvent};
use ironvnc_session::{
    Extension, MessageHandler, Session, SessionAction, SessionCtx, SessionEvent, SessionPreset, SessionResult,
    make_action_handler, make_rectangle_handler,
};

/// QEMU extension capabilities discovered during a session.
///
/// A [`QemuPreset`] inserts this context before processing server messages.
/// QEMU starts in absolute pointer mode, matching FreeVNC's behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QemuCapabilities {
    /// Whether the server has sent the extended-key-event pseudo-rectangle.
    pub extended_key_event_supported: bool,
    /// Whether the server has sent the audio pseudo-rectangle.
    pub audio_supported: bool,
    /// Whether the server has sent the pointer-motion pseudo-rectangle.
    pub pointer_motion_change_supported: bool,
    /// Whether the server has sent the LED-state pseudo-rectangle.
    pub led_state_supported: bool,
    /// The pointer-coordinate mode last announced by the server.
    pub pointer_motion_mode: PointerMotionMode,
}

impl Default for QemuCapabilities {
    fn default() -> Self {
        Self {
            extended_key_event_supported: false,
            audio_supported: false,
            pointer_motion_change_supported: false,
            led_state_supported: false,
            pointer_motion_mode: PointerMotionMode::Absolute,
        }
    }
}

/// QEMU-specific data received from the server.
///
/// Audio data is owned so session consumers can retain it after processing the
/// input frame. Playback and buffering policy remains the consumer's concern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QemuEvent {
    /// The server is beginning an audio stream.
    AudioBegin,
    /// The server ended its audio stream.
    AudioEnd,
    /// A chunk of audio data from the server.
    AudioData(Vec<u8>),
    /// The remote keyboard lock-key state changed.
    KeyboardLedState(QemuLedState),
    /// The server changed whether pointer coordinates are relative or absolute.
    PointerMotionModeChanged(PointerMotionMode),
}

/// Controls QEMU audio transmission and format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QemuAudioAction {
    /// Request that the server start sending audio.
    Enable,
    /// Request that the server stop sending audio.
    Disable,
    /// Select the format used for server audio data.
    SetFormat(QemuAudioFormat),
}

impl SessionAction for QemuAudioAction {}

/// Sends a QEMU extended key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QemuExtendedKeyAction {
    /// Whether the key is pressed (`true`) or released (`false`).
    pub is_down: bool,
    /// X11 keysym.
    pub keysym: u32,
    /// PC keycode.
    pub keycode: u32,
}

impl SessionAction for QemuExtendedKeyAction {}

/// Registers handlers for QEMU VNC extensions.
#[derive(Debug, Default, Clone, Copy)]
pub struct QemuPreset;

impl SessionPreset for QemuPreset {
    fn apply(&mut self, session: &mut Session) -> SessionResult<()> {
        session.ctx_mut().extensions.insert(QemuCapabilities::default());

        session.register_message_handler(QemuServerMessageHandler);
        session.register_rectangle_handler(make_rectangle_handler((
            EncodingId::QEMU_POINTER_MOTION_CHANGE,
            on_pointer_motion_change,
        )));
        session.register_rectangle_handler(make_rectangle_handler((
            EncodingId::QEMU_EXTENDED_KEY_EVENT,
            on_extended_key_event_support,
        )));
        session.register_rectangle_handler(make_rectangle_handler((EncodingId::QEMU_AUDIO, on_audio_support)));
        session.register_rectangle_handler(make_rectangle_handler(on_led_state));

        session.register_action_handler(make_action_handler(on_audio_action));
        session.register_action_handler(make_action_handler(on_extended_key_action));

        Ok(())
    }

    fn post_apply(&mut self, session: &mut Session) {
        // Override the standard RFB pointer handlers after all presets have
        // registered theirs. The handlers delegate to RFC 6143 in absolute
        // mode, so the default behavior remains unchanged.
        session.register_action_handler(make_action_handler(on_pointer_move));
        session.register_action_handler(make_action_handler(on_mouse_button));
        session.register_action_handler(make_action_handler(on_mouse_wheel));
        session.register_action_handler(make_action_handler(on_touch_wheel));
    }
}

struct QemuServerMessageHandler;

impl MessageHandler for QemuServerMessageHandler {
    fn interest(&self) -> u8 {
        QemuServerMessage::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        QemuServerMessage::find_frame_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], _: &mut WriteBuf) -> SessionResult<()> {
        let event = match QemuServerMessage::decode(frame)? {
            QemuServerMessage::AudioBegin => QemuEvent::AudioBegin,
            QemuServerMessage::AudioEnd => QemuEvent::AudioEnd,
            QemuServerMessage::AudioData(data) => QemuEvent::AudioData(data.as_bytes().to_vec()),
        };

        ctx.event_queue.enqueue(SessionEvent::Custom(Extension::new(event)));
        Ok(())
    }
}

fn on_pointer_motion_change(ctx: &mut SessionCtx, header: RectangleHeader, _: &[u8]) -> SessionResult<()> {
    let mode = PointerMotionMode::from_x_position(header.x_position)?;
    let capabilities = qemu_capabilities_mut(ctx)?;
    capabilities.pointer_motion_change_supported = true;
    capabilities.pointer_motion_mode = mode;

    ctx.event_queue.enqueue(SessionEvent::Custom(Extension::new(
        QemuEvent::PointerMotionModeChanged(mode),
    )));
    Ok(())
}

fn on_extended_key_event_support(ctx: &mut SessionCtx, _: RectangleHeader, _: &[u8]) -> SessionResult<()> {
    qemu_capabilities_mut(ctx)?.extended_key_event_supported = true;
    Ok(())
}

fn on_audio_support(ctx: &mut SessionCtx, _: RectangleHeader, _: &[u8]) -> SessionResult<()> {
    qemu_capabilities_mut(ctx)?.audio_supported = true;
    Ok(())
}

fn on_led_state(led_state: QemuLedState, ctx: &mut SessionCtx, _: RectangleHeader) -> SessionResult<()> {
    qemu_capabilities_mut(ctx)?.led_state_supported = true;
    ctx.event_queue
        .enqueue(SessionEvent::Custom(Extension::new(QemuEvent::KeyboardLedState(
            led_state,
        ))));
    Ok(())
}

fn on_audio_action(action: QemuAudioAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    if !qemu_capabilities(ctx)?.audio_supported {
        return Err(qemu_session_error("qemu audio action requested before audio capability negotiation").into());
    }

    let message = match action {
        QemuAudioAction::Enable => QemuClientMessage::AudioEnable,
        QemuAudioAction::Disable => QemuClientMessage::AudioDisable,
        QemuAudioAction::SetFormat(format) => QemuClientMessage::AudioSetFormat(format),
    };
    message.encode_buf(out)?;
    Ok(())
}

fn on_extended_key_action(
    QemuExtendedKeyAction {
        is_down,
        keysym,
        keycode,
    }: QemuExtendedKeyAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    if !qemu_capabilities(ctx)?.extended_key_event_supported {
        return Err(qemu_session_error(
            "qemu extended key action requested before extended-key capability negotiation",
        )
        .into());
    }

    QemuClientMessage::ExtendedKeyEvent {
        down_flag: is_down,
        keysym,
        keycode,
    }
    .encode_buf(out)?;
    Ok(())
}

fn on_pointer_move(action: MovePointerAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    if pointer_motion_mode(ctx)? == PointerMotionMode::Absolute {
        return on_rfc_pointer_move(action, ctx, out);
    }

    // Reuse the RFC 6143 conversion so relative movement has the same scale
    // rounding as regular pointer input before taking the difference.
    let previous = make_pointer_event_from_pointer_move_action(
        MovePointerAction {
            x: ctx.pointer.x,
            y: ctx.pointer.y,
        },
        ctx,
    )?;
    let target = make_pointer_event_from_pointer_move_action(action, ctx)?;

    encode_relative_pointer_moves(
        target.button_mask,
        i32::from(target.x_position) - i32::from(previous.x_position),
        i32::from(target.y_position) - i32::from(previous.y_position),
        out,
    )?;
    Ok(())
}

fn on_mouse_button(action: MouseButtonAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    if pointer_motion_mode(ctx)? == PointerMotionMode::Absolute {
        return on_rfc_mouse_button(action, ctx, out);
    }

    if let Some(pointer_event) = make_pointer_event_from_mouse_action(action, ctx)? {
        relative_pointer_event(pointer_event.button_mask).encode_buf(out)?;
    }
    Ok(())
}

fn on_mouse_wheel(action: MouseWheelAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    if pointer_motion_mode(ctx)? == PointerMotionMode::Absolute {
        return on_rfc_mouse_wheel(action, ctx, out);
    }

    on_relative_wheel(action.delta_line_x, action.delta_line_y, ctx, out)
}

fn on_touch_wheel(action: TouchWheelAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    if pointer_motion_mode(ctx)? == PointerMotionMode::Absolute {
        return on_rfc_touch_wheel(action, ctx, out);
    }

    const PIXELS_TO_LINE_SCALE: f32 = 1. / 50.;
    on_relative_wheel(
        action.delta_pixel_x * PIXELS_TO_LINE_SCALE,
        action.delta_pixel_y * PIXELS_TO_LINE_SCALE,
        ctx,
        out,
    )?;

    if action.state == TouchPhase::Ended || action.state == TouchPhase::Cancelled {
        ctx.pointer.wheel_delta_x_acc = 0.;
        ctx.pointer.wheel_delta_y_acc = 0.;
    }
    Ok(())
}

fn on_relative_wheel(
    delta_line_x: f32,
    delta_line_y: f32,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    ctx.pointer.wheel_delta_x_acc += delta_line_x;
    ctx.pointer.wheel_delta_y_acc += delta_line_y;

    while ctx.pointer.wheel_delta_x_acc.abs() > 0.99 || ctx.pointer.wheel_delta_y_acc.abs() > 0.99 {
        let mut mask_with_wheel = ctx.pointer.button_mask;

        if ctx.pointer.wheel_delta_x_acc > 0.99 {
            mask_with_wheel.insert(MouseButtonMask::WHEEL_RIGHT);
            ctx.pointer.wheel_delta_x_acc -= 1.;
        } else if ctx.pointer.wheel_delta_x_acc < -0.99 {
            mask_with_wheel.insert(MouseButtonMask::WHEEL_LEFT);
            ctx.pointer.wheel_delta_x_acc += 1.;
        }

        if ctx.pointer.wheel_delta_y_acc > 0.99 {
            mask_with_wheel.insert(MouseButtonMask::WHEEL_UP);
            ctx.pointer.wheel_delta_y_acc -= 1.;
        } else if ctx.pointer.wheel_delta_y_acc < -0.99 {
            mask_with_wheel.insert(MouseButtonMask::WHEEL_DOWN);
            ctx.pointer.wheel_delta_y_acc += 1.;
        }

        relative_pointer_event(mask_with_wheel).encode_buf(out)?;
        relative_pointer_event(ctx.pointer.button_mask).encode_buf(out)?;
    }

    Ok(())
}

fn relative_pointer_event(button_mask: MouseButtonMask) -> PointerEvent {
    PointerEvent {
        button_mask,
        x_position: QEMU_RELATIVE_POINTER_ZERO,
        y_position: QEMU_RELATIVE_POINTER_ZERO,
    }
}

fn encode_relative_pointer_moves(
    button_mask: MouseButtonMask,
    mut delta_x: i32,
    mut delta_y: i32,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    while delta_x != 0 || delta_y != 0 {
        let x = relative_delta_chunk(delta_x);
        let y = relative_delta_chunk(delta_y);
        delta_x -= x;
        delta_y -= y;

        PointerEvent {
            button_mask,
            x_position: signed_delta_to_wire(x)?,
            y_position: signed_delta_to_wire(y)?,
        }
        .encode_buf(out)?;
    }

    Ok(())
}

fn relative_delta_chunk(delta: i32) -> i32 {
    delta.clamp(QEMU_RELATIVE_POINTER_MIN, QEMU_RELATIVE_POINTER_MAX)
}

fn signed_delta_to_wire(delta: i32) -> SessionResult<u16> {
    if !(QEMU_RELATIVE_POINTER_MIN..=QEMU_RELATIVE_POINTER_MAX).contains(&delta) {
        return Err(qemu_session_error("qemu relative pointer movement exceeds the wire range").into());
    }

    u16::try_from(delta + i32::from(QEMU_RELATIVE_POINTER_ZERO))
        .map_err(|_| qemu_session_error("qemu relative pointer movement cannot be represented on the wire").into())
}

const QEMU_RELATIVE_POINTER_MIN: i32 = -0x7fff;
const QEMU_RELATIVE_POINTER_MAX: i32 = 0x8000;
const QEMU_RELATIVE_POINTER_ZERO: u16 = 0x7fff;

fn pointer_motion_mode(ctx: &SessionCtx) -> SessionResult<PointerMotionMode> {
    Ok(qemu_capabilities(ctx)?.pointer_motion_mode)
}

fn qemu_capabilities(ctx: &SessionCtx) -> SessionResult<&QemuCapabilities> {
    ctx.extensions
        .get::<QemuCapabilities>()
        .ok_or_else(|| qemu_session_error("qemu capabilities must be present when QemuPreset handlers run").into())
}

fn qemu_capabilities_mut(ctx: &mut SessionCtx) -> SessionResult<&mut QemuCapabilities> {
    ctx.extensions
        .get_mut::<QemuCapabilities>()
        .ok_or_else(|| qemu_session_error("qemu capabilities must be present when QemuPreset handlers run").into())
}

fn qemu_session_error(reason: &'static str) -> Error {
    Error::Other {
        context: ErrorContext::new("qemu session").with_reason(reason),
    }
}
