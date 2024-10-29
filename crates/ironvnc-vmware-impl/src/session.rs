use ironvnc_core::{cast_int, Decode, Encode, EncodingId, Error, FindLength, RectangleHeader, TypeTag, WriteBuf};
use ironvnc_rfc6143_impl::raw::RawDecoder;
use ironvnc_rfc6143_impl::KeyAction;
use ironvnc_rfc6143_pdu::server::FramebufferUpdate;
use ironvnc_session::{
    make_action_handler, make_rectangle_handler, FramebufferUpdateHandler, MessageHandler, Session, SessionCallback,
    SessionCtx, SessionEvent, SessionPreset, SessionResult, SetDesktopSizeAction,
};
use ironvnc_vmware_pdu::client_messages::{
    AudioAck, CacheInfo, CacheInfoFlags, ClientAcknowledge, ClientCaps, KeyEvent, ResolutionRequest, VmrcClientMessage,
};
use ironvnc_vmware_pdu::server_messages::{
    VmrcCacheUpdate, VmrcCursorPosition, VmrcCursorState, VmrcLedState, VmrcServerCaps, VmrcServerMessage,
    VmrcStampUpdate,
};
use time::{Duration, OffsetDateTime};

use crate::cursor_update_decoder::VmrcCursorUpdateDecoder;
use crate::keyboard::VmrcKeyboard;

pub struct VmrcPreset;

impl SessionPreset for VmrcPreset {
    fn apply(&mut self, session: &mut Session) {
        session.register_message_handler(ServerMessageHandler);
        session.register_rectangle_handler(make_rectangle_handler((
            EncodingId::VMWARE_UPDATE_CACHE,
            on_cache_update,
        )));
        session.register_rectangle_handler(make_rectangle_handler(on_frame_stamp));
        session.register_rectangle_handler(make_rectangle_handler(on_cursor_position));
        session.register_rectangle_handler(make_rectangle_handler(on_led_state));

        session.register_rectangle_handler(VmrcCursorUpdateDecoder::new(RawDecoder::new(
            session.ctx.current_display().pixel_format,
        )));
        session.register_rectangle_handler(make_rectangle_handler(on_cursor_state));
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
                    ctx.event_queue.enqueue(SessionEvent::Callback(SessionCallback::new(
                        move |session: &mut Session, _: &mut WriteBuf| {
                            session.register_action_handler(make_action_handler(on_set_desktop_size));

                            Ok(())
                        },
                    )));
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
            }
            VmrcServerMessage::AudioMixer(audio_mixer) => {
                debug!(?audio_mixer, "Received message");
            }
            VmrcServerMessage::Heartbeat(heartbeat) => {
                debug!(?heartbeat, "Received message");
            }
            VmrcServerMessage::SessionClose(session_close) => {
                debug!(?session_close, "Received message");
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

fn on_led_state(led_state: VmrcLedState, _: RectangleHeader) -> SessionResult<()> {
    debug!(?led_state, "Received");

    Ok(())
}

fn on_cursor_state(cursor_state: VmrcCursorState, _: RectangleHeader) -> SessionResult<()> {
    // NativeSession doesn't utilize VmrcCursorState, and it's not clear how to use it, so we just log the value.
    //
    // NativeSession reference: hhttps://github.com/Devolutions/NativeSessions/blob/b077184a79d2a5938bcc3004cdc4f4871ea028ff/Protocols/Vnc/Devolutions.Vnc.Windows/Session/VncSession.Callbacks.cs#L276-L283
    debug!(?cursor_state, "Received");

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
            .map(|render_start_time| (current_time - render_start_time).whole_microseconds())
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
            self.request_id = bytes[1] as i8;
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
