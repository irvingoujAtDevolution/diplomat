use std::collections::HashMap;
use std::io;
use std::sync::Arc;

use anyhow::Context as _;
use imgref::ImgVec;
use ironard_pdu::{ArdAutoFrameUpdate, ArdDisplayInfo, ArdDisplayInfo2, EncodingSetArd, EncodingTypeArd};
use ironvnc::connector::client::GenericAuthIdentity;
use ironvnc::connector::decoder::{decoder, ImageEncoding};
use ironvnc::connector::security_handshake::TransportUpgradeType;
use ironvnc::graphics::raw::RawDecoder;
use ironvnc::graphics::{self, Color, Framebuffer, PixelsDecoder};
use ironvnc::pdu::client::{
    ClientPdu, FramebufferUpdateRequest, KeyEvent, MouseButtonMask, PointerEvent, SetEncodings,
};
use ironvnc::pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc::pdu::encoding::{self, EncodingSet, EncodingSetRfc6143, EncodingType, EncodingTypeRfc6143};
use ironvnc::pdu::handshake::ProtocolVersion;
use ironvnc::pdu::initialisation::ServerInit;
use ironvnc::pdu::server::{MandatoryServerMessage, MandatoryServerMessageContext};
use ironvnc::pdu::{Error, ErrorContext, PduDecode, PduDecodeWithContext, PduEncode, PduWithContext};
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

        info!("Start active session");

        let mut framed = Framed::new(transport);

        let decoders = match create_decoders(&connection_result.server_init, encodings.0.into_iter()) {
            Ok(decoders) => decoders,
            Err(err) => {
                error!(error = format!("{err:#}"), "Failed to create decoders");
                return;
            }
        };

        // Set supported encodings in order to avoid unwanted ones in the framebuffer updates
        let mut encodings = decoders
            .keys()
            .copied()
            .map(EncodingType::from)
            .collect::<Vec<EncodingType>>();

        if !disable_cursor {
            // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#cursor-pseudo-encoding
            // A client which requests the Cursor pseudo-encoding is declaring that it is capable of drawing a mouse cursor locally.
            // This can significantly improve perceived performance over slow links.
            encodings.push(EncodingType::CURSOR);
        }

        if let Err(err) = advertise_supported_encodings(&mut framed, encodings).await {
            error!("Failed to advertise supported encodings: {err}");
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

                        // This adds support for the SSLKEYLOGFILE env variable((https://wiki.wireshark.org/TLS#using-the-pre-master-secret)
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

    let mut framebuffer = Framebuffer::init(
        server_init.framebuffer_width,
        server_init.framebuffer_height,
        Color::DARK,
    );

    let message_context = MandatoryServerMessageContext {
        pixel_format: server_init.pixel_format,
    };

    // Send the initial framebuffer update request
    send_framebuffer_update_request(&mut framed, &framebuffer, false).await?;

    let mut pointer_button_mask = MouseButtonMask::empty();
    let mut pointer_x = 0;
    let mut pointer_y = 0;
    let mut wheel_delta_line_x_acc = 0.0;
    let mut wheel_delta_line_y_acc = 0.0;

    // TODO: Add proper auto frame update. Input events shouldn't be delayed by frame updates
    let mut auto_frame_update = false;
    'main_loop: loop {
        tokio::select! {
            frame = framed.read_frame(|src| <MandatoryServerMessage<'_, EncodingSetIron> as PduWithContext>::find_frame_length(&message_context, src)) => {
                let frame = frame.context("read frame")?;
                let frame = frame.context("end of stream")?;
                trace!(length = frame.len(), "Frame received");

                let message = MandatoryServerMessage::<EncodingSetIron>::decode_with_context(&message_context, &frame).context("decode frame")?;
                trace!(?message, "Received");

                let control_flow = handle_server_message(
                    &mut framed,
                    &mut framebuffer,
                    &mut decoders,
                    message,
                    frontend_handle,
                    &mut auto_frame_update,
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
                        // TODO(@CBenoit): support for dynamic resizing
                        trace!(width, height, "Resize event");
                    }
                    UiEvent::WindowClosed => {
                        break 'main_loop;
                    }
                    UiEvent::RedrawRequested => {
                        emit_whole_image_region(&framebuffer, frontend_handle);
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

                            // Scroll one line by pressing the "wheel scroll buttons"
                            send_message(&mut framed, &PointerEvent { button_mask: mask_with_wheel, x_position: pointer_x, y_position: pointer_y }).await?;

                            // Unpress the "wheel scroll buttons"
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

async fn advertise_supported_encodings<S>(
    framed: &mut Framed<S>,
    mut encodings: Vec<EncodingType>,
) -> anyhow::Result<()>
where
    S: Unpin + tokio::io::AsyncWrite,
{
    // If we have MVS encoding type, we have to send that we support DISPLAY_INFO_ID and DISPLAY_INFO_ID2 as well
    // to get MVS Partial updates
    if encodings.contains(&EncodingType::MVS) {
        encodings.extend_from_slice(&[EncodingType::DISPLAY_INFO_ID, EncodingType::DISPLAY_INFO_ID2]);
    }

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
            server_init.pixel_format.clone(),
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
        .or_insert(Box::new(RawDecoder::new(server_init.pixel_format.clone())));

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
    framed: &mut Framed<ErasedReadWrite>,
    framebuffer: &mut Framebuffer,
    decoders: &mut HashMap<ImageEncoding, Box<dyn PixelsDecoder>>,
    message: MandatoryServerMessage<'_, EncodingSetIron>,
    frontend_handle: &FrontendHandle,
    auto_frame_update: &mut bool,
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
                    encoding,
                } = rectangle;

                let encoding_type = EncodingSetIron::raw_encoding_type(encoding.encoding_type);

                trace!(
                    ?encoding_type,
                    width,
                    height,
                    x_position,
                    y_position,
                    "Processing rectangle"
                );

                match encoding_type {
                    EncodingType::RAW | EncodingType::ZLIB | EncodingType::MVS => {
                        let image_encoding = ImageEncoding::try_from(encoding_type)
                            .context("Failed to convert ImageEncoding from EncodingType")?;

                        let mut rectangle =
                            graphics::Rectangle::init(x_position, y_position, width, height, Color::DARK);

                        let decoder = decoders.get_mut(&image_encoding).ok_or_else(|| {
                            anyhow::Error::new(io::Error::new(
                                io::ErrorKind::InvalidInput,
                                format!("Got unexpected encoding type: {:?}", encoding.encoding_type),
                            ))
                        })?;

                        decoder.decode(&encoding.encoding_data, framebuffer, &mut rectangle)?;
                        framebuffer.apply(&rectangle)?;

                        // NOTE: ARD and its MVS encoding may produce "empty" rectangles (Quantization, etc)
                        // TODO/INVESTIGATE: make sure this is normal behavior (we may be losing updates)
                        if rectangle.width() != 0 && rectangle.height() != 0 {
                            // TODO(@CBenoit): change ironvnc-graphics API to use `imgref` and `rgb` crates directly
                            let img: Vec<ARGB8> = framebuffer
                                .buffer()
                                .chunks_exact(usize::from(framebuffer.width()))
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
                    EncodingType::DISPLAY_INFO_ID => {
                        let mut data = ReadCursor::new(encoding.encoding_data.as_bytes());
                        let display_info = ArdDisplayInfo::decode_cursor(&mut data)?;
                        info!(?display_info);
                    }
                    EncodingType::DISPLAY_INFO_ID2 => {
                        let mut data = ReadCursor::new(encoding.encoding_data.as_bytes());
                        let display_info2 = ArdDisplayInfo2::decode_cursor(&mut data)?;
                        info!(?display_info2);

                        // we have to send ArdAutoFrameUpdate after receiving DISPLAY_INFO_ID2 to get MVS Partial tile updates
                        let ard_auto_frame_update = ArdAutoFrameUpdate {
                            enabled: true,
                            interval: 0,
                            x_pos: 0,
                            y_pos: 0,
                            width: framebuffer.width(),
                            height: framebuffer.height(),
                        };

                        *auto_frame_update = true;

                        send_message(framed, &ard_auto_frame_update)
                            .await
                            .context("failed to send ArdAutoFrameUpdate")?;
                    }
                    EncodingType::CURSOR => {
                        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#cursor-pseudo-encoding
                        // The server sets the cursor shape by sending a pseudo-rectangle with the Cursor pseudo-encoding
                        // as part of an update.
                        trace!("Got {} bytes of Cursor Pseudo-encoding", encoding.encoding_data.len());
                    }
                    other => warn!("Can't parse unknown encoding type: {other:?}"),
                }
            }

            let result = frontend_handle.emit_framebuffer_update(image_regions);

            if let Err(error) = result {
                debug!(%error, "Couldn’t emit image region update");
                return Ok(ControlFlow::Stop);
            }
            if !*auto_frame_update {
                // Ask for the next framebuffer update
                send_framebuffer_update_request(framed, framebuffer, true).await?;
            }
        }
        MandatoryServerMessage::Bell(_) => debug!("Chime! Got a Bell message from the server"),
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

// TODO: create a macro for easier `EncodingSet`s combining
// TODO: Refactor `EncodingSetIron` when we come up with better design for composing encodings
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodingTypeIron {
    Rfc6143Encoding(EncodingTypeRfc6143),
    ArdEncoding(EncodingTypeArd),
}

impl TryFrom<EncodingType> for EncodingTypeIron {
    type Error = Error;

    fn try_from(value: EncodingType) -> Result<Self, Self::Error> {
        match (EncodingTypeRfc6143::try_from(value), EncodingTypeArd::try_from(value)) {
            (Ok(vnc), Ok(_)) => Ok(EncodingTypeIron::Rfc6143Encoding(vnc)), // should never happen
            (Ok(vnc), Err(_)) => Ok(EncodingTypeIron::Rfc6143Encoding(vnc)),
            (Err(_), Ok(ard)) => Ok(EncodingTypeIron::ArdEncoding(ard)),
            (Err(_), Err(_)) => Err(Error::Other {
                context: ErrorContext::new("Encoding type is not supported")
                    .with_reason(format!("{value} encoding type is not supported")),
            }),
        }
    }
}

impl From<EncodingTypeIron> for EncodingType {
    fn from(value: EncodingTypeIron) -> Self {
        match value {
            EncodingTypeIron::Rfc6143Encoding(vnc) => vnc.into(),
            EncodingTypeIron::ArdEncoding(ard) => ard.into(),
        }
    }
}

#[derive(Debug)]
struct EncodingSetIron;

impl EncodingSet for EncodingSetIron {
    type Type = EncodingTypeIron;

    fn write_data(encoding_type: EncodingTypeIron, data: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match encoding_type {
            EncodingTypeIron::Rfc6143Encoding(vnc) => EncodingSetRfc6143::write_data(vnc, data, dst),
            EncodingTypeIron::ArdEncoding(ard) => EncodingSetArd::write_data(ard, data, dst),
        }
    }

    fn read_data<'r>(
        encoding_type: EncodingTypeIron,
        context: &encoding::Context<'_>,
        src: &mut ReadCursor<'r>,
    ) -> Result<&'r [u8], Error> {
        match encoding_type {
            EncodingTypeIron::Rfc6143Encoding(vnc) => EncodingSetRfc6143::read_data(vnc, context, src),
            EncodingTypeIron::ArdEncoding(ard) => EncodingSetArd::read_data(ard, context, src),
        }
    }

    fn find_data_length(
        encoding_type: EncodingTypeIron,
        context: &encoding::Context<'_>,
        src: &mut ReadCursor<'_>,
    ) -> Result<usize, Error> {
        match encoding_type {
            EncodingTypeIron::Rfc6143Encoding(vnc) => EncodingSetRfc6143::find_data_length(vnc, context, src),
            EncodingTypeIron::ArdEncoding(ard) => EncodingSetArd::find_data_length(ard, context, src),
        }
    }

    fn tag_length(encoding_type: Self::Type) -> usize {
        match encoding_type {
            EncodingTypeIron::Rfc6143Encoding(vnc) => EncodingSetRfc6143::tag_length(vnc),
            EncodingTypeIron::ArdEncoding(ard) => EncodingSetArd::tag_length(ard),
        }
    }

    fn raw_encoding_type(encoding_type: Self::Type) -> EncodingType {
        match encoding_type {
            EncodingTypeIron::Rfc6143Encoding(vnc) => EncodingSetRfc6143::raw_encoding_type(vnc),
            EncodingTypeIron::ArdEncoding(ard) => EncodingSetArd::raw_encoding_type(ard),
        }
    }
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
