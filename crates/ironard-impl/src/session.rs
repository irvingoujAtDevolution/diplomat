use core::any::Any;

use anyhow::{Context as _, bail};
use ironard_mvs::MvsDecoder;
use ironard_pdu::{
    ARD_MSG_SERVER_FILE_COPY, ARD_MSG_SERVER_FILE_REQUEST_ID, ARD_SCROLL_WHEEL_EVENT_ID, ArdAutoFrameUpdate,
    ArdAutoPasteboard, ArdAutoPasteboardMode, ArdClientEncryption, ArdClipboardData, ArdClipboardFlavor,
    ArdClipboardItem, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdLookupEvent, ArdMagnifyEvent,
    ArdPageSwipeEvent, ArdRequestClipboard, ArdRotationEvent, ArdScrollWheelEvent, ArdSendClipboard,
    ArdServerClipboardResponse, ArdServerDragEvent, ArdServerEncryption, ArdSessionVisibility, ArdSetDisplay,
    ArdSetServerScaling, ArdStateChange, ArdStateChangeEvent, ArdViewerInfo, NSEVENT_PHASE_BEGAN,
    NSEVENT_PHASE_CANCELLED, NSEVENT_PHASE_ENDED, NSEVENT_PHASE_NONE,
};
use ironvnc_clipboard_types::Clipboard;
use ironvnc_compression::zlib::{
    CompressionConfig, CompressionLevel, Compressor, DecompressionConfig, Decompressor, FlushCompress,
};
use ironvnc_core::{
    CheckedPixelFormat, Decode as _, DecodeOwned as _, Encode as _, EncodingId, Error, FindLength as _, Map,
    RectangleHeader, Secret, StaticName as _, TypeTag as _, VncSlice, VncStr, WriteBuf, cast_int, cast_length,
    float_eq,
};
use ironvnc_graphics::COLOR_DARK;
use ironvnc_input::{MouseButton, TouchPhase};
use ironvnc_rfc6143_impl::raw::RawDecoder;
use ironvnc_rfc6143_impl::{
    CutTextAction, KeyAction, MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction,
};
use ironvnc_rfc6143_pdu::client::FramebufferUpdateRequest;
use ironvnc_rfc6143_pdu::server::{Bell, FramebufferUpdate, ServerCutText, SetColorMapEntries};
use ironvnc_session::{
    DisplayCtx, Extension, FramebufferOp, MAIN_SCREEN_ID, MessageHandler, ResolutionQuality, Session, SessionAction,
    SessionCallback, SessionCtx, SessionEvent, SessionPreset, SessionResult, make_action_handler,
    make_rectangle_handler,
};
use tracing::{debug, error, trace};

use crate::cursor::ArdCursorImageDecoder;
use crate::encryption::aes128_ecb_decrypt_bytes_in_place;
use crate::graphics::{Zlib16GrayDecoder, ZlibHalftoneDecoder, ZlibThousandsDecoder};
use crate::input_event::ArdInputEncryptor;
use crate::{AES128_KEY_LEN, ArdEncryptionContext};

// This limitation was discovered experimentally with ARD. A maximum of 15_026_411 characters/bytes could be transferred.
// It is also worth noting that the server can accept a buffer of size 104_857_481 characters/bytes (after decompression).
// This value was discovered experimentally with IronVNC.
pub const MAX_CLIPBOARD_SIZE: usize = 15 * 1000 * 1000; // 15 MB

// FreeVNC uses 1234 as the session id unconditionally. We do the same.
// FreeVNC reference - https://github.com/Devolutions/freevnc/blob/006adf6faf5a07a81dd560376c58a8a8eb4111a1/client/X11/client.c#L430.
pub const ARD_REQUEST_CLIPBOARD_SESSION_ID: u32 = 1234;

pub type MvsRectangleHandler = (EncodingId, MvsDecoder);

pub struct ArdPreset {
    session_key: Secret<[u8; AES128_KEY_LEN]>,
}

impl ArdPreset {
    pub fn new(session_key: Secret<[u8; AES128_KEY_LEN]>) -> Self {
        Self { session_key }
    }
}

