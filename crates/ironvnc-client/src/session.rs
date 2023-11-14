use std::collections::HashMap;
use std::io;
use std::sync::Arc;

use anyhow::Context as _;
use imgref::ImgVec;
use ironard_pdu::{ArdAutoFrameUpdate, ArdCursorImageAlpha, ArdDisplayInfo, ArdDisplayInfo2};
use ironvnc::connector::client::GenericAuthIdentity;
use ironvnc::connector::decoder::{decoder, ImageEncoding};
use ironvnc::connector::security_handshake::TransportUpgradeType;
use ironvnc::graphics::raw::RawDecoder;
use ironvnc::graphics::{self, Color, Framebuffer, PixelsDecoder};
use ironvnc::pdu::client::{
    ClientPdu, FramebufferUpdateRequest, KeyEvent, MouseButtonMask, PointerEvent, SetEncodings,
};
use ironvnc::pdu::cursor::ReadCursor;
use ironvnc::pdu::encoding::{self, CursorImage, EncodingId, EncodingType as _};
use ironvnc::pdu::handshake::ProtocolVersion;
use ironvnc::pdu::initialisation::ServerInit;
use ironvnc::pdu::pixel_format::PixelFormat;
use ironvnc::pdu::screen::{ExtendedDesktopSize, ExtendedDesktopStatus, Screen, SetDesktopSize};
use ironvnc::pdu::server::{MandatoryServerMessage, MandatoryServerMessageContext};
use ironvnc::pdu::{PduDecode, PduDecodeWithContext, PduEncode, PduWithContext};
use ironvnc_async::connector::{ConnectionResult, ConnectionState};
use ironvnc_async::framed::Framed;
use ironvnc_async::transport::{ErasedReadWrite, Ra2Stream};
use ironvnc_softbuffer::{FrontendHandle, ImageRegion, InputEvent, MouseButton, UiEvent};
use smallvec::SmallVec;
use tap::prelude::*;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_rustls::rustls::ServerName;

use crate::cli::Encodings;

pub struct VncUiEventHandler {
    tx: mpsc::UnboundedSender<UiEvent>,
}

impl ironvnc_softbuffer::UiEventHandler for VncUiEventHandler {
    fn on_event(&mut self, event: UiEvent) {
        let _ = self.tx.send(event);
    }

    fn is_closed(&self) -> bool {
        self.tx.is_closed()
    }
}

impl From<VncUiEventHandler> for ironvnc_softbuffer::UiEventCallback {
    fn from(value: VncUiEventHandler) -> Self {
        Self::new(value)
    }
}

pub struct VncSession {
    input_event_tx: mpsc::UnboundedSender<UiEvent>,
    input_event_rx: mpsc::UnboundedReceiver<UiEvent>,
    host: String,
    port: u16,
    auth_identity: GenericAuthIdentity,
    encodings: Encodings,
    disable_cursor: bool,
}

impl VncSession {
    pub fn init(
        host: String,
        port: u16,
        auth_identity: GenericAuthIdentity,
        encodings: Encodings,
        disable_cursor: bool,
    ) -> Self {
        let (input_event_tx, input_event_rx) = mpsc::unbounded_channel();

        Self {
            input_event_tx,
            input_event_rx,
            host,
            port,
            auth_identity,
            encodings,
            disable_cursor,
        }
    }

    pub fn ui_event_handler(&self) -> VncUiEventHandler {
        VncUiEventHandler {
            tx: self.input_event_tx.clone(),
        }
    }

