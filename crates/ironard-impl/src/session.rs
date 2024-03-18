use anyhow::Context as _;
use ironard_mvs::MvsDecoder;
use ironard_pdu::{
    ArdAutoFrameUpdate, ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdScrollWheelEvent,
    ArdServerDragEvent, ArdSetDisplay, ArdSetServerScaling, ARD_SCROLL_WHEEL_EVENT_ID, NSEVENT_PHASE_BEGAN,
    NSEVENT_PHASE_CANCELLED, NSEVENT_PHASE_ENDED, NSEVENT_PHASE_NONE,
};
use ironvnc_core::{
    Decode as _, Encode, EncodingId, Error, FindLength as _, RectangleHeader, Secret, TypeTag as _, WriteBuf,
};
use ironvnc_graphics::COLOR_DARK;
use ironvnc_input::{MouseButton, TouchPhase};
use ironvnc_rfc6143_impl::raw::RawDecoder;
use ironvnc_rfc6143_impl::{KeyAction, MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction};
use ironvnc_rfc6143_pdu::client::FramebufferUpdateRequest;
use ironvnc_session::{
    make_action_handler, make_rectangle_handler, MessageHandler, Session, SessionCtx, SessionEvent, SessionPreset,
    SessionResult,
};

use crate::cursor::ArdCursorImageDecoder;
use crate::input_event::{ArdInputEncryptor, UnixTimeNowFn};
use crate::AES128_KEY_LEN;

pub type MvsRectangleHandler = (EncodingId, MvsDecoder);

const ARD_GLOBAL_SCREEN_ID: u32 = 0;

pub struct ArdPreset {
    pub display_id: Option<u32>,
    pub session_key: Secret<[u8; AES128_KEY_LEN]>,
    pub unix_time_now_callback: UnixTimeNowFn,
}

// Internal extension
#[derive(Clone, Copy)]
struct DisplayId(u32);

impl SessionPreset for ArdPreset {
    fn apply(&mut self, session: &mut Session) {
        if let Some(id) = self.display_id.take() {
            session.ctx.extensions.insert(DisplayId(id));
        }

        session.ctx.extensions.insert(ArdInputEncryptor {
            session_key: self.session_key.clone(),
            last_event_time: None,
            unix_time_now_callback: self.unix_time_now_callback,
        });

        session.register_rectangle_handler(make_rectangle_handler((
            EncodingId::ARD_CURSOR_IMAGE_ALPHA,
            on_cursor_image_alpha,
        )));
        session.register_rectangle_handler(make_rectangle_handler(on_cursor_position));
        session.register_rectangle_handler(make_rectangle_handler(on_display_info));
        session.register_rectangle_handler(make_rectangle_handler(on_display_info_2));

        let raw_decoder = RawDecoder::new(session.ctx.display.pixel_format);
        session.register_rectangle_handler(ArdCursorImageDecoder::new(raw_decoder));

        // Initializing the MVS decoder is a fallible operation.
        // Defer creation of the MVS decoder, and handle the failure as part of the session event handling.
        session
            .ctx
            .event_queue
            .enqueue(SessionEvent::Callback(Box::new(|session, _| {
                let decoder = MvsDecoder::new(session.ctx.framebuffer.width(), session.ctx.framebuffer.height())
                    .context("MVS decoder initialization")?;
                let handler: MvsRectangleHandler = (EncodingId::ARD_MVS, decoder);
                session.register_rectangle_handler(handler);

                Ok(())
            })));

        session.register_message_handler(ArdServerDragEventHandler);
    }

    fn post_apply(&mut self, session: &mut Session) {
        // Override mouse action handlers.
        session.register_action_handler(make_action_handler(on_mouse_button));
        session.register_action_handler(make_action_handler(on_mouse_move));

        // Override mouse and touch wheel action handlers.
        session.register_action_handler(make_action_handler(on_mouse_wheel));
        session.register_action_handler(make_action_handler(on_touch_wheel));

        session.register_action_handler(make_action_handler(on_key));

        // When using ARD auto updates (continuous updates), sending an initial FramebufferUpdateRequest
        // results in incorrect frame updates. (Empirically observed.)
        // For this reason, we disable the initial FramebufferUpdateRequest by setting continuous_updates to true
        // immediately.
        session.ctx.continuous_updates = true;
    }
}

// We use the "externally-tagged" approach, because ArdCursorImageAlpha<'_> is not 'static.
pub fn on_cursor_image_alpha(_: RectangleHeader, payload: &[u8]) -> SessionResult<()> {
    let cursor_image_alpha = ArdCursorImageAlpha::decode(payload)?;
    // TODO(#191): support for ARD cursors
    debug!(cursor_id = ?cursor_image_alpha.cursor_id, "Received ArdCursorImageAlpha");
    Ok(())
}

pub fn on_cursor_position(_: ArdCursorPosition, ctx: &mut SessionCtx, header: RectangleHeader) -> SessionResult<()> {
    let x = header.x_position;
    let y = header.y_position;

    debug!(x, y, "Received ArdCursorPosition");

    ctx.event_queue.enqueue(SessionEvent::PointerMoved { x, y });

    Ok(())
}