impl SessionPreset for ArdPreset {
    fn apply(&mut self, session: &mut Session) -> SessionResult<()> {
        session.ctx_mut().extensions.insert(ArdInputEncryptor {
            session_key: self.session_key.clone(),
            last_event_time: None,
        });

        session.register_rectangle_handler(make_rectangle_handler(on_server_encryption));
        session.register_rectangle_handler(make_rectangle_handler(on_cursor_position));
        session.register_rectangle_handler(make_rectangle_handler(on_display_info));
        session.register_rectangle_handler(make_rectangle_handler(on_display_info_2));

        session.register_action_handler(make_action_handler(on_viewer_info));
        session.register_action_handler(make_action_handler(on_enable_ard_session_encryption));
        session.register_action_handler(make_action_handler(on_set_clipboard_sync));
        session.register_action_handler(make_action_handler(on_ard_set_display_action));
        session.register_action_handler(make_action_handler(on_ard_set_server_scaling_action));
        session.register_action_handler(make_action_handler(on_ard_magnify_action));
        session.register_action_handler(make_action_handler(on_ard_rotation_action));
        session.register_action_handler(make_action_handler(on_ard_page_swipe_action));
        session.register_action_handler(make_action_handler(on_ard_lookup_action));
        session.register_action_handler(make_action_handler(on_ard_session_visibility_action));
        session.register_action_handler(make_action_handler(on_ard_scroll_wheel_action));

        let source_pixel_format = CheckedPixelFormat::new(session.ctx().current_display().pixel_format)
            .context("source pixel format is not well-formed")?;

        session.register_rectangle_handler(ArdCursorImageDecoder::new(RawDecoder::new(source_pixel_format)));

        session.register_rectangle_handler((
            EncodingId::ARD_MVS,
            MvsDecoder::new(session.ctx().framebuffer.width(), session.ctx().framebuffer.height())
                .context("failed to initialize MVS decoder")?,
        ));

        session.register_rectangle_handler((EncodingId::ZLIB_HALFTONE, ZlibHalftoneDecoder::default()));
        session.register_rectangle_handler((EncodingId::ZLIB_16GRAY, Zlib16GrayDecoder::default()));
        session.register_rectangle_handler((EncodingId::ZLIB_THOUSANDS, ZlibThousandsDecoder::default()));

        session.register_message_handler(ArdServerDragEventHandler);
        session.register_message_handler(ArdServerClipboardResponseHandler);
        session.register_message_handler(ArdStateChangeHandler);

        session.ctx_mut().extensions.insert(WaitForInitialDisplayInfo2);

        Ok(())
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

struct WaitForInitialDisplayInfo2;

struct ReportNewDisplaysAvailableOnNextDisplayInfo2;

pub fn on_display_info_2(
    display_info2: ArdDisplayInfo2,
    ctx: &mut SessionCtx,
    _: RectangleHeader,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    debug!(%display_info2);

    let mut width = ctx.framebuffer.width();
    let mut height = ctx.framebuffer.height();

    let displays = display_info2_to_display_ctx(&display_info2, ctx);
    if ctx.extensions.remove::<WaitForInitialDisplayInfo2>().is_some() {
        // ARD usually sends two ArdDisplayInfo2 messages.
        // We want to emit NewDisplaysAvailable event on second one ArdDisplayInfo2
        // because we might request a new scale factor,
        // and the display resolutions changed.
        ctx.extensions.insert(ReportNewDisplaysAvailableOnNextDisplayInfo2);

        // If the server reported only one display, it's the current display.
        #[expect(clippy::missing_panics_doc, reason = "it's checked that one item is present")]
        if displays.len() == 1 {
            ctx.current_display_id = *displays.iter().next().expect("one item is present").0;
        }
        ctx.displays.clone_from(&displays);

        ctx.current_display_mut().scale_factor =
            update_screen_scaling_factor(ctx.current_display().scale_factor, ctx.resolution_quality, out)?;
    } else {
        update_current_display_information(display_info2, ctx, out)?;

        if !displays_equal(&displays, &ctx.displays) {
            // We want to update the information about every screen expect the current one,
            // because it got updated in ard_resize and global screen.
            // When switching screen,
            // ARD server reports different resolution for the global resolution,
            // although it shouldn't change from the start.
            // So we keep the first settings for the global screen.
            let current_display = *ctx.current_display();
            let global_screen = ctx.displays.get(&MAIN_SCREEN_ID).copied();

            ctx.displays = displays;

            ctx.displays.insert(ctx.current_display_id, current_display);
            if let Some(global_screen) = global_screen {
                ctx.displays.insert(MAIN_SCREEN_ID, global_screen);
            }
        }

        if ctx
            .extensions
            .remove::<ReportNewDisplaysAvailableOnNextDisplayInfo2>()
            .is_some()
        {
            ctx.event_queue.enqueue(SessionEvent::NewDisplaysAvailable);
        }

        let current_display = ctx.current_display();
        width = current_display.width;
        height = current_display.height;
    }

    //  Messages order is important when handling DisplayInfo2.
    // `FramebufferUpdateRequest` -> `ArdAutoFrameUpdate`.
    // See FreeVNC source for reference: https://github.com/Devolutions/freevnc/blob/d646458241ad4bad7f83fe9c6b50461e58c82bbe/libfreevnc/client.c#L774-L850
    let width = cast_int!(width, "DisplayInfo2 handling", "width")?;
    let height = cast_int!(height, "DisplayInfo2 handling", "height")?;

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

    return Ok(());

    fn displays_equal(lhs: &Map<u32, DisplayCtx>, rhs: &Map<u32, DisplayCtx>) -> bool {
        let mut lhs = lhs.iter().map(|(k, v)| (*k, *v)).collect::<Vec<(u32, DisplayCtx)>>();
        lhs.sort_by_key(|(display_id, _)| *display_id);

        let mut rhs = rhs.iter().map(|(k, v)| (*k, *v)).collect::<Vec<(u32, DisplayCtx)>>();
        rhs.sort_by_key(|(display_id, _)| *display_id);

        lhs.len() == rhs.len()
            && lhs.iter().zip(rhs).all(|(l, r)| {
                l.0 == r.0
                    && l.1.width == r.1.width
                    && l.1.height == r.1.height
                    && l.1.pixel_format == r.1.pixel_format
                    && float_eq!(l.1.scale_factor, r.1.scale_factor)
            })
    }
}

fn display_info2_to_display_ctx(display_info2: &ArdDisplayInfo2, ctx: &mut SessionCtx) -> Map<u32, DisplayCtx> {
    let mut displays = Map::new();
    let pixel_format = ctx.current_display().pixel_format;

    for display_info in display_info2.displays.iter() {
        let display = DisplayCtx {
            width: if ctx.resolution_quality == ResolutionQuality::High {
                display_info.backing_width()
            } else {
                display_info.width()
            },
            height: if ctx.resolution_quality == ResolutionQuality::High {
                display_info.backing_height()
            } else {
                display_info.height()
            },
            pixel_format,
            scale_factor: if ctx.resolution_quality == ResolutionQuality::High {
                1.0
            } else {
                display_info.scale_factor()
            },
        };

        displays.insert(display_info.id, display);
    }

    // When there's one display on a remote system.
    // ARD reports two displays.
    // The first display is always global, the second one is an actual display.
    // In this context, they are the same, and we don't need to store them both
    if displays.len() != 1 {
        let global_display = DisplayCtx {
            width: usize::from(display_info2.global_backing_width),
            height: usize::from(display_info2.global_backing_height),
            pixel_format,
            scale_factor: display_info2.global_screen_scale_factor(),
        };

        displays.insert(MAIN_SCREEN_ID, global_display);
    }

    displays
}

fn update_current_display_information(
    display_info2: ArdDisplayInfo2,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let current_ard_display = display_info2
        .displays
        .iter()
        .find(|ard_display| ard_display.id == ctx.current_display_id);

    let mut width = ctx.framebuffer.width();
    let mut height = ctx.framebuffer.height();

    if let Some(current_ard_display) = current_ard_display {
        if current_ard_display.backing_width() != width || current_ard_display.backing_height() != height {
            (width, height) = if ctx.resolution_quality == ResolutionQuality::High {
                (
                    current_ard_display.backing_width(),
                    current_ard_display.backing_height(),
                )
            } else {
                (current_ard_display.width(), current_ard_display.height())
            };

            let current_scale_factor = ctx.current_display().scale_factor;
            if ctx.resolution_quality != ResolutionQuality::High {
                // Set the scale factor to the new remote resolution factor of the display
                let new_scale_factor = current_ard_display.scale_factor();
                if !float_eq!(new_scale_factor, current_scale_factor) {
                    ctx.current_display_mut().scale_factor =
                        update_screen_scaling_factor(new_scale_factor, ctx.resolution_quality, out)?;
                }
            }

            ard_resize(width, height, ctx);
        }
    } else if ctx.current_display_id == MAIN_SCREEN_ID
        && (usize::from(display_info2.global_backing_width) != width
            || usize::from(display_info2.global_backing_height) != height)
    {
        (width, height) = (
            usize::from(display_info2.global_backing_width),
            usize::from(display_info2.global_backing_height),
        );

        ard_resize(width, height, ctx);
    }

    let current_display = ctx.current_display_mut();
    current_display.width = width;
    current_display.height = height;

    Ok(())
}

fn ard_resize(width: usize, height: usize, ctx: &mut SessionCtx) {
    ctx.event_queue
        .enqueue(SessionEvent::FramebufferSetResizing { enabled: true });

    ctx.framebuffer_ops
        .enqueue(FramebufferOp::Callback(SessionCallback::new(
            move |session: &mut Session, _: &mut WriteBuf| {
                session
                    .ctx_mut()
                    .event_queue
                    .enqueue(SessionEvent::FramebufferResized { width, height });
                // There still can be few in-flight updates when MVS is used.
                // If MVS is used,
                // we don't need
                // to reset Framebuffer this way the decoding still is able to process
                // the leftover updates,
                // and MvsDecoder will itself reset the Framebuffer update when needed.
                let mut is_mvs_used = false;
                if (width != session.ctx().framebuffer.width() || height != session.ctx().framebuffer.height())
                    && let Some(mut handler) = session.unregister_rectangle_handler(EncodingId::ARD_MVS)
                {
                    #[expect(
                        clippy::as_conversions,
                        reason = "`as` used here to help the compiler to infer target type"
                    )]
                    let decoder = (handler.as_mut() as &mut dyn Any)
                        .downcast_mut::<MvsRectangleHandler>()
                        .expect("MvsDecoder is expected to be registered for EncodingId::ARD_MVS");

                    if decoder.1.is_active() {
                        is_mvs_used = true;

                        let is_global_screen = session.ctx().current_display_id == MAIN_SCREEN_ID;
                        decoder.1.pending_resize(width, height, is_global_screen);
                    }

                    session.register_rectangle_handler(handler);
                }

                if !is_mvs_used {
                    session
                        .ctx_mut()
                        .framebuffer
                        .reset_with_color(width, height, COLOR_DARK);
                }

                Ok(())
            },
        )));
}

