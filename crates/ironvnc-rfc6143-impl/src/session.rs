use anyhow::Context as _;
use ironvnc_core::{
    self, CheckedPixelFormat, Decode as _, Encode as _, EncodingId, FindLength as _, TypeTag as _, VncStr, WriteBuf,
};
use ironvnc_input::{Keysym, MouseButton, TouchPhase};
use ironvnc_rfc6143_pdu::client::{ClientCutText, KeyEvent, MouseButtonMask, PointerEvent};
use ironvnc_rfc6143_pdu::server::{Bell, ServerCutText, SetColorMapEntries};
use ironvnc_session::{
    MessageHandler, Session, SessionAction, SessionCtx, SessionEvent, SessionResult, make_action_handler,
    make_message_handler,
};
use tracing::{debug, trace, warn};

use crate::cursor::CursorImageDecoder;

pub fn rfc6143_preset(session: &mut Session) -> SessionResult<()> {
    session.register_message_handler(make_message_handler(on_bell));
    session.register_message_handler(make_message_handler(on_set_color_map_entries));
    session.register_message_handler(ServerCutTextHandler);

    let source_pixel_format = CheckedPixelFormat::new(session.ctx().current_display().pixel_format)
        .context("source pixel format is not well-formed")?;

    let raw_decoder = crate::raw::RawDecoder::new(source_pixel_format).context("failed to initialize Raw decoder")?;
    session.register_rectangle_handler((EncodingId::RAW, raw_decoder.clone()));
    session.register_rectangle_handler(CursorImageDecoder::new(raw_decoder));

    session.register_action_handler(make_action_handler(on_key));
    session.register_action_handler(make_action_handler(on_pointer_move));
    session.register_action_handler(make_action_handler(on_mouse_button));
    session.register_action_handler(make_action_handler(on_mouse_wheel));
    session.register_action_handler(make_action_handler(on_touch_wheel));
    session.register_action_handler(make_action_handler(on_cut_text));

    Ok(())
}

pub fn on_bell(_: Bell) -> SessionResult<()> {
    debug!("Chime! Got a Bell message from the server");
    Ok(())
}

pub fn on_set_color_map_entries(_: SetColorMapEntries) -> SessionResult<()> {
    warn!("Server sent SetColorMapEntries. IronVNC ignores it");
    Ok(())
}

// We can’t use the nice free-standing function syntax for this message, because ServerCutText<'_> is not 'static.
pub struct ServerCutTextHandler;