    pub async fn start(self, frontend_handle: FrontendHandle) {
        let Self {
            input_event_tx: _,
            input_event_rx,
            host,
            port,
            auth_identity,
            encodings,
            disable_cursor,
        } = self;

        info!(%host, %port, allowed_encodings = %encodings, "Connecting to server...");

        let connect_result = connect(host, port, auth_identity).await.context("connect");

        let (connection_result, transport) = match connect_result {
            Ok(value) => value,
            Err(error) => {
                let _ = frontend_handle.emit_connection_failure(error);
                return;
            }
        };

        info!(
            server_name = %String::from_utf8_lossy(connection_result.server_init.name.as_bytes()),
            security_type = %connection_result.security,
            version = %connection_result.version,
            "Connected"
        );

        if let Err(error) = frontend_handle.emit_connected(
            connection_result.server_init.framebuffer_width,
            connection_result.server_init.framebuffer_height,
        ) {
            debug!(%error, "Failed to send the `Connected` event");
            return;
        }

        if let Err(error) = frontend_handle.emit_window_resizable(false) {
            error!(%error, "Couldn't emit `Resizable` event");
            return;
        }

        info!("Start active session");

        let mut framed = Framed::new(transport);

        let decoders = match create_decoders(&connection_result.server_init, encodings.0.into_iter()) {
            Ok(decoders) => decoders,
            Err(err) => {
                error!(error = format!("{err:#}"), "Failed to create decoders");
                return;
            }
        };

        // Set supported encodings in order to avoid unwanted ones in the framebuffer updates.
        let mut encodings = decoders.keys().copied().map(EncodingId::from).collect::<Vec<_>>();

        if !disable_cursor {
            // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#cursor-pseudo-encoding
            // > A client which requests the Cursor pseudo-encoding is declaring that it is capable of drawing a mouse cursor locally.
            // > This can significantly improve perceived performance over slow links.
            encodings.push(EncodingId::CURSOR);
        }

        if let Err(err) = advertise_supported_encodings(&mut framed, encodings).await {
            error!(error = format!("{err:#}"), "Failed to advertise supported encodings");
            return;
        }

        let session_result = active_session(framed, &frontend_handle, input_event_rx, connection_result, decoders)
            .await
            .context("active stage");

        let _ = frontend_handle.emit_terminated(session_result);
    }
}

async fn connect(
    host: String,
    port: u16,
    auth_identity: GenericAuthIdentity,
) -> anyhow::Result<(ConnectionResult, ErasedReadWrite)> {
    let mut transport = TcpStream::connect((host.clone(), port))
        .await
        .context("couldn't connect to host using TCP")?
        .pipe(Box::new) as ErasedReadWrite;
    let mut connector = ironvnc::connector::client::ClientConnector::from_auth_identity(auth_identity);

    trace!("TCP connection established");

    let result = loop {
        let connection_state = ironvnc_async::connector::connect(&mut transport, &mut connector)
            .await
            .context("VNC connection sequence failed")?;

        match connection_state {
            ConnectionState::Connected(result) => break result,
            ConnectionState::TransportUpgrade => {
                let upgrade_type = connector
                    .transport_upgrade_type()
                    .expect("If state is TransportUpgrade, we has to have transport upgrade type set");

                let new_transport = match upgrade_type {
                    TransportUpgradeType::TLS => {
                        let mut config = tokio_rustls::rustls::client::ClientConfig::builder()
                            .with_safe_defaults()
                            .with_custom_certificate_verifier(Arc::new(danger::NoCertificateVerification))
                            .with_no_client_auth();

                        // https://wiki.wireshark.org/TLS#using-the-pre-master-secret
                        // This adds support for the SSLKEYLOGFILE env variable.
                        config.key_log = Arc::new(tokio_rustls::rustls::KeyLogFile::new());

                        let server_name = ServerName::try_from(host.as_str()).context("invalid subject name")?;

                        tokio_rustls::TlsConnector::from(Arc::new(config))
                            .connect(server_name, transport)
                            .await
                            .context("TLS handshake failed")?
                            .pipe(Box::new) as ErasedReadWrite
                    }
                    TransportUpgradeType::RA2(ref mut context) => {
                        let context = context
                            .take()
                            .context("RA2 context is missed. Can't do transport upgrade")?;

                        Box::new(Ra2Stream::new(transport, context)) as ErasedReadWrite
                    }
                };

                debug!(?upgrade_type, "Upgraded transport");
                connector.mark_transport_as_upgraded();

                transport = new_transport;
            }
        };
    };

    Ok((result, transport))
}