#[derive(Clone)]
pub struct ArdSetDisplayAction {
    pub display_id: u32,
}

impl SessionAction for ArdSetDisplayAction {}

fn on_ard_set_display_action(
    ArdSetDisplayAction { display_id }: ArdSetDisplayAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let screen = ctx
        .displays
        .get_mut(&display_id)
        .with_context(|| format!("there isn't a display with {display_id}"))?;

    debug!(
        display_id,
        width = screen.width,
        height = screen.height,
        scale_factor = format!("{:.2}", screen.scale_factor),
        "Selected an ARD screen"
    );

    let global = display_id == MAIN_SCREEN_ID;
    ArdSetDisplay {
        global,
        reserved: 0,
        screen_id: if global { u32::MAX } else { display_id },
    }
    .encode_buf(out)?;

    FramebufferUpdateRequest {
        incremental: false,
        x_position: 0,
        y_position: 0,
        width: cast_int!(screen.width, FramebufferUpdateRequest::NAME, "width")?,
        height: cast_int!(screen.height, FramebufferUpdateRequest::NAME, "width")?,
    }
    .encode_buf(out)?;

    ctx.current_display_id = display_id;

    screen.scale_factor = update_screen_scaling_factor(screen.scale_factor, ctx.resolution_quality, out)?;

    Ok(())
}

