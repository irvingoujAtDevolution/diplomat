use anyhow::Context as _;
use ironvnc_core::{
    CheckedPixelFormat, Decode as _, Encode as _, EncodingId, Error, FindLength as _, IntoOwned as _, RectangleHeader,
    TypeTag as _, WriteBuf, cast_int,
};
use ironvnc_input::TouchPhase;
use ironvnc_rfc6143_impl::raw::RawDecoder;
use ironvnc_rfc6143_impl::{KeyAction, MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction};
use ironvnc_rfc6143_pdu::client::MouseButtonMask;
use ironvnc_rfc6143_pdu::server::FramebufferUpdate;
use ironvnc_session::{
    Extension, FramebufferUpdateHandler, MessageHandler, Session, SessionCallback, SessionCtx, SessionEvent,
    SessionPreset, SessionResult, SetDesktopSizeAction, make_action_handler, make_rectangle_handler,
};
use ironvnc_vmware_pdu::client_messages::{
    AudioAck, CacheInfo, CacheInfoFlags, ClientAcknowledge, ClientCaps, KeyEvent, PointerEvent2, ResolutionRequest,
    VmrcClientMessage,
};
use ironvnc_vmware_pdu::server_messages::{
    Audio, AudioMixer, SessionClose, VmrcCacheUpdate, VmrcCursorPosition, VmrcCursorState, VmrcLedState,
    VmrcServerCaps, VmrcServerMessage, VmrcStampUpdate,
};
use time::{Duration, OffsetDateTime};
use tracing::{debug, error, info, trace};

use crate::cursor_update_decoder::VmrcCursorUpdateDecoder;
use crate::input::{VmrcKeyboard, VmrcMouseButtonMask};