impl MessageHandler for ServerCutTextHandler {
    fn interest(&self) -> u8 {
        ServerCutText::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, ironvnc_core::Error> {
        ServerCutText::find_frame_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], _: &mut WriteBuf) -> SessionResult<()> {
        let server_cut_text = ServerCutText::decode(frame)?;
        ctx.event_queue
            .enqueue(SessionEvent::Clipboard(ironvnc_clipboard_types::Clipboard::new_text(
                String::from_utf8(server_cut_text.clipboard.text.to_vec())?,
            )));

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyAction {
    pub is_down: bool,
    pub key: Keysym,
}

impl SessionAction for KeyAction {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MovePointerAction {
    pub x: u16,
    pub y: u16,
}

impl SessionAction for MovePointerAction {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseWheelAction {
    pub delta_line_x: f32,
    pub delta_line_y: f32,
}

impl SessionAction for MouseWheelAction {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchWheelAction {
    pub delta_pixel_x: f32,
    pub delta_pixel_y: f32,
    pub state: TouchPhase,
}

impl SessionAction for TouchWheelAction {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseButtonAction {
    pub is_down: bool,
    pub button: MouseButton,
}

impl SessionAction for MouseButtonAction {}

pub fn on_key(KeyAction { is_down, key }: KeyAction, out: &mut WriteBuf) -> SessionResult<()> {
    trace!(is_down, ?key, "Key event");

    KeyEvent {
        down_flag: is_down,
        key: key.raw(),
    }
    .encode_buf(out)?;

    Ok(())
}

pub fn make_pointer_event_from_pointer_move_action(
    to: MovePointerAction,
    ctx: &mut SessionCtx,
) -> SessionResult<PointerEvent> {
    trace!(to.x, to.y, "Pointer moved");
    ctx.pointer.x = to.x;
    ctx.pointer.y = to.y;

    let display = ctx.current_display();
    #[expect(
        clippy::as_conversions,
        reason = "there is no other way when working with float <-> an integer type conversions"
    )]
    let (scaled_x_position, scaled_y_position) = {
        (
            (ctx.pointer.x as f64 / display.scale_factor).round() as u16,
            (ctx.pointer.y as f64 / display.scale_factor).round() as u16,
        )
    };

    Ok(PointerEvent {
        button_mask: ctx.pointer.button_mask,
        x_position: scaled_x_position,
        y_position: scaled_y_position,
    })
}

pub fn on_pointer_move(to: MovePointerAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    make_pointer_event_from_pointer_move_action(to, ctx)?.encode_buf(out)?;

    Ok(())
}

pub fn make_pointer_event_from_mouse_action(
    MouseButtonAction { is_down, button }: MouseButtonAction,
    ctx: &mut SessionCtx,
) -> SessionResult<Option<PointerEvent>> {
    trace!(is_down, ?button, "Mouse button");

    let mask = match button {
        MouseButton::Left => MouseButtonMask::LEFT,
        MouseButton::Middle => MouseButtonMask::MIDDLE,
        MouseButton::Right => MouseButtonMask::RIGHT,
        MouseButton::X1 | MouseButton::X2 => {
            warn!("VNC doesn't have a way to express mouse back and forward buttons");
            return Ok(None);
        }
    };

    ctx.pointer.button_mask.set(mask, is_down);

    let display = ctx.current_display();
    #[expect(
        clippy::as_conversions,
        reason = "there is no other way when working with float <-> an integer type conversions"
    )]
    let (scaled_x_position, scaled_y_position) = {
        (
            (ctx.pointer.x as f64 / display.scale_factor).round() as u16,
            (ctx.pointer.y as f64 / display.scale_factor).round() as u16,
        )
    };

    Ok(Some(PointerEvent {
        button_mask: ctx.pointer.button_mask,
        x_position: scaled_x_position,
        y_position: scaled_y_position,
    }))
}

pub fn on_mouse_button(action: MouseButtonAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    if let Some(pointer_event) = make_pointer_event_from_mouse_action(action, ctx)? {
        pointer_event.encode_buf(out)?;
    };

    Ok(())
}

pub fn on_mouse_wheel(action: MouseWheelAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let MouseWheelAction {
        delta_line_x,
        delta_line_y,
    } = action;

    on_wheel(delta_line_x, delta_line_y, ctx, out)?;

    Ok(())
}

pub fn on_touch_wheel(action: TouchWheelAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let TouchWheelAction {
        delta_pixel_x,
        delta_pixel_y,
        state,
    } = action;

    // Pixels to line mapping is pretty arbitrary, but it's proven to be good enough
    const PIXELS_TO_LINE_SCALE: f32 = 1. / 50.;

    let delta_line_x = delta_pixel_x * PIXELS_TO_LINE_SCALE;
    let delta_line_y = delta_pixel_y * PIXELS_TO_LINE_SCALE;

    on_wheel(delta_line_x, delta_line_y, ctx, out)?;

    if state == TouchPhase::Ended || state == TouchPhase::Cancelled {
        ctx.pointer.wheel_delta_x_acc = 0.;
        ctx.pointer.wheel_delta_y_acc = 0.;
    }

    Ok(())
}

pub fn on_wheel(delta_line_x: f32, delta_line_y: f32, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    trace!(
        delta_line_x,
        wheel_delta_line_x_acc = ctx.pointer.wheel_delta_x_acc,
        delta_line_y,
        wheel_delta_line_y_acc = ctx.pointer.wheel_delta_y_acc,
    );

    ctx.pointer.wheel_delta_x_acc += delta_line_x;
    ctx.pointer.wheel_delta_y_acc += delta_line_y;

    while ctx.pointer.wheel_delta_x_acc.abs() > 0.99 || ctx.pointer.wheel_delta_y_acc.abs() > 0.99 {
        let mut mask_with_wheel = ctx.pointer.button_mask;

        if ctx.pointer.wheel_delta_x_acc > 0.99 {
            mask_with_wheel.insert(MouseButtonMask::WHEEL_RIGHT);
            ctx.pointer.wheel_delta_x_acc -= 1.0;
        } else if ctx.pointer.wheel_delta_x_acc < -0.99 {
            mask_with_wheel.insert(MouseButtonMask::WHEEL_LEFT);
            ctx.pointer.wheel_delta_x_acc += 1.0;
        }

        if ctx.pointer.wheel_delta_y_acc > 0.99 {
            mask_with_wheel.insert(MouseButtonMask::WHEEL_UP);
            ctx.pointer.wheel_delta_y_acc -= 1.0;
        } else if ctx.pointer.wheel_delta_y_acc < -0.99 {
            mask_with_wheel.insert(MouseButtonMask::WHEEL_DOWN);
            ctx.pointer.wheel_delta_y_acc += 1.0;
        }

        let display = ctx.current_display();
        #[expect(
            clippy::as_conversions,
            reason = "there is no other way when working with float <-> an integer type conversions"
        )]
        let (scaled_x_position, scaled_y_position) = {
            (
                (ctx.pointer.x as f64 / display.scale_factor).round() as u16,
                (ctx.pointer.y as f64 / display.scale_factor).round() as u16,
            )
        };

        // Scroll one line by pressing the "wheel scroll buttons".
        PointerEvent {
            button_mask: mask_with_wheel,
            x_position: scaled_x_position,
            y_position: scaled_y_position,
        }
        .encode_buf(out)?;

        // Unpress the "wheel scroll buttons".
        PointerEvent {
            button_mask: ctx.pointer.button_mask,
            x_position: scaled_x_position,
            y_position: scaled_y_position,
        }
        .encode_buf(out)?;
    }

    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutTextAction {
    pub text: String,
}

impl SessionAction for CutTextAction {}

pub fn on_cut_text(action: CutTextAction, out: &mut WriteBuf) -> SessionResult<()> {
    ClientCutText::new(VncStr::from_slice(action.text.as_bytes())).encode_buf(out)?;

    Ok(())
}