fn update_screen_scaling_factor(
    mut scaling_factor: f64,
    resolution_quality: ResolutionQuality,
    out: &mut WriteBuf,
) -> SessionResult<f64> {
    if resolution_quality == ResolutionQuality::High {
        scaling_factor = 1.0;
    }

    on_ard_set_server_scaling_action(ArdSetServerScalingAction { scaling_factor }, out)?;

    Ok(scaling_factor)
}

#[derive(Clone)]
pub struct ArdSetServerScalingAction {
    pub scaling_factor: f64,
}

impl SessionAction for ArdSetServerScalingAction {}

fn on_ard_set_server_scaling_action(
    ArdSetServerScalingAction { scaling_factor }: ArdSetServerScalingAction,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    debug!(?scaling_factor, "Sending SetServerScaling");
    ArdSetServerScaling { scaling_factor }.encode_buf(out)?;

    Ok(())
}

/// Controls whether the ARD host's local user can see the session.
#[derive(Debug, Clone)]
pub struct ArdSessionVisibilityAction {
    pub show: bool,
    pub text: String,
}

impl ArdSessionVisibilityAction {
    pub fn lock(text: String) -> Self {
        Self { show: false, text }
    }

    pub fn unlock() -> Self {
        Self {
            show: true,
            text: String::new(),
        }
    }
}

