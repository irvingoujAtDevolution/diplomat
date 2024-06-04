use anyhow::Context as _;
use ironard_mvs::MvsDecoder;
use ironard_pdu::{
    ArdAutoFrameUpdate, ArdAutoPasteboard, ArdAutoPasteboardMode, ArdClipboardData, ArdClipboardFlavor,
    ArdClipboardItem, ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdRequestClipboard,
    ArdScrollWheelEvent, ArdSendClipboard, ArdServerClipboardResponse, ArdServerDragEvent, ArdSetDisplay,
    ArdSetServerScaling, ArdStateChange, ArdStateChangeEvent, ArdViewerInfo, ARD_SCROLL_WHEEL_EVENT_ID,
    NSEVENT_PHASE_BEGAN, NSEVENT_PHASE_CANCELLED, NSEVENT_PHASE_ENDED, NSEVENT_PHASE_NONE,
};
use ironvnc_compression::zlib::{CompressionConfig, Compressor, DecompressionConfig, Decompressor, FlushCompress};
use ironvnc_core::{
    cast_length, Decode as _, Encode, EncodingId, Error, FindLength as _, RectangleHeader, Secret, TypeTag as _,
    VncSlice, VncStr, WriteBuf,
};
use ironvnc_graphics::COLOR_DARK;
use ironvnc_input::{MouseButton, TouchPhase};
use ironvnc_rfc6143_impl::raw::RawDecoder;
use ironvnc_rfc6143_impl::{
    CutTextAction, KeyAction, MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction,
};
use ironvnc_rfc6143_pdu::client::FramebufferUpdateRequest;
use ironvnc_rfc6143_pdu::clipboard::VncClipboard;
use ironvnc_session::{
    make_action_handler, make_rectangle_handler, FramebufferOp, MessageHandler, Session, SessionAction, SessionCtx,
    SessionEvent, SessionPreset, SessionResult,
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
struct SelectedDisplayId(u32);

impl SessionPreset for ArdPreset {
    fn apply(&mut self, session: &mut Session) {
        if let Some(id) = self.display_id.take() {
            session.ctx.extensions.insert(SelectedDisplayId(id));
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
        session.register_action_handler(make_action_handler(on_viewer_info));
        session.register_action_handler(make_action_handler(on_set_clipboard_sync));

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
        session.register_message_handler(ArdServerClipboardResponseHandler);
        session.register_message_handler(ArdStateChangeHandler);
    }

    fn post_apply(&mut self, session: &mut Session) {
        // Override mouse action handlers.
        session.register_action_handler(make_action_handler(on_mouse_button));
        session.register_action_handler(make_action_handler(on_mouse_move));

        // Override mouse and touch wheel action handlers.
        session.register_action_handler(make_action_handler(on_mouse_wheel));
        session.register_action_handler(make_action_handler(on_touch_wheel));

        session.register_action_handler(make_action_handler(on_key));

        // Override clipboard actions handlers.
        session.register_action_handler(make_action_handler(on_cut_text));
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

    let selected_display_id = ctx.extensions.get::<SelectedDisplayId>().copied();

    let ArdDisplaySelected {
        screen_id,
        width,
        height,
        scale_factor,
    } = select_ard_display(display_info2, selected_display_id);

    info!(
        screen_id,
        width,
        height,
        scale_factor = format!("{scale_factor:.2}"),
        "Select ARD screen"
    );

    ctx.event_queue
        .enqueue(SessionEvent::FramebufferSetResizing { enabled: true });

    // Messages order is important when handling DisplayInfo2.
    // `ArdSetDisplay` -> `ArdSetServerScaling` -> `FramebufferUpdateRequest` -> `ArdAutoFrameUpdate`.
    // See FreeVNC source for reference: https://github.com/Devolutions/freevnc/blob/d646458241ad4bad7f83fe9c6b50461e58c82bbe/libfreevnc/client.c#L774-L850

    // TODO: Move ArdSetDisplay logic out of DisplayInfo2 handling.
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

    ctx.framebuffer_ops.enqueue(FramebufferOp::Callback(Box::new(
        move |session: &mut Session, _: &mut WriteBuf| {
            let width = usize::from(width);
            let height = usize::from(height);

            session
                .ctx
                .event_queue
                .enqueue(SessionEvent::FramebufferResized { width, height });

            // There still can be few in-flight updates when MVS is used.
            // If MVS is used,
            // we don't need
            // to reset Framebuffer this way the decoding still is able to process
            // the leftover updates,
            // and MvsDecoder will itself reset the Framebuffer update when needed.
            let mut is_mvs_used = false;
            if width != session.ctx.framebuffer.width() || height != session.ctx.framebuffer.height() {
                if let Some(mut handler) = session.unregister_rectangle_handler(EncodingId::ARD_MVS) {
                    let decoder = handler
                        .as_mut()
                        .as_any_mut()
                        .downcast_mut::<MvsRectangleHandler>()
                        .expect("MvsDecoder is expected to be registered for EncodingId::ARD_MVS");

                    if decoder.1.is_active() {
                        is_mvs_used = true;
                        decoder.1.pending_resize(width, height)?;
                    }

                    session.register_rectangle_handler(handler);
                }
            }

            if !is_mvs_used {
                session.ctx.framebuffer.reset_with_color(width, height, COLOR_DARK);
            }

            Ok(())
        },
    )));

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

fn select_ard_display(
    display_info2: ArdDisplayInfo2,
    selected_display_id: Option<SelectedDisplayId>,
) -> ArdDisplaySelected {
    if let Some(display) = selected_display_id
        .and_then(|display_id| display_info2.displays.iter().find(|display| display.id == display_id.0))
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
        // Although it doesn't seem to make difference.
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

pub fn on_cut_text(CutTextAction { clipboard }: CutTextAction, out: &mut WriteBuf) -> SessionResult<()> {
    let VncClipboard::Text(text) = clipboard else {
        error!("ExtendedClipboard is not supported by ARD");
        return Ok(());
    };

    let flavor1 = ArdClipboardFlavor {
        tag_class: VncStr::from_slice("com.apple.ostype".as_bytes()),
        tag_type: VncStr::from_slice("utf8".as_bytes()),
    };

    let flavor2 = ArdClipboardFlavor {
        tag_class: VncStr::from_slice("com.apple.nspboard-type".as_bytes()),
        tag_type: VncStr::from_slice("NSStringPboardType".as_bytes()),
    };

    let data = ArdClipboardData {
        items: vec![ArdClipboardItem {
            identifier: VncStr::from_slice("public.utf8-plain-text".as_bytes()),
            flavor_flags: 0,
            flavors: vec![flavor1, flavor2],
            flavor_data: VncSlice::from_slice(text.as_bytes()),
        }],
    }
    .encode_vec()?;

    let mut compressed_data = WriteBuf::new();
    let mut compressor = Compressor::new(
        CompressionConfig::default()
            .with_header()
            // ARD requires all pending output to be flushed to the output buffer and output to be byte-boundary-aligned.
            // Because of it `Sync`, `Partial` and `Full` modes are suitable options.
            // Messages with `None` and `Finish` flushing ARD refuses to process.
            // ARD clipboard uses ZLib compression with `Sync` flushing mode. We use the same.
            // FreeVNC reference - https://github.com/Devolutions/freevnc/blob/006adf6faf5a07a81dd560376c58a8a8eb4111a1/libfreevnc/zlib.c#L76-L104.
            .with_flush(FlushCompress::Sync),
    );

    compressor.compress(&data, &mut compressed_data)?;

    ArdSendClipboard {
        promised: false,
        uncompressed_size: cast_length!(data.len(), "ARD clipboard", "uncompressed data length")?,
        compressed_data: VncSlice::from_slice(compressed_data.filled()),
    }
    .encode_buf(out)?;

    Ok(())
}

struct ArdServerClipboardResponseHandler;

impl MessageHandler for ArdServerClipboardResponseHandler {
    fn interest(&self) -> u8 {
        ArdServerClipboardResponse::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        ArdServerClipboardResponse::find_frame_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], _: &mut WriteBuf) -> SessionResult<()> {
        let response = ArdServerClipboardResponse::decode(frame)?;

        if response.uncompressed_size == 0 {
            return Ok(());
        }

        let mut uncompressed_data = WriteBuf::from_vec(Vec::with_capacity(cast_length!(
            response.uncompressed_size,
            "ARD Server Clipboard Response",
            "uncompressed data length"
        )?));
        let mut decompressor = Decompressor::new(DecompressionConfig::default().with_header());

        decompressor.decompress(&response.compressed_data, &mut uncompressed_data)?;

        let data = ArdClipboardData::decode(uncompressed_data.filled())?;

        let item = data
            .items
            .iter()
            .find(|item| item.identifier == VncStr::from("public.utf8-plain-text"));

        if let Some(item) = item {
            ctx.event_queue.enqueue(SessionEvent::Clipboard(
                VncClipboard::Text(VncStr::from_slice(&item.flavor_data)).into_owned(),
            ));
        }

        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct SetViewerInfoAction;

impl SessionAction for SetViewerInfoAction {}

pub fn on_viewer_info(_: SetViewerInfoAction, out: &mut WriteBuf) -> SessionResult<()> {
    // FreeVNC use these values unconditionally. We do the same.
    // FreeVNC reference -  https://github.com/Devolutions/freevnc/blob/006adf6faf5a07a81dd560376c58a8a8eb4111a1/libfreevnc/vnc.c#L1769-L1810
    ArdViewerInfo {
        version: 1,
        viewer_app_id: 1,
        viewer_app_major_version: 3,
        viewer_app_minor_version: 8,
        viewer_app_patch_version: 0,
        osx_major_version: 10,
        osx_minor_version: 15,
        osx_patch_version: 5,
        viewer_command: [0; 32],
    }
    .set_viewer_command_support(ArdStateChange::MESSAGE_TYPE, true)?
    .encode_buf(out)?;

    Ok(())
}

struct ArdStateChangeHandler;

impl MessageHandler for ArdStateChangeHandler {
    fn interest(&self) -> u8 {
        ArdStateChange::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        ArdStateChange::find_frame_length(bytes)
    }

    fn handle(&mut self, _: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()> {
        let state = ArdStateChange::decode(frame)?;
        debug!(event=?state.event_type, "Server sent ArdStateChange");

        if state.event_type == ArdStateChangeEvent::SERVER_PASTEBOARD_UPDATED {
            ArdRequestClipboard {
                promised: false,
                // FreeVNC uses 1234 as the session id unconditionally. We do the same.
                // FreeVNC reference - https://github.com/Devolutions/freevnc/blob/006adf6faf5a07a81dd560376c58a8a8eb4111a1/client/X11/client.c#L430.
                session_id: 1234,
            }
            .encode_buf(out)?;
        }

        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ArdAutoPasteboardAction {
    pub mode: ArdAutoPasteboardMode,
    pub reserved1: u16,
    pub reserved2: u16,
}

impl ArdAutoPasteboardAction {
    pub fn sync() -> Self {
        Self {
            mode: ArdAutoPasteboardMode::Sync,
            reserved1: 0,
            reserved2: 0,
        }
    }

    pub fn manual() -> Self {
        Self {
            mode: ArdAutoPasteboardMode::Manual,
            reserved1: 0,
            reserved2: 0,
        }
    }
}

impl SessionAction for ArdAutoPasteboardAction {}

pub fn on_set_clipboard_sync(sync_clipboard: ArdAutoPasteboardAction, out: &mut WriteBuf) -> SessionResult<()> {
    ArdAutoPasteboard {
        mode: sync_clipboard.mode,
        reserved1: sync_clipboard.reserved1,
        reserved2: sync_clipboard.reserved2,
    }
    .encode_buf(out)?;

    Ok(())
}