/// VMRC-specific data received from the server.
///
/// These events expose VMRC extension payloads without imposing audio playback or UI policy on a session consumer.
#[derive(Debug, Clone, PartialEq)]
pub enum VmrcEvent {
    /// An audio packet received from the VMRC server.
    Audio(Audio<'static>),
    /// A VMRC audio mixer update received from the server.
    AudioMixer(AudioMixer),
    /// The remote keyboard lock-key state changed.
    KeyboardLedState(VmrcLedState),
    /// The server advertises support for VMRC multi-monitor sessions.
    MultiMonitorAvailable,
    /// The VMRC server requested that the session close.
    SessionClosed(SessionClose),
}

pub struct VmrcPreset;

impl SessionPreset for VmrcPreset {
    fn apply(&mut self, session: &mut Session) -> SessionResult<()> {
        session.register_message_handler(ServerMessageHandler);
        session.register_rectangle_handler(make_rectangle_handler((
            EncodingId::VMWARE_UPDATE_CACHE,
            on_cache_update,
        )));
        session.register_rectangle_handler(make_rectangle_handler(on_frame_stamp));
        session.register_rectangle_handler(make_rectangle_handler(on_cursor_position));
        session.register_rectangle_handler(make_rectangle_handler(on_led_state));

        let source_pixel_format = CheckedPixelFormat::new(session.ctx().current_display().pixel_format)
            .context("source pixel format is not well-formed")?;

        session.register_rectangle_handler(VmrcCursorUpdateDecoder::new(RawDecoder::new(source_pixel_format)));

        session.register_rectangle_handler(make_rectangle_handler(on_cursor_state));

        Ok(())
    }
}

struct ServerMessageHandler;
impl MessageHandler for ServerMessageHandler {
    fn interest(&self) -> u8 {
        VmrcServerMessage::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        VmrcServerMessage::find_frame_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()> {
        let message = VmrcServerMessage::decode(frame)?;

        match message {
            VmrcServerMessage::Caps(caps) => {
                debug!(?caps, "Server sent supported");

                ctx.event_queue.enqueue(SessionEvent::Callback(SessionCallback::new(
                    move |session: &mut Session, _: &mut WriteBuf| {
                        session.register_action_handler(make_action_handler(on_mouse_move));
                        session.register_action_handler(make_action_handler(on_mouse_wheel));
                        session.register_action_handler(make_action_handler(on_mouse_button));
                        session.register_action_handler(make_action_handler(on_touch_wheel));

                        Ok(())
                    },
                )));

                if caps.contains(VmrcServerCaps::CLIENT_CAPS) {
                    send_client_caps(out)?;
                }

                if caps.contains(VmrcServerCaps::UPDATE_CACHE_INFO) {
                    send_cache_info(out)?;
                }

                if caps.contains(VmrcServerCaps::UPDATE_ACKNOWLEDGE) {
                    ctx.event_queue.enqueue(SessionEvent::Callback(SessionCallback::new(
                        move |session: &mut Session, _: &mut WriteBuf| {
                            session.register_request_update_handler(VmrcFramebufferUpdateHandler::default());

                            Ok(())
                        },
                    )));
                }

                if caps.contains(VmrcServerCaps::KEY_EVENT) {
                    ctx.event_queue.enqueue(SessionEvent::Callback(SessionCallback::new(
                        move |session: &mut Session, _: &mut WriteBuf| {
                            session.register_action_handler(make_action_handler(on_key));

                            Ok(())
                        },
                    )));
                }

                if caps.contains(VmrcServerCaps::REQUEST_RESOLUTION) {
                    ctx.event_queue
                        .enqueue(SessionEvent::FramebufferSetResizing { enabled: true });

                    ctx.event_queue.enqueue(SessionEvent::Callback(SessionCallback::new(
                        move |session: &mut Session, _: &mut WriteBuf| {
                            session.register_action_handler(make_action_handler(on_set_desktop_size));

                            Ok(())
                        },
                    )));
                }

                if caps.contains(VmrcServerCaps::MULTI_MON) {
                    ctx.event_queue
                        .enqueue(SessionEvent::Custom(Extension::new(VmrcEvent::MultiMonitorAvailable)));
                }

                ctx.extensions.insert(caps);
            }
            VmrcServerMessage::Audio(audio) => {
                debug!(?audio, "Received message");
                if ctx
                    .extensions
                    .get::<VmrcServerCaps>()
                    .map(|caps| caps.contains(VmrcServerCaps::AUDIO_ACK))
                    .unwrap_or(false)
                {
                    VmrcClientMessage::AudioAck(AudioAck {
                        audio_timestamp: audio.audio_timestamp,
                    })
                    .encode_buf(out)?;
                }

                ctx.event_queue
                    .enqueue(SessionEvent::Custom(Extension::new(VmrcEvent::Audio(
                        audio.into_owned(),
                    ))));
            }
            VmrcServerMessage::AudioMixer(audio_mixer) => {
                debug!(?audio_mixer, "Received message");
                ctx.event_queue
                    .enqueue(SessionEvent::Custom(Extension::new(VmrcEvent::AudioMixer(audio_mixer))));
            }
            VmrcServerMessage::Heartbeat(heartbeat) => {
                debug!(?heartbeat, "Received message");
            }
            VmrcServerMessage::SessionClose(session_close) => {
                debug!(?session_close, "Received message");
                ctx.event_queue
                    .enqueue(SessionEvent::Custom(Extension::new(VmrcEvent::SessionClosed(
                        session_close,
                    ))));
                ctx.event_queue.enqueue(SessionEvent::Terminate);
            }
        }

        Ok(())
    }
}

fn send_client_caps(out: &mut WriteBuf) -> SessionResult<()> {
    // FreeVNC propagate only these caps.
    //
    // Reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/libfreevnc/vmrc.c#L966
    let caps = ClientCaps::HEARTBEAT | ClientCaps::AUDIO_ACK | ClientCaps::SET_RECONNECT_TOKEN;
    VmrcClientMessage::Caps(caps).encode_buf(out)?;

    Ok(())
}

fn send_cache_info(out: &mut WriteBuf) -> SessionResult<()> {
    // FreeVNC sends these values. We do the same.
    //
    // Reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/libfreevnc/vmrc.c#L519
    VmrcClientMessage::CacheInfo(CacheInfo {
        flags: CacheInfoFlags::REPLAY | CacheInfoFlags::DISABLE_OFFSCREEN_SURFACE,
        cache_size_entries: 1024,
        cache_size_kb: 102400,
    })
    .encode_buf(out)?;

    Ok(())
}

fn on_cache_update(_: &mut SessionCtx, _: RectangleHeader, payload: &[u8]) -> SessionResult<()> {
    let cache_update = VmrcCacheUpdate::decode(payload)?;
    info!(?cache_update, "Received");

    Ok(())
}

fn on_frame_stamp(stamp_update: VmrcStampUpdate, _: RectangleHeader) -> SessionResult<()> {
    debug!(?stamp_update, "Received");

    Ok(())
}

pub fn on_cursor_position(_: VmrcCursorPosition, ctx: &mut SessionCtx, header: RectangleHeader) -> SessionResult<()> {
    let x = header.x_position;
    let y = header.y_position;

    debug!(x, y, "Received VmrcCursorPosition");

    ctx.event_queue.enqueue(SessionEvent::PointerMoved { x, y });

    Ok(())
}

fn on_led_state(led_state: VmrcLedState, ctx: &mut SessionCtx, _: RectangleHeader) -> SessionResult<()> {
    debug!(?led_state, "Received");
    ctx.event_queue
        .enqueue(SessionEvent::Custom(Extension::new(VmrcEvent::KeyboardLedState(
            led_state,
        ))));

    Ok(())
}

fn on_cursor_state(cursor_state: VmrcCursorState, ctx: &mut SessionCtx, _: RectangleHeader) -> SessionResult<()> {
    debug!(?cursor_state, "Received");

    if cursor_state.contains(VmrcCursorState::VISIBLE) {
        ctx.event_queue.enqueue(SessionEvent::PointerIconRestored);
    } else {
        ctx.event_queue.enqueue(SessionEvent::PointerHidden);
    }

    Ok(())
}

#[derive(Debug, Default, Copy, Clone, PartialEq)]
pub struct VmrcFramebufferUpdateHandler {
    pub request_id: i8,
    pub render_start_time: Option<Duration>,
}

impl FramebufferUpdateHandler for VmrcFramebufferUpdateHandler {
    fn request_update(&self, _: &Session, out: &mut WriteBuf) -> Result<usize, Error> {
        let current_time = Duration::seconds(OffsetDateTime::now_utc().unix_timestamp());
        let render_time = self
            .render_start_time
            .map(|render_start_time| (current_time - render_start_time).whole_milliseconds())
            .unwrap_or(0);

        let render_time: i16 = cast_int!(render_time, "VmrcFramebufferUpdateHandler", "render_time")?;
        // FreeVNC adds two extra ms as "swag" and convert to 1/10-s of milliseconds. We do the same.
        //
        // FreeVNC reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/libfreevnc/vmrc.c#L569
        let render_time = (render_time + 2) * 10;

        // FreeVNC replaces the request_id with a value of 0 to 1. We do the same.
        //
        // FreeVNC reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/libfreevnc/vmrc.c#L568
        let request_id = if self.request_id == 0 { 1 } else { self.request_id };

        VmrcClientMessage::Acknowledge(ClientAcknowledge {
            request_id,
            render_time,
        })
        .encode_buf(out)
    }