impl SessionAction for ArdSessionVisibilityAction {}

fn on_ard_session_visibility_action(
    ArdSessionVisibilityAction { show, text }: ArdSessionVisibilityAction,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    debug!(show, "Sending ARD session visibility update");
    ArdSessionVisibility {
        show,
        text: VncSlice::from_slice(text.as_bytes()),
    }
    .encode_buf(out)?;

    Ok(())
}

/// Direct, lossless ARD scroll-wheel action that mirrors the wire `ArdScrollWheelEvent`
/// PDU field-for-field (except `x` / `y`, which are read from the session's tracked
/// pointer position). Intended for Cocoa-side consumers that have an `NSEvent` in hand
/// and want to forward every dimension (precise pixel deltas, phase, momentum phase,
/// scroll count, flags) without going through the generic
/// [`ironvnc_rfc6143_impl::MouseWheelAction`] / [`ironvnc_rfc6143_impl::TouchWheelAction`]
/// path, which zero most of the PDU fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArdScrollWheelAction {
    /// Rounded line deltas (typically NSEvent.deltaX/Y rounded to i16).
    pub delta_x: i16,
    pub delta_y: i16,
    pub delta_z: i16,
    /// 16.16 fixed-point representation of the raw float deltas.
    pub fixed_delta_x: u32,
    pub fixed_delta_y: u32,
    pub fixed_delta_z: u32,
    /// Precise pixel deltas (typically `NSEvent.scrollingDeltaX/Y` reinterpreted as
    /// `f32::to_bits`).
    pub point_delta_x: u32,
    pub point_delta_y: u32,
    pub point_delta_z: u32,
    /// `NSEventPhase.rawValue` for the scroll itself
    /// (`Began` / `Stationary` / `Changed` / `Ended` / `Cancelled` / `MayBegin`).
    pub scroll_phase: u32,
    /// `NSEventPhase.rawValue` for the momentum phase that follows a fling.
    pub momentum_phase: u32,
    pub scroll_count: u32,
    /// `NSEvent.modifierFlags.rawValue` and/or other implementation-defined flag bits.
    pub flags: u32,
}

impl SessionAction for ArdScrollWheelAction {}

fn scaled_pointer_position(ctx: &SessionCtx) -> (u16, u16) {
    let scale_factor = ctx.current_display().scale_factor;

    #[expect(
        clippy::as_conversions,
        reason = "there is no other way when working with float <-> an integer type conversions"
    )]
    (
        (ctx.pointer.x as f64 / scale_factor).round() as u16,
        (ctx.pointer.y as f64 / scale_factor).round() as u16,
    )
}

