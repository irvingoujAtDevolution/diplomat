use anyhow::Context as _;
use ironvnc_core::{
    cast_int, Decode as _, Encode as _, EncodingId, Error, FindLength as _, RectangleHeader, TypeTag as _, WriteBuf,
};
use ironvnc_graphics::Region;
use ironvnc_rfbext_pdu::continuous_updates::{EnableContinuousUpdates, EndOfContinuousUpdates};
use ironvnc_rfbext_pdu::copy_rect::CopyRect;
use ironvnc_rfbext_pdu::desktop_name::DesktopName;
use ironvnc_rfbext_pdu::fence::{Fence, FenceFlags};
use ironvnc_rfbext_pdu::screen::{DesktopSize, ExtendedDesktopSize, ExtendedDesktopStatus, Screen, SetDesktopSize};
use ironvnc_session::{
    make_action_handler, make_message_handler, make_rectangle_handler, MessageHandler, Session, SessionCallback,
    SessionCtx, SessionEvent, SessionPreset, SessionResult, SetDesktopSizeAction,
};

use crate::graphics::HextileDecoder;
use crate::{graphics, on_cut_text_extended, ServerCutTextHandler, TightDecoder};

#[derive(Default, Clone, Copy, Debug)]
pub struct RfbextPreset;

impl SessionPreset for RfbextPreset {
    fn apply(&mut self, session: &mut Session) {
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id123
        // A client which requests the Extended Clipboard pseudo-encoding is declaring that
        // it supports the extended versions of the ClientCutText and ServerCutText messages.
        // TODO(@CBenoit): separate the extended clipboard message and handle it here.
        //session.register_message_handler(make_message_handler(on_extended_clipboard));

        // With EXTENDED_DESKTOP_SIZE we can get notifications from the server about remote screen layout
        // changes and adjusts client's windows size respectively.
        //
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding
        // > A client which requests the ExtendedDesktopSize pseudo-encoding is declaring that
        // > it is capable of coping with a change in the framebuffer width, height, and/or screen configuration.
        //
        // After the initial FramebufferUpdateRequest is sent, we expect an ExtendedDesktopSize rectangle:
        //
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding
        // > The server must send an ExtendedDesktopSize rectangle in response to a FramebufferUpdateRequest
        // > with incremental set to zero, assuming the client has requested the ExtendedDesktopSize
        // > pseudo-encoding using the SetEncodings message. This requirement is needed so that the client
        // > has a reliable way of fetching the initial screen configuration,
        // > and to determine if the server supports the SetDesktopSize message.
        session.register_rectangle_handler(make_rectangle_handler(on_extended_desktop_size));

        // https://github.com/ultravnc/UltraVNC/issues/8#issuecomment-757503461
        // UltraVNC sends DESKTOP_SIZE on resolution change on the server side,
        // even if EXTENDED_DESKTOP_SIZE is supported.
        //
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#774desktopsize-pseudo-encoding
        // > A client which requests the DesktopSize pseudo-encoding is declaring that it is capable of
        // > coping with a change in the framebuffer width and/or height.
        session.register_rectangle_handler(make_rectangle_handler(on_desktop_size));

        session.register_rectangle_handler(make_rectangle_handler((EncodingId::DESKTOP_NAME, on_desktop_name)));

        let pixel_format = session.ctx.current_display().pixel_format;
        let raw_decoder = ironvnc_rfc6143_impl::raw::RawDecoder::new(pixel_format);
        let zlib_decoder = graphics::ZlibDecoder::new(raw_decoder);
        session.register_rectangle_handler((EncodingId::ZLIB, zlib_decoder));

        session
            .ctx
            .event_queue
            .enqueue(SessionEvent::Callback(SessionCallback::new(|session, _| {
                let pixel_format = session.ctx.current_display().pixel_format;
                let decoder = HextileDecoder::new(pixel_format).context("Hextile decoder initialization")?;
                session.register_rectangle_handler((EncodingId::HEXTILE, decoder));

                Ok(())
            })));

        session
            .ctx
            .event_queue
            .enqueue(SessionEvent::Callback(SessionCallback::new(|session, _| {
                let pixel_format = session.ctx.current_display().pixel_format;
                let decoder = TightDecoder::new(pixel_format).context("Tight decoder initialization")?;
                session.register_rectangle_handler((EncodingId::TIGHT, decoder));

                // For TightDecoder is responsible for decoding TIGHT_PNG encoding as well.
                let decoder = TightDecoder::new(pixel_format).context("TightPNG decoder initialization")?;
                session.register_rectangle_handler((EncodingId::TIGHT_PNG, decoder));

                Ok(())
            })));

        session.register_rectangle_handler(make_rectangle_handler((EncodingId::COPY_RECT, on_copy_rect)));

        session.register_action_handler(make_action_handler(on_set_desktop_size));

        session.register_action_handler(make_action_handler(on_cut_text_extended));
        session.register_message_handler(make_message_handler(on_end_of_continuous_updates));
        session.register_message_handler(FenceHandler);
    }

