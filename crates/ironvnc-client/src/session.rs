use std::sync::Arc;

use anyhow::Context as _;
use imgref::ImgVec;
use ironvnc::connector::client::GenericAuthIdentity;
use ironvnc::connector::security_handshake::TransportUpgradeType;
use ironvnc::graphics::Framebuffer;
use ironvnc::pdu::encoding::EncodingId;
use ironvnc::pdu::handshake::ProtocolVersion;
use ironvnc::pdu::write_buf::WriteBuf;
use ironvnc_async::connector::{ConnectionResult, ConnectionState};
use ironvnc_async::framed::Framed;
use ironvnc_async::transport::{ErasedReadWrite, Ra2Stream};
use ironvnc_session::{MustPoll, ReadyToProcess, Session, SessionEvent};
use ironvnc_softbuffer::{FrontendHandle, ImageRegion, InputEvent, UiEvent};
use smallvec::SmallVec;
use tap::prelude::*;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_rustls::rustls::ServerName;

use crate::ard::ArdPreset;
use crate::rfbext::{rfbext_preset, SetDesktopSizeAction};
use crate::rfc6143::{
    rfc6143_preset, CutTextAction, KeyAction, MouseButtonAction, MouseWheelAction, MovePointerAction,
};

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
    disable_cursor: bool,
    disable_mvs: bool,
    disable_zlib: bool,
    ard_display_id: Option<u32>,
}