pub fn on_display_info(display_info: ArdDisplayInfo, _: RectangleHeader) -> SessionResult<()> {
    debug!(?display_info);
    Ok(())
}

pub fn on_display_info_2(
    display_info2: ArdDisplayInfo2,
    ctx: &mut SessionCtx,
    _: RectangleHeader,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    debug!(%display_info2);

    let display_id = ctx.extensions.get::<DisplayId>().copied();

    let ArdDisplaySelected {
        screen_id,
        width,
        height,
        scale_factor,
    } = select_ard_display(display_info2, display_id);

    info!(
        screen_id,
        width,
        height,
        scale_factor = format!("{scale_factor:.2}"),
        "Select ARD screen"
    );

    let width_usize = usize::from(width);
    let height_usize = usize::from(height);

    ctx.event_queue
        .enqueue(SessionEvent::FramebufferSetResizing { enabled: true });
    ctx.event_queue.enqueue(SessionEvent::FramebufferResized {
        width: width_usize,
        height: height_usize,
    });

    if width_usize != ctx.framebuffer.width() || height_usize != ctx.framebuffer.height() {
        ctx.event_queue
            .enqueue(SessionEvent::Callback(Box::new(move |session, _| {
                if let Some(mut handler) = session.unregister_rectangle_handler(EncodingId::ARD_MVS) {
                    let decoder = handler
                        .as_mut()
                        .as_any_mut()
                        .downcast_mut::<MvsRectangleHandler>()
                        .expect("MvsDecoder is expected to be registered for EncodingId::ARD_MVS");
                    decoder.1.reset(usize::from(width), usize::from(height))?;

                    session.register_rectangle_handler(handler);
                }
                Ok(())
            })));
    }

    ctx.framebuffer.reset_with_color(width_usize, height_usize, COLOR_DARK);

    // Messages order is important when handling DisplayInfo2.
    // `ArdSetDisplay` -> `ArdSetServerScaling` -> `FramebufferUpdateRequest` -> `ArdAutoFrameUpdate`.
    // See FreeVNC source for reference: https://github.com/Devolutions/freevnc/blob/d646458241ad4bad7f83fe9c6b50461e58c82bbe/libfreevnc/client.c#L774-L850

    ArdSetDisplay {
        global: screen_id == ARD_GLOBAL_SCREEN_ID,
        reserved: 0,
        screen_id,
    }
    .encode_buf(out)?;

    if ctx.display.should_update_scale_factor {
        ctx.display.scale_factor = 1.0 / scale_factor;

        debug!(new_scale_factor = ?ctx.display.scale_factor, "Sending SetServerScaling with updated scale factor");

        ArdSetServerScaling {
            scaling_factor: ctx.display.scale_factor,
        }
        .encode_buf(out)?;
    }

    // HACK: `DesktopInfo2` messages come in pairs: the first one is sent before updating the scale factor and contains the current scale_factor.
    // The second one is sent after the update and contains the updated scale_factor.
    // Thus, we should only change the scale factor every second message. Doing otherwise will result in an infinite cycle of such messages
    ctx.display.should_update_scale_factor = !ctx.display.should_update_scale_factor;

    FramebufferUpdateRequest {
        incremental: false,
        x_position: 0,
        y_position: 0,
        width,
        height,
    }
    .encode_buf(out)?;

    ArdAutoFrameUpdate {
        enabled: true,
        interval: 0,
        x_pos: 0,
        y_pos: 0,
        width,
        height,
    }
    .encode_buf(out)?;

    ctx.continuous_updates = true;

    Ok(())
}

struct ArdDisplaySelected {
    screen_id: u32,
    width: u16,
    height: u16,
    scale_factor: f64,
}

fn select_ard_display(display_info2: ArdDisplayInfo2, display_id: Option<DisplayId>) -> ArdDisplaySelected {
    if let Some(display) =
        display_id.and_then(|display_id| display_info2.displays.iter().find(|display| display.id == display_id.0))
    {
        ArdDisplaySelected {
            screen_id: display.id,
            width: display.backing_right - display.backing_left,
            height: display.backing_bottom - display.backing_top,
            scale_factor: display.backing_scale_factor,
        }
    } else {
        // Fallback to the global screen.

        // This scale factor determination is the same that is used in FreeVNC
        // https://github.com/Devolutions/freevnc/blob/996306be260ae6bbd59156d2ac2a17fc05613cea/libfreevnc/update.c#L2013
        let scale_factor = if display_info2.global_backing_width > display_info2.global_display_width {
            2.0
        } else {
            1.0
        };

        ArdDisplaySelected {
            screen_id: ARD_GLOBAL_SCREEN_ID,
            width: display_info2.global_backing_width,
            height: display_info2.global_backing_height,
            scale_factor,
        }
    }
}