    fn post_apply(&mut self, session: &mut Session) {
        // This overrides the ServerCutText handler (when already set).
        session.register_message_handler(ServerCutTextHandler);
    }
}

/// The screen configuration extracted from the SCREEN structure of the [ExtendedDesktopSize Pseudo-encoding][source]
///
/// [source]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding
pub struct ScreenConfig {
    pub id: u32,
    pub flags: u32,
}

pub fn on_extended_desktop_size(
    extended_desktop_size: ExtendedDesktopSize,
    ctx: &mut SessionCtx,
    header: RectangleHeader,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    // Note that we MUST NOT send a framebuffer update request message with incremental set to false
    // when receiving a ExtendedDesktopSize rectangle.
    //
    // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding
    // > A consequence of this is that a client must not respond to an ExtendedDesktopSize
    // > rectangle by sending a FramebufferUpdateRequest with incremental set to zero.
    // > Doing so would make the system go into an infinite loop.

    let status = ExtendedDesktopStatus::try_from(header.y_position)?;
    let reason = match header.x_position {
        0 => String::from("The screen layout was changed via non-RFB means on the server"),
        1 => String::from("The client requested a change of the screen layout"),
        2 => String::from("Another client requested a change of the screen layout"),
        _ => format!("Unknown ExtendedDesktopSize reason: {}", header.x_position),
    };

    debug!(?extended_desktop_size, %status, reason, "Received ExtendedDesktopSize");

    // We assume that the first element is always the primary screen.
    let screen = extended_desktop_size
        .screens
        .first()
        .context("ExtendedDesktopSize message with no active screens")?;

    let previous_config = ctx.extensions.insert(ScreenConfig {
        id: screen.id,
        flags: screen.flags,
    });

    if previous_config.is_none() {
        ctx.event_queue
            .enqueue(SessionEvent::FramebufferSetResizing { enabled: true });
    }

    resize_window(ctx, out, usize::from(header.width), usize::from(header.height))?;

    Ok(())
}

pub fn on_set_desktop_size(
    action: SetDesktopSizeAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let SetDesktopSizeAction { width, height, flags } = action;

    // Early exit if the requested size is already set.
    if ctx.framebuffer.width() == usize::from(width) && ctx.framebuffer.height() == usize::from(height) {
        return Ok(());
    }

    if let Some(screen_config) = ctx.extensions.get::<ScreenConfig>() {
        // We preserve the flags from both `screen_config.flags` and `action.flags` using a bitwise inclusive OR operator.
        // `screen_config.flags` may contain unknown flags set by the server and we should not unset them unknowingly.
        // https://github.com/rfbproto/rfbproto/blob/513c651fff1b213188daa5069444145a63e71617/rfbproto.rst#L1912-L1916
        // > The client should make every effort to preserve the fields it does not wish to modify, including any unknown flags bits.
        let flags = screen_config.flags | flags;

        SetDesktopSize {
            width,
            height,
            screens: vec![Screen {
                id: screen_config.id,
                x_pos: 0,
                y_pos: 0,
                width,
                height,
                flags,
            }],
        }
        .encode_buf(out)?;

        debug!(width, height, "Requested a new desktop size");
    } else {
        // No ExtendedDesktopSize rectangle was received, meaning we can’t send
        // SetDesktopSize messages to the server either. Revert to the old resolution
        // instead.
        debug!("Cannot request a new desktop size before a ExtendedDesktopSize is received");
        ctx.event_queue.enqueue(SessionEvent::FramebufferResized {
            width: ctx.framebuffer.width(),
            height: ctx.framebuffer.height(),
        });
    }

    Ok(())
}

pub fn on_desktop_size(
    _: DesktopSize,
    ctx: &mut SessionCtx,
    header: RectangleHeader,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#774desktopsize-pseudo-encoding
    // > The pseudo-rectangle's x-position and y-position are ignored,
    // > and width and height indicate the new width and height of the framebuffer.
    resize_window(ctx, out, usize::from(header.width), usize::from(header.height))?;

    Ok(())
}