impl VncSession {
    pub fn init(
        host: String,
        port: u16,
        auth_identity: GenericAuthIdentity,
        // TODO(@CBenoit): add a configuration struct to reduce the number of parameters.
        disable_cursor: bool,
        disable_mvs: bool,
        disable_zlib: bool,
        ard_display_id: Option<u32>,
    ) -> Self {
        let (input_event_tx, input_event_rx) = mpsc::unbounded_channel();

        Self {
            input_event_tx,
            input_event_rx,
            host,
            port,
            auth_identity,
            disable_cursor,
            disable_mvs,
            disable_zlib,
            ard_display_id,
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
            disable_cursor,
            disable_mvs,
            disable_zlib,
            ard_display_id,
        } = self;

        info!(%host, %port, "Connecting to server...");

        let connect_result = connect(host, port, auth_identity).await.context("connect");

        let (connection_result, transport) = match connect_result {
            Ok(value) => value,
            Err(error) => {
                frontend_handle.emit_connection_failure(error);
                return;
            }
        };

        info!(
            server_name = %String::from_utf8_lossy(connection_result.server_init.name.as_bytes()),
            security_type = %connection_result.security,
            version = %connection_result.version,
            "Connected"
        );

        frontend_handle.emit_connected(
            connection_result.server_init.framebuffer_width,
            connection_result.server_init.framebuffer_height,
        );

        frontend_handle.emit_window_resizable(false);

        info!("Start active session");

        let mut framed = Framed::new(transport);

        let run_session = || async {
            let (session, ready_to_process) = ignite_session(
                &mut framed,
                &frontend_handle,
                connection_result,
                disable_cursor,
                disable_mvs,
                disable_zlib,
                ard_display_id,
            )
            .await
            .context("ignite session")?;

            active_session(framed, &frontend_handle, input_event_rx, session, ready_to_process)
                .await
                .context("active session")?;

            Ok(())
        };

        let session_result = run_session().await;

        frontend_handle.emit_terminated(session_result);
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
            ConnectionState::TransportUpgrade(upgrade_type) => {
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

async fn ignite_session(
    framed: &mut Framed<ErasedReadWrite>,
    frontend_handle: &FrontendHandle,
    connection_result: ConnectionResult,
    // TODO(@CBenoit): add a configuration struct to reduce the number of parameters.
    disable_cursor: bool,
    disable_mvs: bool,
    disable_zlib: bool,
    ard_display_id: Option<u32>,
) -> anyhow::Result<(Session, ReadyToProcess)> {
    let ConnectionResult {
        version, server_init, ..
    } = connection_result;

    let mut builder = ironvnc_session::Session::builder(server_init)
        .with_encoding_set(crate::encodings::IronEncodingSet)
        .with_preset(rfc6143_preset)
        .with_preset(rfbext_preset)
        .with_encoding_filter(move |id| match id {
            EncodingId::ZLIB => !disable_zlib,
            EncodingId::CURSOR => !disable_cursor,
            EncodingId::ARD_MVS => !disable_mvs && version == ProtocolVersion::V_ARD,

            EncodingId::ARD_CURSOR_POSITION
            | EncodingId::ARD_DISPLAY_INFO_ID
            | EncodingId::ARD_CURSOR_IMAGE_ALPHA
            | EncodingId::ARD_DISPLAY_INFO_ID_2 => version == ProtocolVersion::V_ARD,

            _ => true,
        });

    if version == ProtocolVersion::V_ARD {
        builder.add_preset(ArdPreset {
            display_id: ard_display_id,
        });
    }

    let (mut session, must_poll) = builder.build();

    let mut out = WriteBuf::new();

    // Initial handling of any session event which may be enqueued during session initialization.
    let flow = poll_session_events(&mut session, frontend_handle, &[], &mut out, must_poll)
        .context("handle initial session events")?;

    // Send all the payload produced by events.
    framed.write_all(out.filled()).await?;

    let SessionFlow::Continue(ready_to_process) = flow else {
        anyhow::bail!("session terminated right away");
    };

    Ok((session, ready_to_process))
}

#[instrument("session", skip_all)]
async fn active_session(
    mut framed: Framed<ErasedReadWrite>,
    frontend_handle: &FrontendHandle,
    mut input_event_rx: mpsc::UnboundedReceiver<UiEvent>,
    mut session: Session,
    mut ready_to_process: ReadyToProcess,
) -> anyhow::Result<()> {
    let mut out = WriteBuf::new();

    'main_loop: loop {
        // Reset "filled" cursor prior to re-using the buffer.
        out.clear();

        let (frame, must_poll) = 'io_loop: loop {
            tokio::select! {
                // FIXME(#190): we stop reading the input event when a frame length is found.
                // It’s possible to fix that by using `read` instead of `read_frame`, and continue the 'io_loop.
                // Alternative: run `read_frame` in another task and use message passing to retrieve
                // the `Bytes`. Problem: needs some refactoring to work around the fact that we can’t easily share
                // `Session` between tasks without using a Mutex (benchmark requested).
                result = framed.read_frame(|src| {
                    // FIXME(#188): make the closure return something like Result<Option<usize>, Error>
                    match session.find_frame_length(src, &ready_to_process) {
                        Ok(Some(length)) => Ok(length),
                        Ok(None) => Err(ironvnc::pdu::Error::NotEnoughBytes {
                            name: "not an error",
                            received: 0,
                            expected: 1,
                        }),
                        Err(e) => Err(e),
                    }
                }) => {
                    let frame = result.context("read frame")?.context("end of stream")?;
                    trace!(length = frame.len(), "Frame received");

                    let must_poll = session.process_frame(&frame, &mut out, ready_to_process).context("process frame")?;

                    break 'io_loop (frame, must_poll);
                }
                input_event = input_event_rx.recv() => {
                    let input_event = input_event.context("GUI is stopped")?;

                    let must_poll = match input_event {
                        UiEvent::WindowResize { width, height } => {
                            session
                                .process_action(SetDesktopSizeAction { width, height }, &mut out, ready_to_process)
                                .context("process clipboard action")?
                        }
                        UiEvent::WindowClosed => {
                            break 'main_loop;
                        }
                        UiEvent::RedrawRequested => {
                            emit_whole_image_region(&session.ctx.framebuffer, frontend_handle);
                            continue 'io_loop;
                        }
                        UiEvent::Input(InputEvent::Key { is_down, key }) => {
                            session
                                .process_action(KeyAction { is_down, key }, &mut out, ready_to_process)
                                .context("process clipboard action")?
                        }
                        UiEvent::Input(InputEvent::PointerMoved { x, y }) => {
                            session
                                .process_action(MovePointerAction { x, y }, &mut out, ready_to_process)
                                .context("process clipboard action")?
                        }
                        UiEvent::Input(InputEvent::MouseButton { is_down, button }) => {
                            session
                                .process_action(MouseButtonAction { is_down, button }, &mut out, ready_to_process)
                                .context("process clipboard action")?
                        }
                        UiEvent::Input(InputEvent::MouseWheel { delta_line_x, delta_line_y }) => {
                            session
                                .process_action(MouseWheelAction { delta_line_x, delta_line_y }, &mut out, ready_to_process)
                                .context("process clipboard action")?
                        }
                        UiEvent::Input(InputEvent::ClientCutText(())) => {
                            session
                                .process_action(CutTextAction { text: String::new() }, &mut out, ready_to_process)
                                .context("process clipboard action")?
                        }
                    };

                    break 'io_loop (bytes::Bytes::new(), must_poll);
                }
            }
        };

        // Initial handling of any session event part enqueued during initialization.
        let flow = poll_session_events(&mut session, frontend_handle, &frame, &mut out, must_poll)
            .context("handle session events")?;

        // Send all the payload produced by the session handlers.
        framed.write_all(out.filled()).await?;

        match flow {
            SessionFlow::Continue(token) => ready_to_process = token,
            SessionFlow::Terminate => break 'main_loop,
        }

        if frontend_handle.is_closed() {
            debug!("The frontend is closed, stopping VNC session immediately...");
            break 'main_loop;
        }
    }

    // Flush any leftover output bytes.
    framed.write_all(out.filled()).await?;

    Ok(())
}

#[must_use]
enum SessionFlow {
    Continue(ReadyToProcess),
    Terminate,
}

fn poll_session_events(
    session: &mut Session,
    frontend_handle: &FrontendHandle,
    frame: &[u8],
    out: &mut WriteBuf,
    must_poll: MustPoll,
) -> anyhow::Result<SessionFlow> {
    let mut terminate = false;
    let mut image_regions = None;

    while let Some(event) = session.pop_event(&must_poll) {
        match event {
            SessionEvent::FramebufferSetResizing { enabled } => {
                frontend_handle.emit_window_resizable(enabled);
            }
            SessionEvent::FramebufferResized { width, height } => {
                frontend_handle.emit_resolution_change(width, height);
            }
            SessionEvent::FramebufferUpdated {
                top,
                left,
                width,
                height,
            } => {
                use rgb::alt::ARGB8;

                // ARD and its MVS encoding may produce "empty" rectangles (Quantization, etc).
                // TODO(#192): investigate and make sure this is normal behavior.
                if width != 0 && height != 0 {
                    // TODO(#107): use `imgref` and `rgb` crates in `ironvnc-graphics` directly
                    let img: Vec<ARGB8> = session
                        .ctx
                        .framebuffer
                        .buffer()
                        .chunks_exact(usize::from(session.ctx.framebuffer.width()))
                        .skip(usize::from(top))
                        .take(usize::from(height))
                        .flat_map(|row| {
                            row.iter()
                                .skip(usize::from(left))
                                .take(usize::from(width))
                                .map(|color| ARGB8 {
                                    a: 0,
                                    r: color.red.try_into().unwrap(),
                                    g: color.green.try_into().unwrap(),
                                    b: color.blue.try_into().unwrap(),
                                })
                        })
                        .collect();

                    let img = ImgVec::new(img, usize::from(width), usize::from(height));

                    image_regions
                        .get_or_insert(SmallVec::new())
                        .push(ImageRegion { img, top, left });
                }
            }
            SessionEvent::PointerIconRestored => {
                frontend_handle.emit_pointer_default();
            }
            SessionEvent::PointerHidden => {
                frontend_handle.emit_pointer_hidden();
            }
            SessionEvent::PointerIconChanged { data_span } => {
                let cursor_data = &frame[data_span];
                // TODO(#118): client-side cursor rendering
                let _ = cursor_data;
            }
            SessionEvent::PointerMoved { x, y } => {
                frontend_handle.emit_pointer_position(x as f64, y as f64);
            }
            SessionEvent::Clipboard { data_span, .. } => {
                let clipboard_data = &frame[data_span];
                // TODO(#98): support for clipboard
                let _ = clipboard_data;
            }
            SessionEvent::Callback(callback) => {
                callback(session, out).context("callback failure")?;
            }
            SessionEvent::Custom(_) => {}
            SessionEvent::Terminate => terminate = true,
        }
    }

    // Send the accumulated updates.
    if let Some(image_regions) = image_regions {
        frontend_handle.emit_framebuffer_update(image_regions);
    }

    if terminate {
        Ok(SessionFlow::Terminate)
    } else {
        Ok(SessionFlow::Continue(session.poll_end(must_poll)))
    }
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

    frontend_handle.emit_single_image_region_update(image_region);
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