pub fn on_mouse_button(mut action: MouseButtonAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    // For some reason, ARD is not using the same button IDs as standard RFB protocol.
    // Right button is swapped with middle button.
    match action.button {
        MouseButton::Middle => action.button = MouseButton::Right,
        MouseButton::Right => action.button = MouseButton::Middle,
        _ => {}
    }

    let Some(pointer) = ironvnc_rfc6143_impl::make_pointer_event_from_mouse_action(action, ctx)? else {
        return Ok(());
    };

    let ard_input_encryptor = ctx
        .extensions
        .get_mut::<ArdInputEncryptor>()
        .context("cannot send mouse button since ArdInputEvent is not set")?;

    ard_input_encryptor.new_pointer_event(pointer)?.encode_buf(out)?;

    Ok(())
}

pub fn on_mouse_move(to: MovePointerAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let pointer = ironvnc_rfc6143_impl::make_pointer_event_from_pointer_move_action(to, ctx)?;

    let ard_input_encryptor = ctx
        .extensions
        .get_mut::<ArdInputEncryptor>()
        .context("cannot send mouse button since ArdInputEvent is not set")?;

    ard_input_encryptor.new_pointer_event(pointer)?.encode_buf(out)?;

    Ok(())
}

pub fn on_key(KeyAction { is_down, key }: KeyAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let ard_input_event = ctx
        .extensions
        .get_mut::<ArdInputEncryptor>()
        .context("cannot send key since ArdInputEvent is not set")?;

    ard_input_event.new_key_event(is_down, key)?.encode_buf(out)?;

    Ok(())
}

struct ArdServerDragEventHandler;

impl MessageHandler for ArdServerDragEventHandler {
    fn interest(&self) -> u8 {
        ArdServerDragEvent::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        ArdServerDragEvent::find_frame_length(bytes)
    }

    fn handle(&mut self, _: &mut SessionCtx, frame: &[u8], _: &mut WriteBuf) -> SessionResult<()> {
        let ard_server_drag_event = ArdServerDragEvent::decode(frame)?;
        debug!(?ard_server_drag_event);
        Ok(())
    }
}

pub fn on_mouse_wheel(action: MouseWheelAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let MouseWheelAction {
        delta_line_x,
        delta_line_y,
    } = action;

    on_wheel(delta_line_x, delta_line_y, NSEVENT_PHASE_NONE, ctx, out)?;

    Ok(())
}

pub fn on_touch_wheel(action: TouchWheelAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let TouchWheelAction {
        delta_pixel_x,
        delta_pixel_y,
        state,
    } = action;

    let momentum_phase = match state {
        TouchPhase::Started => NSEVENT_PHASE_BEGAN,
        TouchPhase::Moved => NSEVENT_PHASE_NONE,
        TouchPhase::Ended => NSEVENT_PHASE_ENDED,
        TouchPhase::Cancelled => NSEVENT_PHASE_CANCELLED,
    };

    on_wheel(delta_pixel_x, delta_pixel_y, momentum_phase, ctx, out)?;

    if state == TouchPhase::Ended || state == TouchPhase::Cancelled {
        ctx.pointer.wheel_delta_x_acc = 0.;
        ctx.pointer.wheel_delta_y_acc = 0.;
    }

    Ok(())
}

pub fn on_wheel(
    delta_x: f32,
    delta_y: f32,
    momentum_phase: u32,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    trace!(
        delta_x,
        wheel_delta_x_acc = ctx.pointer.wheel_delta_x_acc,
        delta_y,
        wheel_delta_y_acc = ctx.pointer.wheel_delta_y_acc,
        momentum_phase,
    );

    ctx.pointer.wheel_delta_x_acc += delta_x;
    ctx.pointer.wheel_delta_y_acc += delta_y;

    if ctx.pointer.wheel_delta_y_acc.abs() >= 1.
        || ctx.pointer.wheel_delta_x_acc.abs() >= 1.
        // Send ArdScrollWheelEvent explicitly to notify the server that the movement ended.
        // Although it doesn't seems to make difference.
        || momentum_phase == NSEVENT_PHASE_ENDED
        || momentum_phase == NSEVENT_PHASE_CANCELLED
    {
        let delta_x = ctx.pointer.wheel_delta_x_acc.trunc() as i16;
        let delta_y = ctx.pointer.wheel_delta_y_acc.trunc() as i16;

        let scaled_x_position = (ctx.pointer.x as f64 / ctx.display.scale_factor).round() as u16;
        let scaled_y_position = (ctx.pointer.y as f64 / ctx.display.scale_factor).round() as u16;

        ArdScrollWheelEvent {
            version: 1,
            tp: u16::from(ARD_SCROLL_WHEEL_EVENT_ID),
            delta_x,
            delta_y,
            delta_z: 0,
            fixed_delta_x: 0,
            fixed_delta_y: 0,
            fixed_delta_z: 0,
            point_delta_x: 0,
            point_delta_y: 0,
            point_delta_z: 0,
            scroll_phase: 0,
            momentum_phase,
            scroll_count: 0,
            flags: 0,
            x: scaled_x_position,
            y: scaled_y_position,
        }
        .encode_buf(out)?;

        ctx.pointer.wheel_delta_x_acc -= f32::from(delta_x);
        ctx.pointer.wheel_delta_y_acc -= f32::from(delta_y);
    }

    Ok(())
}