/// The screen configuration extracted from the SCREEN structure of the [ExtendedDesktopSize Pseudo-encoding][source]
///
/// [source]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding
struct ScreenData {
    id: u32,
    flags: u32,
}

struct SessionContext {
    current_screen: Option<ScreenData>,
    auto_frame_update: bool,
    pixel_format: PixelFormat,
    framebuffer: Framebuffer,
}

#[instrument("session", skip_all)]
async fn active_session(
    mut framed: Framed<ErasedReadWrite>,
    frontend_handle: &FrontendHandle,
    mut input_event_rx: mpsc::UnboundedReceiver<UiEvent>,
    result: ConnectionResult,
    mut decoders: HashMap<ImageEncoding, Box<dyn PixelsDecoder>>,
) -> anyhow::Result<()> {
    let ConnectionResult {
        server_init, version, ..
    } = result;

    let rfb_impl = make_rfb_impl(version);

    let framebuffer = Framebuffer::init(
        server_init.framebuffer_width,
        server_init.framebuffer_height,
        Color::DARK,
    );

    let message_context = MandatoryServerMessageContext {
        pixel_format: server_init.pixel_format,
    };

    // Send the initial framebuffer update request with incremental set to false.
    send_framebuffer_update_request(&mut framed, &framebuffer, false).await?;

    // After this, if using ExtendedDesktopSize pseudo-encoding, we expect an ExtendedDesktopSize rectangle:
    // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding
    // > The server must send an ExtendedDesktopSize rectangle in response to a FramebufferUpdateRequest
    // > with incremental set to zero, assuming the client has requested the ExtendedDesktopSize
    // > pseudo-encoding using the SetEncodings message. This requirement is needed so that the client
    // > has a reliable way of fetching the initial screen configuration,
    // > and to determine if the server supports the SetDesktopSize message.

    let mut pointer_button_mask = MouseButtonMask::empty();
    let mut pointer_x = 0;
    let mut pointer_y = 0;
    let mut wheel_delta_line_x_acc = 0.0;
    let mut wheel_delta_line_y_acc = 0.0;

    let mut session_context = SessionContext {
        current_screen: None,
        auto_frame_update: false, // TODO: Add proper auto frame update. Input events shouldn't be delayed by frame updates
        pixel_format: server_init.pixel_format,
        framebuffer,
    };

    'main_loop: loop {
        tokio::select! {
            frame = framed.read_frame(|src| <MandatoryServerMessage<'_, IronEncoding> as PduWithContext>::find_frame_length(src, &message_context)) => {
                let frame = frame.context("read frame")?;
                let frame = frame.context("end of stream")?;
                trace!(length = frame.len(), "Frame received");

                let message = MandatoryServerMessage::<IronEncoding>::decode_with_context(&frame, &message_context).context("decode frame")?;
                trace!(?message, "Received");

                let control_flow = handle_server_message(
                    &mut session_context,
                    &mut framed,
                    &mut decoders,
                    message,
                    frontend_handle,
                )
                .await?;

                match control_flow {
                    ControlFlow::Continue => {}
                    ControlFlow::Stop => break 'main_loop,
                }
            }
            input_event = input_event_rx.recv() => {
                let input_event = input_event.context("GUI is stopped")?;

                match input_event {
                    UiEvent::WindowResize { width, height } => {
                        // UI send spurious WindowResize events after `window.request_inner_size()`.
                        // We detect and ignore those by checking if at least one of width or height changed.
                        if session_context.framebuffer.width() == width && session_context.framebuffer.height() == height {
                            continue
                        }

                        if let Some(current_screen) = session_context.current_screen.as_ref() {
                            let set_desktop_size = SetDesktopSize {
                                width,
                                height,
                                screens: vec![
                                    Screen {
                                        id: current_screen.id,
                                        x_pos: 0,
                                        y_pos: 0,
                                        width,
                                        height,
                                        flags: current_screen.flags,
                                    }
                                ]
                            };

                            send_message(&mut framed, &set_desktop_size).await?;

                            debug!(width, height, "Requested new desktop size");
                        } else {
                            // No ExtendedDesktopSize rectangle was received, meaning we can’t send
                            // SetDesktopSize messages to the server either. Revert to the old resolution
                            // instead.

                            warn!("Cannot request remote machine new desktop size as server haven't sent information about its desktop");
                            if let Err(error) = frontend_handle.emit_resolution_change(u32::from(session_context.framebuffer.width()), u32::from(session_context.framebuffer.height())) {
                                debug!(%error, "Failed to send the `Resizable` event");
                            }
                        }
                    }
                    UiEvent::WindowClosed => {
                        break 'main_loop;
                    }
                    UiEvent::RedrawRequested => {
                        emit_whole_image_region(&session_context.framebuffer, frontend_handle);
                    }
                    UiEvent::Input(InputEvent::Key { is_down, key }) => {
                        trace!(is_down, %key, "Key event");
                        let message = KeyEvent { down_flag: is_down, key: key.as_u32() };
                        send_message(&mut framed, &message).await?;
                    }
                    UiEvent::Input(InputEvent::PointerMoved { x, y }) => {
                        trace!(x, y, "Pointer moved");
                        pointer_x = x;
                        pointer_y = y;
                        let message = PointerEvent { button_mask: pointer_button_mask, x_position: x, y_position: y };
                        send_message(&mut framed, &message).await?;
                    }
                    UiEvent::Input(InputEvent::MouseButton { is_down, button }) => {
                        trace!(is_down, "Mouse button");

                        let Some(mask) = rfb_impl.button_to_mask(button) else {
                            continue
                        };

                        pointer_button_mask.set(mask, is_down);

                        let message = PointerEvent { button_mask: pointer_button_mask, x_position: pointer_x, y_position: pointer_y };
                        send_message(&mut framed, &message).await?;
                    }
                    UiEvent::Input(InputEvent::MouseWheel { delta_line_x, delta_line_y }) => {
                        trace!(delta_line_x, wheel_delta_line_x_acc, delta_line_y, wheel_delta_line_y_acc);

                        // NOTE(@CBenoit): is there some sort of server scale factor to take into account? Only for ARD?

                        wheel_delta_line_x_acc += delta_line_x;
                        wheel_delta_line_y_acc += delta_line_y;

                        while wheel_delta_line_x_acc.abs() > 0.99 || wheel_delta_line_y_acc.abs() > 0.99 {
                            let mut mask_with_wheel = pointer_button_mask;

                            if wheel_delta_line_x_acc > 0.99 {
                                mask_with_wheel.insert(MouseButtonMask::WHEEL_RIGHT);
                                wheel_delta_line_x_acc -= 1.0;
                            } else if wheel_delta_line_x_acc < -0.99 {
                                mask_with_wheel.insert(MouseButtonMask::WHEEL_LEFT);
                                wheel_delta_line_x_acc += 1.0;
                            }

                            if wheel_delta_line_y_acc > 0.99 {
                                mask_with_wheel.insert(MouseButtonMask::WHEEL_UP);
                                wheel_delta_line_y_acc -= 1.0;
                            } else if wheel_delta_line_y_acc < -0.99 {
                                mask_with_wheel.insert(MouseButtonMask::WHEEL_DOWN);
                                wheel_delta_line_y_acc += 1.0;
                            }

                            // Scroll one line by pressing the "wheel scroll buttons".
                            send_message(&mut framed, &PointerEvent { button_mask: mask_with_wheel, x_position: pointer_x, y_position: pointer_y }).await?;

                            // Unpress the "wheel scroll buttons".
                            send_message(&mut framed, &PointerEvent { button_mask: pointer_button_mask, x_position: pointer_x, y_position: pointer_y }).await?;
                        }
                    }
                    UiEvent::Input(InputEvent::ClientCutText(())) => {
                        // TODO(@CBenoit): support for ClientCutText
                    }
                }
            }
        }
    }

    Ok(())
}