pub fn on_end_of_continuous_updates(
    _: EndOfContinuousUpdates,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    if !ctx.continuous_updates {
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7716continuousupdates-pseudo-encoding
        // > The server must send a EndOfContinuousUpdates message the first time it sees a SetEncodings
        // > message with the ContinuousUpdates pseudo-encoding, in order to inform the client that the extension is SUPPORTED.
        enable_continuous_updates(ctx, out)?;
    } else {
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#755endofcontinuousupdates
        // > EndOfContinuousUpdates indicates that the server has stopped sending continuous updates
        // > and is now only reacting to FramebufferUpdateRequest messages.
        ctx.continuous_updates = false;
        debug!("Disabled continuous updates");
    }

    Ok(())
}

fn enable_continuous_updates(ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#747enablecontinuousupdates
    // > If enable-flag is non-zero, then the server can start sending FramebufferUpdate messages
    // > as needed for the area specified by x-position, y-position, width, and height.

    EnableContinuousUpdates {
        enable_flag: true,
        x_position: 0,
        y_position: 0,
        width: cast_int!(ctx.framebuffer.width(), "EnableContinuousUpdates", "width")?,
        height: cast_int!(ctx.framebuffer.height(), "EnableContinuousUpdates", "height")?,
    }
    .encode_buf(out)?;

    ctx.continuous_updates = true;

    debug!("Enabled continuous updates");

    Ok(())
}

fn resize_window(ctx: &mut SessionCtx, out: &mut WriteBuf, width: usize, height: usize) -> SessionResult<()> {
    ctx.event_queue
        .enqueue(SessionEvent::FramebufferResized { width, height });

    // Reset framebuffer width and height when server sent a new width or height
    // because server may reject SetDesktopSize message and fallback to the old width and high.
    if ctx.framebuffer.width() != width || ctx.framebuffer.height() != height {
        // FIXME: use the framebuffer operation queue
        ctx.framebuffer
            .reset_with_color(width, height, ironvnc_graphics::COLOR_DARK);

        // Reenable continuous updates if it has been enabled
        if ctx.continuous_updates {
            enable_continuous_updates(ctx, out)?;
        }
    }

    Ok(())
}

pub struct FenceHandler;

impl MessageHandler for FenceHandler {
    fn interest(&self) -> u8 {
        Fence::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        Fence::find_frame_length(bytes)
    }

    fn handle(&mut self, _: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()> {
        let mut fence = Fence::decode(frame)?;
        // BLOCK_AFTER and BLOCK_BEFORE are automatically handled by the fact that
        // we process each incoming message synchronously.
        fence.flags &= FenceFlags::BLOCK_AFTER | FenceFlags::BLOCK_BEFORE;

        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#748clientfence
        // > Receiver should respond with a _Fence_  with the _Request_ bit cleared, as well as clearing
        // > any bits it does not understand. The remaining bits should remain set in the response.
        // > This allows the sender to determine which flags the receiver supports when new ones are defined in the future.
        fence.encode_buf(out)?;

        Ok(())
    }
}

fn on_copy_rect(ctx: &mut SessionCtx, header: RectangleHeader, payload: &[u8]) -> SessionResult<()> {
    let copy_rect = CopyRect::decode(payload)?;

    debug!(?copy_rect, ?header, "Got a CopyRect");

    let src = ctx.framebuffer.to_owned_sub_image(
        usize::from(copy_rect.src_x_position),
        usize::from(copy_rect.src_y_position),
        usize::from(header.width),
        usize::from(header.height),
    );

    ctx.framebuffer.fill_region_with_pixels(
        src.as_ref(),
        Region {
            left: usize::from(header.x_position),
            top: usize::from(header.y_position),
            width: usize::from(header.width),
            height: usize::from(header.height),
        },
    );

    ctx.event_queue.enqueue(SessionEvent::FramebufferUpdated {
        top: header.y_position,
        left: header.x_position,
        width: header.width,
        height: header.height,
    });

    Ok(())
}

pub fn on_desktop_name(ctx: &mut SessionCtx, _: RectangleHeader, payload: &[u8]) -> SessionResult<()> {
    // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7712desktopname-pseudo-encoding
    // > The pseudo-rectangle's x-position, y-position, width, and height must be zero.
    // > After the rectangle header, a string with the new name follows.
    let desktop_name = DesktopName::decode(payload)?;

    info!(
        old_name = ?ctx.server_name,
        new_name = ?desktop_name.name,
        "Desktop name was changed"
    );

    ctx.server_name = desktop_name.name.into_owned();

    Ok(())
}
