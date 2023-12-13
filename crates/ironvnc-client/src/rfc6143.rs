use ironvnc::graphics;
use ironvnc::input::TouchPhase;
use ironvnc::pdu::client::{ClientCutText, KeyEvent, MouseButtonMask, PointerEvent};
use ironvnc::pdu::clipboard::VncClipboard;
use ironvnc::pdu::cursor::ReadCursor;
use ironvnc::pdu::encoding::{self, CursorImage, EncodingId, RectangleHeader};
use ironvnc::pdu::server::{Bell, ServerCutText};
use ironvnc::pdu::write_buf::WriteBuf;
use ironvnc::pdu::{Pdu as _, PduDecode as _, PduEncode as _, TypedPdu as _};
use ironvnc_session::{
    make_action_handler, make_message_handler, make_rectangle_handler, DisplayCtx, MessageHandler, Session,
    SessionAction, SessionCtx, SessionResult,
};
use ironvnc_softbuffer::{KeySym, MouseButton};

pub fn rfc6143_preset(session: &mut Session) {
    session.register_message_handler(make_message_handler(on_bell));
    session.register_message_handler(ServerCutTextHandler);

    let raw_decoder = graphics::raw::RawDecoder::new(session.ctx.display.pixel_format);
    session.register_rectangle_handler((EncodingId::RAW, raw_decoder));
    session.register_rectangle_handler(make_rectangle_handler(on_cursor));

    session.register_action_handler(make_action_handler(on_key));
    session.register_action_handler(make_action_handler(on_pointer_move));
    session.register_action_handler(make_action_handler(on_mouse_button));
    session.register_action_handler(make_action_handler(on_mouse_wheel));
    session.register_action_handler(make_action_handler(on_touch_wheel));
    session.register_action_handler(make_action_handler(on_cut_text));
}

pub fn on_bell(_: Bell) -> SessionResult<()> {
    debug!("Chime! Got a Bell message from the server");
    Ok(())
}

// We can’t use the nice free-standing function syntax for this message, because ServerCutText<'_> is not 'static.
pub struct ServerCutTextHandler;

impl MessageHandler for ServerCutTextHandler {
    fn interest(&self) -> u8 {
        ServerCutText::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, ironvnc::pdu::Error> {
        match ServerCutText::find_frame_length(bytes) {
            Ok(length) => Ok(Some(length)),
            Err(ironvnc::pdu::Error::NotEnoughBytes { .. }) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn handle(&mut self, _: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()> {
        let server_cut_text = ServerCutText::decode(frame)?;

        match server_cut_text.clipboard {
            VncClipboard::Text(text) => {
                let text = String::from_utf8_lossy(text.as_bytes());
                info!(%text, "Got clipboard data");
                Ok(())
            }
            // FIXME(@CBenoit): this is not part of RFC6143
            VncClipboard::Extended(extended) => crate::rfbext::on_extended_clipboard(extended, out),
        }
    }
}

pub fn on_cursor(
    _: encoding::Cursor,
    ctx: &mut SessionCtx,
    header: RectangleHeader,
    payload: &[u8],
) -> SessionResult<()> {
    let DisplayCtx { pixel_format, .. } = &ctx.display;

    // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#cursor-pseudo-encoding
    // > The server sets the cursor shape by sending a pseudo-rectangle with the Cursor pseudo-encoding
    // > as part of an update.

    let mut payload = ReadCursor::new(payload);
    match CursorImage::decode(&mut payload, pixel_format, header.width, header.height) {
        Ok(cursor_image) => {
            // TODO(#118): actually render the cursor
            trace!(
                cursor_bitmask_len = cursor_image.bitmask().len(),
                cursor_pixels_len = cursor_image.pixels().len(),
                "Got a cursor image",
            );
        }
        Err(error) => {
            warn!(%error, "Got invalid cursor image");
        }
    }

    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyAction {
    pub is_down: bool,
    pub key: KeySym,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutTextAction {
    pub text: String,
}

impl SessionAction for CutTextAction {}

pub fn on_key(KeyAction { is_down, key }: KeyAction, out: &mut WriteBuf) -> SessionResult<()> {
    trace!(is_down, %key, "Key event");

    KeyEvent {
        down_flag: is_down,
        key: key.as_u32(),
    }
    .encode_buf(out)?;

    Ok(())
}

pub fn on_pointer_move(to: MovePointerAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    trace!(to.x, to.y, "Pointer moved");
    ctx.pointer.x = to.x;
    ctx.pointer.y = to.y;

    let scaled_x_position = (ctx.pointer.x as f64 / ctx.display.scale_factor).round() as u16;
    let scaled_y_position = (ctx.pointer.y as f64 / ctx.display.scale_factor).round() as u16;

    PointerEvent {
        button_mask: ctx.pointer.button_mask,
        x_position: scaled_x_position,
        y_position: scaled_y_position,
    }
    .encode_buf(out)?;

    Ok(())
}

pub fn on_mouse_button(action: MouseButtonAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let MouseButtonAction { is_down, button } = action;

    trace!(is_down, ?button, "Mouse button");

    let mask = match button {
        MouseButton::Left => MouseButtonMask::LEFT,
        MouseButton::Middle => MouseButtonMask::MIDDLE,
        MouseButton::Right => MouseButtonMask::RIGHT,
        MouseButton::X1 | MouseButton::X2 => return Ok(()),
    };

    ctx.pointer.button_mask.set(mask, is_down);

    let scaled_x_position = (ctx.pointer.x as f64 / ctx.display.scale_factor).round() as u16;
    let scaled_y_position = (ctx.pointer.y as f64 / ctx.display.scale_factor).round() as u16;

    PointerEvent {
        button_mask: ctx.pointer.button_mask,
        x_position: scaled_x_position,
        y_position: scaled_y_position,
    }
    .encode_buf(out)?;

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

        let scaled_x_position = (ctx.pointer.x as f64 / ctx.display.scale_factor).round() as u16;
        let scaled_y_position = (ctx.pointer.y as f64 / ctx.display.scale_factor).round() as u16;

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

pub fn on_cut_text(action: CutTextAction, out: &mut WriteBuf) -> SessionResult<()> {
    ClientCutText {
        clipboard: VncClipboard::Text(action.text.into()),
    }
    .encode_buf(out)?;

    Ok(())
}