async fn advertise_supported_encodings<S>(framed: &mut Framed<S>, mut encodings: Vec<EncodingId>) -> anyhow::Result<()>
where
    S: Unpin + tokio::io::AsyncWrite,
{
    if encodings.contains(&EncodingId::ARD_MVS) {
        // If we have MVS encoding type, we have to send that we support DISPLAY_INFO_ID and DISPLAY_INFO_ID2 as well
        // to get MVS Partial updates.
        encodings.extend_from_slice(&[EncodingId::ARD_DISPLAY_INFO_ID, EncodingId::ARD_DISPLAY_INFO_ID_2]);

        encodings.extend_from_slice(&[EncodingId::ARD_CURSOR_IMAGE_ALPHA, EncodingId::ARD_CURSOR_POSITION])
    }

    // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding
    // > A client which requests the ExtendedDesktopSize pseudo-encoding is declaring that
    // > it is capable of coping with a change in the framebuffer width, height, and/or screen configuration.
    //
    // With EXTENDED_DESKTOP_SIZE we can get notifications from the server about remote screen layout
    // changes and adjusts client's windows size respectively.
    encodings.push(EncodingId::EXTENDED_DESKTOP_SIZE);

    let message = SetEncodings { encodings };
    send_message(framed, &message).await?;

    Ok(())
}

