//! RFB extensions

use std::collections::BTreeMap;
use std::io::Read as _;

use anyhow::Context as _;
use flate2::read::ZlibDecoder;
use ironvnc::graphics;
use ironvnc::pdu::client::ClientCutText;
use ironvnc::pdu::clipboard::{ActionsFlags, ExtendedClipboard, FormatsFlags, VncClipboard};
use ironvnc::pdu::encoding::{EncodingId, RectangleHeader};
use ironvnc::pdu::screen::{ExtendedDesktopSize, ExtendedDesktopStatus, Screen, SetDesktopSize};
use ironvnc::pdu::write_buf::WriteBuf;
use ironvnc::pdu::{encoding, PduDecode as _, PduEncode as _};
use ironvnc::session::{make_action_handler, make_rectangle_handler, Session, SessionEvent, SessionResult};
use ironvnc_session::{SessionAction, SessionCtx};

pub fn rfbext_preset(session: &mut Session) {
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

    let raw_decoder = graphics::raw::RawDecoder::new(session.ctx.display.pixel_format);
    let zlib_decoder = graphics::zlib::ZlibDecoder::new(raw_decoder);
    session.register_rectangle_handler((EncodingId::ZLIB, zlib_decoder));

    session.register_action_handler(make_action_handler(on_set_desktop_size));
}

pub fn on_extended_clipboard(extended_clipboard: ExtendedClipboard<'_>, out: &mut WriteBuf) -> anyhow::Result<()> {
    match extended_clipboard {
        ExtendedClipboard::Capabilities { formats, actions } => {
            info!(supported_formats = ?formats, supported_actions = ?actions, "Got ExtendedClipboard Capabilities message");

            let response = ClientCutText {
                clipboard: VncClipboard::Extended(ExtendedClipboard::Capabilities {
                    // Since IronVNC doesn't support sending of clipboard data,
                    // respond with an empty list of supported formats.
                    formats: BTreeMap::new(),
                    actions: ActionsFlags::CAPS | ActionsFlags::NOTIFY | ActionsFlags::PEEK,
                }),
            };

            response.encode_buf(out)?;
        }
        ExtendedClipboard::Request { formats } => {
            info!(requested_formats = ?formats, "Got ExtendedClipboard Request message");
        }
        ExtendedClipboard::Peek => {
            info!("Got ExtendedClipboard Peek message");

            let response = ClientCutText {
                clipboard: VncClipboard::Extended(ExtendedClipboard::Notify {
                    // IronVNC doesn't support sending of clipboard data yet, hence empty flags.
                    formats: FormatsFlags::empty(),
                }),
            };

            response.encode_buf(out)?;
        }
        ExtendedClipboard::Notify { formats } => {
            info!(avaliable_formats = ?formats, "Got ExtendedClipboard Notify message");

            if formats.contains(FormatsFlags::TEXT) {
                let response = ClientCutText {
                    clipboard: VncClipboard::Extended(ExtendedClipboard::Request {
                        formats: FormatsFlags::TEXT,
                    }),
                };

                response.encode_buf(out)?;
            }
        }
        ExtendedClipboard::Provide { data, formats } => {
            let mut decompressor = ZlibDecoder::new(data.as_bytes());

            for format in formats {
                let mut size = [0u8; 4];
                decompressor
                    .read_exact(&mut size)
                    .context("failed to decompress size of compressed data")?;

                let size = usize::try_from(u32::from_be_bytes(size))?;
                let mut data = vec![0u8; size];

                decompressor
                    .read_exact(&mut data)
                    .context("failed to decompressed clipboard data")?;

                if format == FormatsFlags::TEXT {
                    let text = String::from_utf8_lossy(&data);
                    info!(%text, "Got ExtendedClipboard Provide message");
                } else {
                    info!(?format, ?data, "Got ExtendedClipboard Provide data");
                }
            }
        }
    }

    Ok(())
}

/// The screen configuration extracted from the SCREEN structure of the [ExtendedDesktopSize Pseudo-encoding][source]
///
/// [source]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding
pub struct ScreenConfig {
    pub id: u32,
    pub flags: u32,
}

pub fn on_extended_desktop_size(
    _: encoding::ExtendedDesktopSize,
    ctx: &mut SessionCtx,
    header: RectangleHeader,
    payload: &[u8],
) -> SessionResult<()> {
    // Note that we MUST NOT send a framebuffer update request message with incremental set to false
    // when receiving a ExtendedDesktopSize rectangle.
    //
    // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding
    // > A consequence of this is that a client must not respond to an ExtendedDesktopSize
    // > rectangle by sending a FramebufferUpdateRequest with incremental set to zero.
    // > Doing so would make the system go into an infinite loop.

    let extended_desktop_size = ExtendedDesktopSize::decode(payload)?;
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

    ctx.event_queue.enqueue(SessionEvent::FramebufferResized {
        width: header.width,
        height: header.height,
    });

    // Reset framebuffer width and height when server sent a new width or height
    // because server may reject SetDesktopSize message and fallback to the old width and high.
    if ctx.framebuffer.width() != header.width || ctx.framebuffer.height() != header.height {
        ctx.framebuffer
            .reset_with_color(header.width, header.height, ironvnc_graphics::Color::DARK);
    }

    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetDesktopSizeAction {
    pub width: u16,
    pub height: u16,
}

impl SessionAction for SetDesktopSizeAction {}

pub fn on_set_desktop_size(
    action: SetDesktopSizeAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let SetDesktopSizeAction { width, height } = action;

    // UI send spurious WindowResize events after `window.request_inner_size()`.
    // We detect and ignore those by checking if at least one of width or height changed.
    if ctx.framebuffer.width() == width && ctx.framebuffer.height() == height {
        return Ok(());
    }

    if let Some(screen_config) = ctx.extensions.get::<ScreenConfig>() {
        SetDesktopSize {
            width,
            height,
            screens: vec![Screen {
                id: screen_config.id,
                x_pos: 0,
                y_pos: 0,
                width,
                height,
                flags: screen_config.flags,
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