fn on_ard_scroll_wheel_action(
    action: ArdScrollWheelAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let (scaled_x_position, scaled_y_position) = scaled_pointer_position(ctx);

    let ArdScrollWheelAction {
        delta_x,
        delta_y,
        delta_z,
        fixed_delta_x,
        fixed_delta_y,
        fixed_delta_z,
        point_delta_x,
        point_delta_y,
        point_delta_z,
        scroll_phase,
        momentum_phase,
        scroll_count,
        flags,
    } = action;

    ArdScrollWheelEvent {
        version: 1,
        tp: u16::from(ARD_SCROLL_WHEEL_EVENT_ID),
        delta_x,
        delta_y,
        delta_z,
        fixed_delta_x,
        fixed_delta_y,
        fixed_delta_z,
        point_delta_x,
        point_delta_y,
        point_delta_z,
        scroll_phase,
        momentum_phase,
        scroll_count,
        flags,
        x: scaled_x_position,
        y: scaled_y_position,
    }
    .encode_buf(out)?;

    Ok(())
}

/// Direct ARD magnification action. The cursor position is taken from the session's tracked pointer state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArdMagnifyAction {
    pub scale_factor: f64,
}

impl SessionAction for ArdMagnifyAction {}

fn on_ard_magnify_action(
    ArdMagnifyAction { scale_factor }: ArdMagnifyAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let (x, y) = scaled_pointer_position(ctx);
    ArdMagnifyEvent { scale_factor, x, y }.encode_buf(out)?;
    Ok(())
}

/// Direct ARD rotation action. The cursor position is taken from the session's tracked pointer state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArdRotationAction {
    pub rotation: f64,
}

impl SessionAction for ArdRotationAction {}

fn on_ard_rotation_action(
    ArdRotationAction { rotation }: ArdRotationAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let (x, y) = scaled_pointer_position(ctx);
    ArdRotationEvent { rotation, x, y }.encode_buf(out)?;
    Ok(())
}

/// Direct ARD page-swipe action. The cursor position is taken from the session's tracked pointer state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArdPageSwipeAction {
    pub motion: u32,
    pub swipe_mask: u32,
    pub progress: f32,
    pub position_x: f32,
    pub position_y: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub velocity_z: f32,
    pub flag_bits: u32,
    pub flavor: u32,
}

impl SessionAction for ArdPageSwipeAction {}

fn on_ard_page_swipe_action(action: ArdPageSwipeAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let (mouse_x, mouse_y) = scaled_pointer_position(ctx);
    let ArdPageSwipeAction {
        motion,
        swipe_mask,
        progress,
        position_x,
        position_y,
        velocity_x,
        velocity_y,
        velocity_z,
        flag_bits,
        flavor,
    } = action;

    ArdPageSwipeEvent {
        motion,
        swipe_mask,
        progress,
        position_x,
        position_y,
        velocity_x,
        velocity_y,
        velocity_z,
        flag_bits,
        flavor,
        mouse_x,
        mouse_y,
    }
    .encode_buf(out)?;

    Ok(())
}

/// Direct ARD lookup action at the session's tracked pointer position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArdLookupAction;

impl SessionAction for ArdLookupAction {}

fn on_ard_lookup_action(_: ArdLookupAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let (x, y) = scaled_pointer_position(ctx);
    ArdLookupEvent { x, y }.encode_buf(out)?;
    Ok(())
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

    match ctx.extensions.get_mut::<ArdInputEncryptor>() {
        Some(ard_input_encryptor) => ard_input_encryptor.new_pointer_event(pointer)?.encode_buf(out)?,
        None => pointer.encode_buf(out)?,
    };

    Ok(())
}

pub fn on_mouse_move(to: MovePointerAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let pointer = ironvnc_rfc6143_impl::make_pointer_event_from_pointer_move_action(to, ctx)?;

    match ctx.extensions.get_mut::<ArdInputEncryptor>() {
        Some(ard_input_encryptor) => ard_input_encryptor.new_pointer_event(pointer)?.encode_buf(out)?,
        None => pointer.encode_buf(out)?,
    };

    Ok(())
}