fn create_decoders(
    server_init: &ServerInit,
    encodings: impl Iterator<Item = ImageEncoding>,
) -> anyhow::Result<HashMap<ImageEncoding, Box<dyn PixelsDecoder>>> {
    let (size, _) = encodings.size_hint();
    let mut decoders: HashMap<ImageEncoding, Box<dyn PixelsDecoder>> = HashMap::with_capacity(size);

    for encoding_type in encodings {
        let decoder = decoder(
            encoding_type,
            server_init.pixel_format,
            usize::from(server_init.framebuffer_width),
            usize::from(server_init.framebuffer_height),
        )
        .context("failed to create a decoder")?;

        let _ = decoders.insert(encoding_type, decoder);
    }

    //= https://www.rfc-editor.org/rfc/rfc6143#section-7.7.1
    //= type=implication
    //# All RFB clients must be able
    //# to handle pixel data in this raw encoding, and RFB servers should
    //# only produce raw encoding unless the client specifically asks for
    //# some other encoding type.
    decoders
        .entry(ImageEncoding::Raw)
        .or_insert(Box::new(RawDecoder::new(server_init.pixel_format)));

    Ok(decoders)
}

async fn send_framebuffer_update_request<S>(
    framed: &mut Framed<S>,
    framebuffer: &Framebuffer,
    incremental: bool,
) -> anyhow::Result<()>
where
    S: Unpin + tokio::io::AsyncWrite,
{
    let message = FramebufferUpdateRequest {
        incremental,
        x_position: 0,
        y_position: 0,
        width: framebuffer.width(),
        height: framebuffer.height(),
    };

    send_message(framed, &message).await?;

    Ok(())
}

#[must_use]
enum ControlFlow {
    Continue,
    Stop,
}

