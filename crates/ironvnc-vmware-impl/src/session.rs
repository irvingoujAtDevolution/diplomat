use ironvnc_core::{Decode, Encode, EncodingId, Error, FindLength, RectangleHeader, TypeTag, WriteBuf};
use ironvnc_rfc6143_impl::raw::RawDecoder;
use ironvnc_session::{
    make_rectangle_handler, MessageHandler, Session, SessionCtx, SessionEvent, SessionPreset, SessionResult,
};
use ironvnc_vmware_pdu::client_messages::{CacheInfo, CacheInfoFlags, ClientCaps, VmrcClientMessage};
use ironvnc_vmware_pdu::server_messages::{
    VmrcCacheUpdate, VmrcCursorPosition, VmrcCursorState, VmrcLedState, VmrcServerCaps, VmrcServerMessage,
    VmrcStampUpdate,
};

use crate::cursor_update_decoder::VmrcCursorUpdateDecoder;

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

    fn handle(&mut self, _: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()> {
        let message = VmrcServerMessage::decode(frame)?;

        match message {
            VmrcServerMessage::Caps(caps) => {
                debug!(?caps, "Server sent supported");
                // FreeVNC handles only these two caps.
                //
                // Reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/libfreevnc/vmrc.c#L1016-L1031
                if caps.contains(VmrcServerCaps::CLIENT_CAPS) {
                    send_client_caps(out)?;
                } else if caps.contains(VmrcServerCaps::UPDATE_CACHE_INFO) {
                    send_cache_info(out)?;
                } else if caps.contains(VmrcServerCaps::UPDATE_CACHE_INFO) {
                    info!("Server requested cache info update");
                }
            }
            VmrcServerMessage::Audio(audio) => {
                debug!(?audio, "Received message");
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