    fn on_framebuffer_update(&mut self, bytes: &[u8], _: &FramebufferUpdate<'_>) {
        // We need to peek the second byte, since it's the padding that is used by VMRC as a request_id
        //
        // FreeVNC reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/libfreevnc/update.c#L2597
        if bytes.len() >= 2 {
            // Can't use `cast_int!`, because on a negative `request_id` u8 will be more than 128,
            // which will cause error during `try_into` conversion, since the value exceeds the bounds.
            #[expect(
                clippy::as_conversions,
                reason = "using `as` purposely since the value overflow is expected"
            )]
            {
                self.request_id = bytes[1] as i8;
            };
        }

        self.render_start_time = Some(Duration::seconds(OffsetDateTime::now_utc().unix_timestamp()));
    }
}

pub fn on_key(KeyAction { is_down, key }: KeyAction, _: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    if let Some(key) = VmrcKeyboard::from_keysym(key) {
        let key: u16 = cast_int!(u32::from(key), "VmrcKeyAction", "key")?;
        VmrcClientMessage::KeyEvent(KeyEvent {
            key,
            down_flag: is_down,
        })
        .encode_buf(out)?;
    } else {
        error!("Failed to map Keysym ({:?}) to a VMRC key", key);
    }

    Ok(())
}

pub fn on_set_desktop_size(action: SetDesktopSizeAction, out: &mut WriteBuf) -> SessionResult<()> {
    let width: i16 = cast_int!(action.width, "ResolutionRequest", "width")?;
    let height: i16 = cast_int!(action.height, "ResolutionRequest", "height")?;

    VmrcClientMessage::ResolutionRequest(ResolutionRequest { width, height }).encode_buf(out)?;

    Ok(())
}