async fn handle_server_message(
    session_context: &mut SessionContext,
    framed: &mut Framed<ErasedReadWrite>,
    decoders: &mut HashMap<ImageEncoding, Box<dyn PixelsDecoder>>,
    message: MandatoryServerMessage<'_, IronEncoding>,
    frontend_handle: &FrontendHandle,
) -> anyhow::Result<ControlFlow> {
    use rgb::alt::ARGB8;

    match message {
        MandatoryServerMessage::FramebufferUpdate(framebuffer_update) => {
            let mut image_regions = SmallVec::with_capacity(framebuffer_update.rectangles.len());

            for rectangle in framebuffer_update.rectangles {
                let encoding::Rectangle {
                    x_position,
                    y_position,
                    width,
                    height,
                    encoding_type,
                    encoding_data,
                } = rectangle;

                let encoding_id = encoding_type.encoding_id();

                trace!(
                    %encoding_id,
                    is_pseudo = encoding_type.is_pseudo(),
                    width,
                    height,
                    x_position,
                    y_position,
                    "Processing rectangle"
                );

                match encoding_type {
                    IronEncoding::Raw | IronEncoding::Zlib | IronEncoding::ArdMvs => {
                        let image_encoding = ImageEncoding::try_from(encoding_id)
                            .with_context(|| format!("unsupported encoding {encoding_id}"))?;

                        let mut rectangle =
                            graphics::Rectangle::init(x_position, y_position, width, height, Color::DARK);

                        let decoder = decoders.get_mut(&image_encoding).ok_or_else(|| {
                            anyhow::Error::new(io::Error::new(
                                io::ErrorKind::InvalidInput,
                                format!("Got unexpected encoding type: {encoding_id}"),
                            ))
                        })?;

                        decoder.decode(&encoding_data, &session_context.framebuffer, &mut rectangle)?;
                        session_context.framebuffer.apply(&rectangle)?;

                        // NOTE: ARD and its MVS encoding may produce "empty" rectangles (Quantization, etc)
                        // TODO/INVESTIGATE: make sure this is normal behavior (we may be losing updates)
                        if rectangle.width() != 0 && rectangle.height() != 0 {
                            // TODO(@CBenoit): change ironvnc-graphics API to use `imgref` and `rgb` crates directly
                            let img: Vec<ARGB8> = session_context
                                .framebuffer
                                .buffer()
                                .chunks_exact(usize::from(session_context.framebuffer.width()))
                                .skip(usize::from(rectangle.y_position()))
                                .take(usize::from(rectangle.height()))
                                .flat_map(|row| {
                                    row.iter()
                                        .skip(usize::from(rectangle.x_position()))
                                        .take(usize::from(rectangle.width()))
                                        .map(|color| ARGB8 {
                                            a: 0,
                                            r: color.red.try_into().unwrap(),
                                            g: color.green.try_into().unwrap(),
                                            b: color.blue.try_into().unwrap(),
                                        })
                                })
                                .collect();

                            let img = ImgVec::new(img, usize::from(rectangle.width()), usize::from(rectangle.height()));

                            image_regions.push(ImageRegion {
                                img,
                                top: rectangle.y_position(),
                                left: rectangle.x_position(),
                            });
                        }
                    }
                    IronEncoding::Cursor => {
                        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#cursor-pseudo-encoding
                        // > The server sets the cursor shape by sending a pseudo-rectangle with the Cursor pseudo-encoding
                        // > as part of an update.
                        let mut data = ReadCursor::new(&encoding_data);
                        match CursorImage::decode(&mut data, &session_context.pixel_format, width, height) {
                            Ok(cursor_image) => {
                                // TODO(@CBenoit): actually render the cursor
                                // See: https://github.com/Devolutions/IronVNC/issues/118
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
                    }
                    IronEncoding::ArdCursorImageAlpha => {
                        let cursor_image_alpha_id = ArdCursorImageAlpha::decode(encoding_data.as_bytes())?;
                        debug!(cursor_id = ?cursor_image_alpha_id.cursor_id, "Received ArdCursorImageAlpha");
                    }
                    IronEncoding::ArdCursorPosition => {
                        debug!(?x_position, ?y_position, "Received ArdCursorPosition");
                    }
                    IronEncoding::ArdDisplayInfoId => {
                        let mut data = ReadCursor::new(&encoding_data);
                        let display_info = ArdDisplayInfo::decode_cursor(&mut data)?;
                        info!(?display_info);
                    }
                    IronEncoding::ArdDisplayInfoId2 => {
                        let mut data = ReadCursor::new(&encoding_data);
                        let display_info2 = ArdDisplayInfo2::decode_cursor(&mut data)?;
                        info!(?display_info2);

                        // We have to send ArdAutoFrameUpdate after receiving DISPLAY_INFO_ID2 to get MVS Partial tile updates.
                        let ard_auto_frame_update = ArdAutoFrameUpdate {
                            enabled: true,
                            interval: 0,
                            x_pos: 0,
                            y_pos: 0,
                            width: session_context.framebuffer.width(),
                            height: session_context.framebuffer.height(),
                        };

                        session_context.auto_frame_update = true;

                        send_message(framed, &ard_auto_frame_update)
                            .await
                            .context("failed to send ArdAutoFrameUpdate")?;
                    }
                    IronEncoding::ExtendedDesktopSize => {
                        // Note that we MUST NOT send a framebuffer update request message with incremental set to false
                        // when receiving a ExtendedDesktopSize rectangle.
                        //
                        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#extendeddesktopsize-pseudo-encoding
                        // > A consequence of this is that a client must not respond to an ExtendedDesktopSize
                        // > rectangle by sending a FramebufferUpdateRequest with incremental set to zero.
                        // > Doing so would make the system go into an infinite loop.

                        let extended_desktop_size = ExtendedDesktopSize::decode(encoding_data.as_bytes())?;
                        let status = ExtendedDesktopStatus::try_from(y_position)?;
                        let reason = match x_position {
                            0 => String::from("The screen layout was changed via non-RFB means on the server"),
                            1 => String::from("The client requested a change of the screen layout"),
                            2 => String::from("Another client requested a change of the screen layout"),
                            _ => format!("Unknown ExtendedDesktopSize reason: {x_position}"),
                        };

                        debug!(?extended_desktop_size, %status, reason, "Received ExtendedDesktopSize");

                        if session_context.current_screen.is_none() {
                            if let Err(error) = frontend_handle.emit_window_resizable(true) {
                                error!(%error, "Couldn't emit `Resizable` event");
                                continue;
                            }
                        }

                        // We assume that the first element is always the primary screen.
                        let screen = extended_desktop_size
                            .screens
                            .first()
                            .context("ExtendedDesktopSize message with no active screens")?;

                        session_context.current_screen = Some(ScreenData {
                            id: screen.id,
                            flags: screen.flags,
                        });

                        if let Err(error) = frontend_handle.emit_resolution_change(u32::from(width), u32::from(height))
                        {
                            error!(%error, "Couldn't emit `ResolutionChange` event");
                            continue;
                        }

                        // Reset framebuffer width and height when server sent a new width or height
                        // because server may reject SetDesktopSize message and fallback to the old width and high.
                        if session_context.framebuffer.width() != width
                            || session_context.framebuffer.height() != height
                        {
                            session_context.framebuffer.reset_with_color(width, height, Color::DARK);
                        }
                    }
                }
            }

            let result = frontend_handle.emit_framebuffer_update(image_regions);

            if let Err(error) = result {
                debug!(%error, "Couldn’t emit image region update");
                return Ok(ControlFlow::Stop);
            }

            if !session_context.auto_frame_update {
                // Ask for the next framebuffer update.
                send_framebuffer_update_request(framed, &session_context.framebuffer, true).await?;
            }
        }
        MandatoryServerMessage::Bell(_) => debug!("Chime! Got a Bell message from the server"),
        MandatoryServerMessage::ServerCutText(server_cut_text) => {
            let text = String::from_utf8_lossy(server_cut_text.text().as_bytes());
            info!(?text, "Got clipboard data");
        }
        _ => warn!(?message, "Not yet supported"),
    };

    Ok(ControlFlow::Continue)
}

fn emit_whole_image_region(framebuffer: &Framebuffer, frontend_handle: &FrontendHandle) {
    use rgb::alt::ARGB8;

    let img: Vec<ARGB8> = framebuffer
        .buffer()
        .chunks_exact(usize::from(framebuffer.width()))
        .flat_map(|row| {
            row.iter().map(|color| ARGB8 {
                a: 0,
                r: color.red.try_into().unwrap(),
                g: color.green.try_into().unwrap(),
                b: color.blue.try_into().unwrap(),
            })
        })
        .collect();

    let img = ImgVec::new(img, usize::from(framebuffer.width()), usize::from(framebuffer.height()));

    let image_region = ImageRegion { img, top: 0, left: 0 };

    let result = frontend_handle.emit_single_image_region_update(image_region);

    if let Err(error) = result {
        debug!(%error, "Couldn’t emit image region update");
    }
}

async fn send_message<T, S>(framed: &mut Framed<S>, message: &T) -> io::Result<()>
where
    S: Unpin + tokio::io::AsyncWrite,
    T: PduEncode + ClientPdu + core::fmt::Debug,
{
    let message_len = message.frame_length();
    let mut buf = vec![0; message_len];

    let written = message.encode(&mut buf)?;

    framed.write_all(&buf[0..written]).await?;

    trace!(?message, "Sent");

    Ok(())
}

// TODO(@CBenoit): move to ironvnc-session

// -- Special cases for various RFB implementations -- //

fn make_rfb_impl(version: ProtocolVersion) -> Box<dyn RfbImpl> {
    match version {
        ProtocolVersion::V3_3 => Box::new(Rfb33Impl),
        ProtocolVersion::V3_7 => Box::new(Rfb37Impl),
        ProtocolVersion::V3_8 => Box::new(Rfb38Impl),
        ProtocolVersion::V_ARD => Box::new(ArdImpl),
        ProtocolVersion::V_REALVNC => Box::new(RealVncImpl),
        _ => Box::new(Rfb38Impl),
    }
}

trait RfbImpl {
    fn button_to_mask(&self, button: MouseButton) -> Option<MouseButtonMask> {
        match button {
            MouseButton::Left => Some(MouseButtonMask::LEFT),
            MouseButton::Middle => Some(MouseButtonMask::MIDDLE),
            MouseButton::Right => Some(MouseButtonMask::RIGHT),
            MouseButton::X1 | MouseButton::X2 => None,
        }
    }
}

struct Rfb33Impl;

impl RfbImpl for Rfb33Impl {}

struct Rfb37Impl;

impl RfbImpl for Rfb37Impl {}

struct Rfb38Impl;

impl RfbImpl for Rfb38Impl {}

struct RealVncImpl;

impl RfbImpl for RealVncImpl {}

struct ArdImpl;

impl RfbImpl for ArdImpl {
    fn button_to_mask(&self, button: MouseButton) -> Option<MouseButtonMask> {
        match button {
            MouseButton::Left => Some(MouseButtonMask::ARD_LEFT),
            MouseButton::Middle => Some(MouseButtonMask::ARD_MIDDLE),
            MouseButton::Right => Some(MouseButtonMask::ARD_RIGHT),
            MouseButton::X1 | MouseButton::X2 => None,
        }
    }
}

mod danger {
    use std::time::SystemTime;

    use tokio_rustls::rustls::client::ServerCertVerified;
    use tokio_rustls::rustls::{Certificate, Error, ServerName};

    pub(super) struct NoCertificateVerification;

    impl tokio_rustls::rustls::client::ServerCertVerifier for NoCertificateVerification {
        fn verify_server_cert(
            &self,
            _end_entity: &Certificate,
            _intermediates: &[Certificate],
            _server_name: &ServerName,
            _scts: &mut dyn Iterator<Item = &[u8]>,
            _ocsp_response: &[u8],
            _now: SystemTime,
        ) -> Result<ServerCertVerified, Error> {
            Ok(ServerCertVerified::assertion())
        }
    }
}

use encodings::IronEncoding;

mod encodings {
    use ironard_pdu::{ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfoId, ArdDisplayInfoId2, ArdMvs};
    use ironvnc::pdu::define_encoding_set;
    use ironvnc::pdu::encoding::{Cursor, Raw, Zlib};
    use ironvnc::pdu::screen::ExtendedDesktopSize;

    define_encoding_set! {
        pub enum IronEncoding {
            Raw,
            Zlib,
            Cursor,
            ExtendedDesktopSize,
            ArdMvs,
            ArdDisplayInfoId,
            ArdDisplayInfoId2,
            ArdCursorImageAlpha,
            ArdCursorPosition,
        }
    }
}