pub fn on_key(KeyAction { is_down, key }: KeyAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    match ctx.extensions.get_mut::<ArdInputEncryptor>() {
        Some(ard_input_event) => {
            ard_input_event.new_key_event(is_down, key)?.encode_buf(out)?;
        }
        None => ironvnc_rfc6143_impl::on_key(KeyAction { is_down, key }, out)?,
    }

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

    let scale_factor = ctx.current_display().scale_factor;

    ctx.pointer.wheel_delta_x_acc += delta_x;
    ctx.pointer.wheel_delta_y_acc += delta_y;

    if ctx.pointer.wheel_delta_y_acc.abs() >= 1.
        || ctx.pointer.wheel_delta_x_acc.abs() >= 1.
        // Send ArdScrollWheelEvent explicitly to notify the server that the movement ended.
        // Although it doesn't seem to make difference.
        || momentum_phase == NSEVENT_PHASE_ENDED
        || momentum_phase == NSEVENT_PHASE_CANCELLED
    {
        #[expect(clippy::as_conversions, reason = "there is no other way for casting f32 to i16")]
        let (delta_x, delta_y) = {
            (
                ctx.pointer.wheel_delta_x_acc.trunc() as i16,
                ctx.pointer.wheel_delta_y_acc.trunc() as i16,
            )
        };
        #[expect(
            clippy::as_conversions,
            reason = "there is no other way when working with float <-> an integer type conversions"
        )]
        let (scaled_x_position, scaled_y_position) = {
            (
                (ctx.pointer.x as f64 / scale_factor).round() as u16,
                (ctx.pointer.y as f64 / scale_factor).round() as u16,
            )
        };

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

pub fn compress_ard_clipboard_data(data: &ArdClipboardData<'_>) -> SessionResult<(VncSlice<'static>, u32)> {
    let data = data.encode_vec()?;

    // Because of the usage of `FlushCompress::Sync`, we need to explicitly set the size of an output buffer based on the size of the input buffer.
    // Otherwise, some amount of payload can be lost between compression and decompression routine.
    // FreeVNC sets start length to uncompressed data length with addition of 64 bytes. We do the same.
    // FreeVNC reference - https://github.com/Devolutions/freevnc/blob/006adf6faf5a07a81dd560376c58a8a8eb4111a1/libfreevnc/vnc.c#L3075.
    let output_buffer_size = data
        .len()
        .checked_add(64)
        .context("ARD clipboard data has too many items")?;

    let mut compressed_data = WriteBuf::new();
    let mut compressor = Compressor::new(
        CompressionConfig::default()
            .with_header()
            // ARD requires all pending output to be flushed to the output buffer and output to be byte-boundary-aligned.
            // Because of it `Sync`, `Partial` and `Full` modes are suitable options.
            // Messages with `None` and `Finish` flushing ARD refuses to process.
            // ARD clipboard uses ZLib compression with `Sync` flushing mode. We use the same.
            // FreeVNC reference - https://github.com/Devolutions/freevnc/blob/006adf6faf5a07a81dd560376c58a8a8eb4111a1/libfreevnc/zlib.c#L76-L104.
            .with_flush(FlushCompress::Sync)
            // IO operations tends to be slower than CPU operation, so greater compression level leads to decrease of IO-usage with increase of CPU-usage.
            // FreeVNC uses default level of compression, we do the same, as it seems like a good middle-ground.
            // FreeVNC reference - https://github.com/Devolutions/freevnc/blob/006adf6faf5a07a81dd560376c58a8a8eb4111a1/libfreevnc/zlib.c#L59.
            .with_level(CompressionLevel::default())
            .with_output_buffer_size(output_buffer_size),
    );

    compressor.compress(&data, &mut compressed_data)?;

    let compressed_data = VncSlice::from_slice(compressed_data.filled()).into_owned();
    let uncompressed_size = cast_length!(data.len(), "ARD clipboard", "uncompressed data length")?;

    Ok((compressed_data, uncompressed_size))
}

pub fn on_cut_text(CutTextAction { text }: CutTextAction, out: &mut WriteBuf) -> SessionResult<()> {
    if text.len() > MAX_CLIPBOARD_SIZE {
        error!(
            "Clipboard text with size {} exceeds maximum allowed size of {}",
            text.len(),
            MAX_CLIPBOARD_SIZE
        );
        return Ok(());
    }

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
    };

    let (compressed_data, uncompressed_size) = compress_ard_clipboard_data(&data)?;

    ArdSendClipboard {
        promised: false,
        uncompressed_size,
        compressed_data,
    }
    .encode_buf(out)?;

    Ok(())
}

struct ArdServerClipboardResponseHandler;