pub fn on_mouse_button(
    MouseButtonAction { is_down, button }: MouseButtonAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    trace!(is_down, ?button, "Mouse button");

    let mask = VmrcMouseButtonMask::from_mouse_button(button);

    // A dirty approach: make MouseButtonMask with bits of VmrcMouseButtonMask
    let mask = MouseButtonMask::from_bits_retain(mask.bits());

    ctx.pointer.button_mask.set(mask, is_down);

    let display = ctx.current_display();
    #[expect(
        clippy::as_conversions,
        reason = "there is no other way when working with float <-> an integer type conversions"
    )]
    let (scaled_x_position, scaled_y_position) = {
        (
            (ctx.pointer.x as f64 / display.scale_factor).round() as u32,
            (ctx.pointer.y as f64 / display.scale_factor).round() as u32,
        )
    };

    VmrcClientMessage::PointerEvent2(PointerEvent2 {
        // VMRC Standalone app always sends absolute pointer events. We do the same.
        is_absolute: PointerEvent2::IS_ABSOLUTE,
        mouse_x: scaled_x_position,
        mouse_y: scaled_y_position,
        mouse_button_mask: u32::from(ctx.pointer.button_mask.bits()),
        wheel_delta_x: 0,
        wheel_delta_y: 0,
    })
    .encode_buf(out)?;

    Ok(())
}

pub fn on_mouse_move(to: MovePointerAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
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
            (ctx.pointer.x as f64 / display.scale_factor).round() as u32,
            (ctx.pointer.y as f64 / display.scale_factor).round() as u32,
        )
    };

    VmrcClientMessage::PointerEvent2(PointerEvent2 {
        // VMRC Standalone app always sends absolute pointer events. We do the same.
        is_absolute: PointerEvent2::IS_ABSOLUTE,
        mouse_x: scaled_x_position,
        mouse_y: scaled_y_position,
        mouse_button_mask: u32::from(ctx.pointer.button_mask.bits()),
        wheel_delta_x: 0,
        wheel_delta_y: 0,
    })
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
        let mut wheel_delta_y = 0;
        let mut wheel_delta_x = 0;

        if ctx.pointer.wheel_delta_x_acc > 0.99 {
            ctx.pointer.wheel_delta_x_acc -= 1.0;
            wheel_delta_x = 1;
        } else if ctx.pointer.wheel_delta_x_acc < -0.99 {
            ctx.pointer.wheel_delta_x_acc += 1.0;
            wheel_delta_x = -1;
        }

        if ctx.pointer.wheel_delta_y_acc > 0.99 {
            ctx.pointer.wheel_delta_y_acc -= 1.0;
            wheel_delta_y = 1;
        } else if ctx.pointer.wheel_delta_y_acc < -0.99 {
            ctx.pointer.wheel_delta_y_acc += 1.0;
            wheel_delta_y = -1;
        }

        let display = ctx.current_display();
        #[expect(
            clippy::as_conversions,
            reason = "there is no other way when working with float <-> an integer type conversions"
        )]
        let (scaled_x_position, scaled_y_position) = {
            (
                (ctx.pointer.x as f64 / display.scale_factor).round() as u32,
                (ctx.pointer.y as f64 / display.scale_factor).round() as u32,
            )
        };

        VmrcClientMessage::PointerEvent2(PointerEvent2 {
            // VMRC Standalone app always sends absolute pointer events. We do the same.
            is_absolute: PointerEvent2::IS_ABSOLUTE,
            mouse_x: scaled_x_position,
            mouse_y: scaled_y_position,
            mouse_button_mask: u32::from(ctx.pointer.button_mask.bits()),
            wheel_delta_x,
            wheel_delta_y,
        })
        .encode_buf(out)?;
    }

    Ok(())
}