pub fn decompress_ard_clipboard_data(
    compressed_data: VncSlice<'_>,
    uncompressed_size: u32,
) -> SessionResult<ArdClipboardData<'_>> {
    let mut uncompressed_data = WriteBuf::from_vec(Vec::with_capacity(cast_length!(
        uncompressed_size,
        "ARD Server Clipboard Response",
        "uncompressed data length"
    )?));
    let mut decompressor = Decompressor::new(DecompressionConfig::default().with_header());

    decompressor.decompress(&compressed_data, &mut uncompressed_data)?;

    let data = ArdClipboardData::decode_owned(uncompressed_data.filled())?;

    Ok(data)
}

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

        let data = decompress_ard_clipboard_data(response.compressed_data, response.uncompressed_size)?;

        let item = data
            .items
            .into_iter()
            .find(|item| item.identifier == VncStr::from("public.utf8-plain-text"));

        if let Some(item) = item {
            let text = String::from_utf8(item.flavor_data.into_bytes()).context("ARD server sent non UTF-8 text")?;
            ctx.event_queue
                .enqueue(SessionEvent::Clipboard(Clipboard::new_text(text)));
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
    .set_viewer_command_support(FramebufferUpdate::MESSAGE_TYPE, true)?
    .set_viewer_command_support(SetColorMapEntries::MESSAGE_TYPE, true)?
    .set_viewer_command_support(Bell::MESSAGE_TYPE, true)?
    .set_viewer_command_support(ServerCutText::MESSAGE_TYPE, true)?
    .set_viewer_command_support(ArdStateChange::MESSAGE_TYPE, true)?
    .set_viewer_command_support(ArdServerClipboardResponse::MESSAGE_TYPE, true)?
    .set_viewer_command_support(ArdServerDragEvent::MESSAGE_TYPE, true)?
    // ARD_MSG_SERVER_FILE_REQUEST_ID and ARD_MSG_SERVER_FILE_COPY are supported neither in FreeVNC, nor in IronVNC.
    // But, the messages are propagated in FreeVNC, we do the same.
    // FreeVNC reference - https://github.com/Devolutions/freevnc/blob/006adf6faf5a07a81dd560376c58a8a8eb4111a1/libfreevnc/vnc.c#L1794-L1798.
    .set_viewer_command_support(ARD_MSG_SERVER_FILE_REQUEST_ID, true)?
    .set_viewer_command_support(ARD_MSG_SERVER_FILE_COPY, true)?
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
                session_id: ARD_REQUEST_CLIPBOARD_SESSION_ID,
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

#[derive(Debug, Clone)]
pub struct EnableArdSessionEncryptionAction;

impl SessionAction for EnableArdSessionEncryptionAction {}

pub fn on_enable_ard_session_encryption(_: EnableArdSessionEncryptionAction, out: &mut WriteBuf) -> SessionResult<()> {
    ArdClientEncryption::enable_server_messages_encryption().encode_buf(out)?;

    Ok(())
}

fn on_server_encryption(
    server_encryption: ArdServerEncryption,
    ctx: &mut SessionCtx,
    _: RectangleHeader,
    _: &mut WriteBuf,
) -> SessionResult<()> {
    if server_encryption.version != 1 {
        bail!("unknown server encryption version: {}", server_encryption.version);
    }

    debug!("Received ArdServerEncryption");

    // To avoid double encryption of input events, we remove the ArdInputEncryptor from the extensions
    // and then send the standard RFB input events.
    let Some(ard_input_encryptor) = ctx.extensions.remove::<ArdInputEncryptor>() else {
        // Encryption was already established; ignore duplicate PDU.
        debug!("ArdServerEncryption received again; ignoring");
        return Ok(());
    };

    let mut key = server_encryption.key;
    let mut iv = server_encryption.iv;

    aes128_ecb_decrypt_bytes_in_place(&ard_input_encryptor.session_key, key.as_mut())?;
    aes128_ecb_decrypt_bytes_in_place(&ard_input_encryptor.session_key, iv.as_mut())?;

    ctx.event_queue
        .enqueue(SessionEvent::Callback(SessionCallback::new(|_, out| {
            ArdClientEncryption::enable_client_messages_encryption().encode_buf(out)?;
            Ok(())
        })));

    ctx.event_queue
        .enqueue(SessionEvent::Custom(Extension::new(ArdEncryptionContext::new(key, iv))));

    Ok(())
}
