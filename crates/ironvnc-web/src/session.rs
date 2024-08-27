#![allow(dead_code)] // FIXME: Warnings because of stubbed functions and codepaths
#![allow(unused_variables)] // FIXME: Warnings because of stubbed functions and codepaths

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::Arc;

use anyhow::{anyhow, bail, Context as _};
use futures_rustls::pki_types::ServerName;
use futures_util::io::{ReadHalf, WriteHalf};
use futures_util::{select, FutureExt as _};
use gloo_net::websocket;
use gloo_net::websocket::futures::WebSocket;
use ironvnc::ard_impl::{ArdAutoPasteboardAction, ArdPreset};
use ironvnc::connector::{AuthenticatedData, ClientConnector, GenericAuthIdentity};
use ironvnc::core::{EncodingId, Secret, SecurityType, WriteBuf};
use ironvnc::graphics::{Framebuffer, ImgRegion, Region};
use ironvnc::input::Keysym;
use ironvnc::realvnc_impl::Ra2Context;
use ironvnc::rfbext_impl::{CutTextActionExtended, RfbextPreset};
use ironvnc::rfc6143_impl::{
    rfc6143_preset, CutTextAction, KeyAction, MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction,
};
use ironvnc::rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc::session::{MustPoll, ReadyToProcess, SessionEvent, SetDesktopSizeAction};
use ironvnc::vmware_impl::VmrcPreset;
use ironvnc_async::codec::Ra2Codec;
use ironvnc_async::connector::{ConnectionResult, ConnectionState};
use ironvnc_clipboard_types::Clipboard;
use ironvnc_futures::{ErasedReadWrite, FuturesRa2Stream, LocalFuturesFramed};
use rand_core::OsRng;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlCanvasElement;

use crate::canvas::Canvas;
use crate::clipboard::{ClipboardTransaction, JsClipboardCallbacks, VncWebClipboard};
use crate::cursor::{encode_cursor, CursorStyle, JsSetCursorStyleCallback};
use crate::error::{IronRdpError, IronRdpErrorKind};
use crate::input::{InputEvent, InputTransaction};
use crate::security_selector::WebSecuritySelector;
use crate::DesktopSize;

#[wasm_bindgen]
#[derive(Clone, Default)]
pub struct SessionBuilder(Rc<RefCell<SessionBuilderInner>>);

#[derive(Default)]
struct SessionBuilderInner {
    username: Option<String>,
    destination: Option<String>,
    password: Option<String>,
    proxy_address: Option<String>,
    auth_token: Option<String>,
    requested_desktop_size: Option<DesktopSize>,
    render_canvas: Option<HtmlCanvasElement>,
    set_cursor_style_callback: Option<js_sys::Function>,
    set_cursor_style_callback_context: Option<JsValue>,
    remote_clipboard_changed_callback: Option<js_sys::Function>,
    remote_received_format_list_callback: Option<js_sys::Function>,
    force_clipboard_update_callback: Option<js_sys::Function>,
}

#[wasm_bindgen]
impl SessionBuilder {
    pub fn new() -> SessionBuilder {
        Self(Rc::new(RefCell::new(SessionBuilderInner::default())))
    }

    /// Required
    pub fn username(&self, username: String) -> SessionBuilder {
        self.0.borrow_mut().username = Some(username);
        self.clone()
    }

    /// Required
    pub fn destination(&self, destination: String) -> SessionBuilder {
        debug!("Currently, destination is ignored by IronVNC");
        self.0.borrow_mut().destination = Some(destination);
        self.clone()
    }

    /// Optional
    pub fn server_domain(&self, server_domain: String) -> SessionBuilder {
        warn!("server_domain is ignored by IronVNC");
        self.clone()
    }

    /// Required
    pub fn password(&self, password: String) -> SessionBuilder {
        self.0.borrow_mut().password = Some(password);
        self.clone()
    }

    /// Required
    pub fn proxy_address(&self, address: String) -> SessionBuilder {
        self.0.borrow_mut().proxy_address = Some(address);
        self.clone()
    }

    /// Required
    pub fn auth_token(&self, token: String) -> SessionBuilder {
        self.0.borrow_mut().auth_token = Some(token);
        self.clone()
    }

    /// Optional
    pub fn pcb(&self, _: String) -> SessionBuilder {
        warn!("pcb is ignored by IronVNC");
        self.clone()
    }

    /// Optional
    pub fn kdc_proxy_url(&self, kdc_proxy_url: Option<String>) -> SessionBuilder {
        warn!("kdc_proxy_url is ignored by IronVNC");
        self.clone()
    }

    /// Optional
    pub fn desktop_size(&self, desktop_size: DesktopSize) -> SessionBuilder {
        self.0.borrow_mut().requested_desktop_size = Some(desktop_size);
        self.clone()
    }

    /// Required
    pub fn render_canvas(&self, canvas: HtmlCanvasElement) -> SessionBuilder {
        self.0.borrow_mut().render_canvas = Some(canvas);
        self.clone()
    }

    /// Optional
    ///
    /// # Callback signature:
    /// ```typescript
    /// function callback(
    ///     cursor_kind: string,
    ///     cursor_data: string | undefined,
    ///     hotspot_x: number | undefined,
    ///     hotspot_y: number | undefined
    /// ): void
    /// ```
    ///
    /// # Cursor kinds:
    /// - `default` (default system cursor); other arguments are `UNDEFINED`
    /// - `none` (hide cursor); other arguments are `UNDEFINED`
    /// - `url` (custom cursor data URL); `cursor_data` contains the data URL with Base64-encoded
    ///   cursor bitmap; `hotspot_x` and `hotspot_y` are set to the cursor hotspot coordinates.
    pub fn set_cursor_style_callback(&self, callback: js_sys::Function) -> SessionBuilder {
        warn!("set_cursor_style_callback is ignored by IronVNC");
        self.0.borrow_mut().set_cursor_style_callback = Some(callback);
        self.clone()
    }

    /// Optional
    pub fn set_cursor_style_callback_context(&self, context: JsValue) -> SessionBuilder {
        warn!("set_cursor_style_callback_context is ignored by IronVNC");
        self.0.borrow_mut().set_cursor_style_callback_context = Some(context);
        self.clone()
    }

    /// Optional
    pub fn remote_clipboard_changed_callback(&self, callback: js_sys::Function) -> SessionBuilder {
        warn!("remote_clipboard_changed_callback is ignored by IronVNC");
        self.0.borrow_mut().remote_clipboard_changed_callback = Some(callback);
        self.clone()
    }

    /// Optional
    pub fn remote_received_format_list_callback(&self, callback: js_sys::Function) -> SessionBuilder {
        warn!("remote_received_format_list_callback is ignored by IronVNC");
        self.0.borrow_mut().remote_received_format_list_callback = Some(callback);
        self.clone()
    }

    /// Optional
    pub fn force_clipboard_update_callback(&self, callback: js_sys::Function) -> SessionBuilder {
        warn!("force_clipboard_update_callback is ignored by IronVNC");
        self.0.borrow_mut().force_clipboard_update_callback = Some(callback);
        self.clone()
    }

    pub async fn connect(&self) -> Result<Session, IronRdpError> {
        let ctx = ConnectCtx::from_builder_inner(&self.0.borrow())?;

        info!("Connect to VNC host");

        let auth_identity = GenericAuthIdentity::new(ctx.username, ctx.password, Some(Box::<OsRng>::default()));
        let (input_event_tx, input_event_rx) = async_channel::bounded(10);

        let url = format!("{}?token={}", ctx.proxy_address, ctx.auth_token.as_ref());
        let ws = WebSocket::open(&url).context("Couldn’t open WebSocket")?;

        // NOTE: Ideally, when the WebSocket can’t be opened, the above call should fail with details on why is that
        // (e.g., the proxy hostname could not be resolved, proxy service is not running), but errors are neved
        // bubbled up in practice, so instead we poll the WebSocket state until we know its connected (i.e., the
        // WebSocket handshake is a success and user data can be exchanged).
        loop {
            match ws.state() {
                websocket::State::Closing | websocket::State::Closed => {
                    return Err(IronRdpError::from(anyhow::anyhow!(
                        "Failed to connect to {} (WebSocket is `{:?}`)",
                        ctx.proxy_address,
                        ws.state()
                    ))
                    .with_kind(IronRdpErrorKind::ProxyConnect));
                }
                websocket::State::Connecting => {
                    trace!(ctx.proxy_address, "WebSocket is connecting to proxy...");
                    gloo_timers::future::sleep(core::time::Duration::from_millis(50)).await;
                }
                websocket::State::Open => {
                    debug!(ctx.proxy_address, "WebSocket connected to proxy with success");
                    break;
                }
            }
        }

        let (connection_result, stream) = connect(ws, ctx.destination, auth_identity).await?;

        info!(
            server_name = %String::from_utf8_lossy(connection_result.server_init.name.as_bytes()),
            security_type = %connection_result.security,
            version = %connection_result.version,
            "Connected"
        );

        let (stream_reader, stream_writer) = futures_util::AsyncReadExt::split(stream);
        let (writer_tx, writer_rx) = async_channel::bounded(10);
        spawn_local(writer_task(writer_rx, stream_writer));

        let clipboard_backend = VncWebClipboard::new(ctx.clipboard_callbacks, input_event_tx.clone());

        return Ok(Session {
            desktop_size: DesktopSize {
                width: connection_result.server_init.framebuffer_width,
                height: connection_result.server_init.framebuffer_height,
            },
            writer_tx,
            input_event_tx,
            render_canvas: ctx.render_canvas,
            pressed_keys: RefCell::new(BTreeSet::new()),
            run_ctx: RefCell::new(Some(RunCtx {
                input_event_rx,
                connection_result,
                stream_reader,
                requested_desktop_size: ctx.requested_desktop_size,
                clipboard_backend,
                set_cursor_style_callback: ctx.set_cursor_style_callback,
            })),
        });

        // Local helper.
        struct ConnectCtx {
            destination: String,
            proxy_address: String,
            auth_token: Secret<String>,
            username: Option<String>,
            password: Option<Secret<String>>,
            requested_desktop_size: Option<DesktopSize>,
            render_canvas: HtmlCanvasElement,
            clipboard_callbacks: JsClipboardCallbacks,
            set_cursor_style_callback: JsSetCursorStyleCallback,
        }

        impl ConnectCtx {
            fn from_builder_inner(inner: &SessionBuilderInner) -> anyhow::Result<Self> {
                let clipboard_callbacks = JsClipboardCallbacks {
                    on_remote_clipboard_changed: inner
                        .remote_clipboard_changed_callback
                        .clone()
                        .context("remote_clipboard_changed_callback missing")?,
                    on_force_clipboard_update: inner
                        .force_clipboard_update_callback
                        .clone()
                        .context("force_clipboard_update_callback missing")?,
                    on_remote_received_format_list: inner.remote_received_format_list_callback.clone(),
                };

                let set_cursor_style_callback = JsSetCursorStyleCallback {
                    set_cursor_style_callback: inner
                        .set_cursor_style_callback
                        .clone()
                        .context("set_cursor_style_callback missing")?,
                    set_cursor_style_callback_context: inner
                        .set_cursor_style_callback_context
                        .clone()
                        .context("set_cursor_style_callback_context missing")?,
                };

                let ctx = Self {
                    destination: inner.destination.clone().context("destination missing")?,
                    proxy_address: inner.proxy_address.clone().context("proxy_address missing")?,
                    auth_token: inner
                        .auth_token
                        .clone()
                        .map(Secret::new)
                        .context("auth_token missing")?,
                    username: inner.username.clone(),
                    password: inner.password.clone().map(Secret::new),
                    requested_desktop_size: inner.requested_desktop_size,
                    render_canvas: inner.render_canvas.clone().context("render_canvas missing")?,
                    clipboard_callbacks,
                    set_cursor_style_callback,
                };

                Ok(ctx)
            }
        }
    }
}

#[derive(Debug)]
pub(crate) enum UiEvent {
    WindowResize { width: u16, height: u16 },
    LocalClipboardChanged(ClipboardTransaction),
    SendClipboardPdu(Clipboard),
    Input(InputEvent),
    Shutdown,
}

#[wasm_bindgen]
pub struct SessionTerminationInfo;

#[wasm_bindgen]
impl SessionTerminationInfo {
    pub fn reason(&self) -> String {
        "session is terminated".to_owned()
    }
}

#[wasm_bindgen]
pub struct Session {
    desktop_size: DesktopSize,
    writer_tx: async_channel::Sender<Vec<u8>>,
    input_event_tx: async_channel::Sender<UiEvent>,
    render_canvas: HtmlCanvasElement,
    pressed_keys: RefCell<BTreeSet<Keysym>>,

    // Consumed when `run` is called.
    run_ctx: RefCell<Option<RunCtx>>,
}

struct RunCtx {
    input_event_rx: async_channel::Receiver<UiEvent>,
    connection_result: ConnectionResult,
    stream_reader: ReadHalf<ErasedReadWrite>,
    requested_desktop_size: Option<DesktopSize>,
    clipboard_backend: VncWebClipboard,
    set_cursor_style_callback: JsSetCursorStyleCallback,
}

#[wasm_bindgen]
impl Session {
    pub async fn run(&self) -> Result<SessionTerminationInfo, IronRdpError> {
        let RunCtx {
            input_event_rx,
            connection_result,
            stream_reader,
            requested_desktop_size,
            mut clipboard_backend,
            set_cursor_style_callback,
        } = self
            .run_ctx
            .borrow_mut()
            .take()
            .context("VNC session can be started only once")?;

        let framed = LocalFuturesFramed::new(stream_reader);

        debug!("Initialize canvas");

        let mut canvas = Canvas::new(
            self.render_canvas.clone(),
            u32::from(connection_result.server_init.framebuffer_width),
            u32::from(connection_result.server_init.framebuffer_height),
        )
        .context("canvas initialization")?;

        debug!("Canvas initialized");

        info!("Ignite session");

        let (session, ready_to_process) = ignite_session(
            &self.writer_tx,
            connection_result,
            &mut canvas,
            requested_desktop_size,
            &mut clipboard_backend,
            &set_cursor_style_callback,
        )
        .await
        .context("ignite session")?;

        info!("Start active session");

        active_session(
            framed,
            canvas,
            &self.writer_tx,
            input_event_rx,
            session,
            ready_to_process,
            1.0,
            clipboard_backend,
            set_cursor_style_callback,
        )
        .await
        .context("active session")?;

        info!("VNC session terminated");

        Ok(SessionTerminationInfo)
    }

    pub fn desktop_size(&self) -> DesktopSize {
        self.desktop_size
    }

    pub fn apply_inputs(&self, transaction: InputTransaction) -> Result<(), IronRdpError> {
        for input in transaction.0 {
            if let InputEvent::Key { is_down, key } = &input {
                if *is_down {
                    self.pressed_keys.borrow_mut().insert(*key);
                } else {
                    self.pressed_keys.borrow_mut().remove(key);
                }
            }

            self.input_event_tx
                .try_send(UiEvent::Input(input))
                .context("input events channel is full")?;
        }

        Ok(())
    }

    pub fn release_all_inputs(&self) -> Result<(), IronRdpError> {
        let mut pressed_keys = self.pressed_keys.borrow_mut();

        for key in pressed_keys.iter().copied() {
            self.input_event_tx
                .try_send(UiEvent::Input(InputEvent::Key { is_down: false, key }))
                .context("input events channel is full")?;
        }

        pressed_keys.clear();

        Ok(())
    }

    pub fn synchronize_lock_keys(
        &self,
        _scroll_lock: bool,
        _num_lock: bool,
        _caps_lock: bool,
        _kana_lock: bool,
    ) -> Result<(), IronRdpError> {
        warn!("synchronize_lock_keys not yet implemented");
        Ok(())
    }

    pub fn shutdown(&self) -> Result<(), IronRdpError> {
        self.input_event_tx
            .try_send(UiEvent::Shutdown)
            .context("input events channel is full")?;

        Ok(())
    }

    pub async fn on_clipboard_paste(&self, content: ClipboardTransaction) -> Result<(), IronRdpError> {
        self.input_event_tx
            .try_send(UiEvent::LocalClipboardChanged(content))
            .context("input events channel is full")?;

        Ok(())
    }

    pub fn supports_unicode_keyboard_shortcuts(&self) -> bool {
        true
    }
}

async fn writer_task(rx: async_channel::Receiver<Vec<u8>>, stream_writer: WriteHalf<ErasedReadWrite>) {
    debug!("writer task started");

    let _ = inner(rx, stream_writer)
        .await
        .inspect(|_| debug!("writer task ended gracefully"))
        .inspect_err(|e| error!("writer task ended unexpectedly: {e:#}"));

    return;

    async fn inner(
        rx: async_channel::Receiver<Vec<u8>>,
        mut stream_writer: WriteHalf<ErasedReadWrite>,
    ) -> anyhow::Result<()> {
        use futures_util::AsyncWriteExt as _;

        while let Ok(frame) = rx.recv().await {
            stream_writer.write_all(&frame).await.context("couldn’t write frame")?;
            stream_writer.flush().await.context("couldn’t flush")?;
        }

        stream_writer.close().await.context("failed to close stream")?;

        Ok(())
    }
}

async fn connect(
    ws: WebSocket,
    destination: String,
    auth_identity: GenericAuthIdentity,
) -> Result<(ConnectionResult, ErasedReadWrite), IronRdpError> {
    let mut framed = LocalFuturesFramed::new(ws);

    trace!("TCP connection established");

    let mut connector = ClientConnector::new(auth_identity, Box::new(WebSecuritySelector));

    let connection_state = ironvnc_async::connector::connect(&mut framed, &mut connector)
        .await
        .context("VNC connection sequence failed")
        .map_err(apply_error_kind)?;

    let mut upgraded = match connection_state {
        ConnectionState::Connected(result) => {
            // No security upgrade required at the stream level, early exit.

            let erased = Box::new(framed.into_inner_no_leftover()) as ErasedReadWrite;
            return Ok((result, erased));
        }
        ConnectionState::TransportUpgrade(upgrade_type) => {
            let stream = framed.into_inner_no_leftover();

            let upgraded = match upgrade_type.security_type() {
                SecurityType::VENCRYPT => {
                    // TODO(@CBenoit): VNC clean path

                    let config = futures_rustls::rustls::client::ClientConfig::builder()
                        .dangerous()
                        .with_custom_certificate_verifier(Arc::new(danger::NoCertificateVerification))
                        .with_no_client_auth();

                    let server_name = ServerName::try_from(destination).context("invalid subject name")?;

                    let tls_stream = futures_rustls::TlsConnector::from(Arc::new(config))
                        .connect(server_name, stream)
                        .await
                        .context("TLS handshake failed")?;

                    LocalFuturesFramed::new(Box::new(tls_stream) as ErasedReadWrite)
                }
                SecurityType::RSA_AES => {
                    let context = upgrade_type
                        .context()
                        .take()
                        .context("RA2 context is missed. Can't do transport upgrade")?;

                    let Ok(context) = context.into_any().downcast::<Ra2Context>() else {
                        return Err(anyhow!("failed to downcast to Ra2Context").into());
                    };

                    let ra2_stream = FuturesRa2Stream::new(stream, Ra2Codec::new(context));

                    LocalFuturesFramed::new(Box::new(ra2_stream) as ErasedReadWrite)
                }
                other => return Err(anyhow!("transport upgrade is not implemented for {other} security type").into()),
            };

            debug!(?upgrade_type, "Upgraded transport");
            connector.mark_transport_as_upgraded();

            upgraded
        }
    };

    let connection_state = ironvnc_async::connector::connect(&mut upgraded, &mut connector)
        .await
        .context("VNC connection sequence failed")?;

    match connection_state {
        ConnectionState::Connected(result) => return Ok((result, upgraded.into_inner_no_leftover())),
        ConnectionState::TransportUpgrade(_) => {
            return Err(anyhow!("double security upgrade attempted (this is a bug?)").into());
        }
    }

    // This code is quite fragile.
    // However, there is no standardized status codes in VNC, so we need to parse reason strings.
    // This function is a best effort at this.
    fn apply_error_kind(err: anyhow::Error) -> IronRdpError {
        let err_msg = format!("{err:#}");
        let err = IronRdpError::from(err);

        if err_msg.contains("security handshake failed") {
            if err_msg.contains("authentication rejected") {
                return err.with_kind(IronRdpErrorKind::WrongPassword);
            }

            if err_msg.contains("connection has been rejected") {
                return err.with_kind(IronRdpErrorKind::LogonFailure);
            }

            err.with_kind(IronRdpErrorKind::LogonFailure)
        } else {
            err
        }
    }
}

async fn ignite_session(
    writer_tx: &async_channel::Sender<Vec<u8>>,
    connection_result: ConnectionResult,
    canvas: &mut Canvas,
    requested_desktop_size: Option<DesktopSize>,
    clipboard_backend: &mut VncWebClipboard,
    set_cursor_style_callback: &JsSetCursorStyleCallback,
) -> anyhow::Result<(ironvnc::session::Session, ReadyToProcess)> {
    let ConnectionResult {
        version,
        server_init,
        authenticated_data,
        ..
    } = connection_result;

    let mut builder = ironvnc::session::Session::builder(server_init)
        .with_encoding_set(crate::encodings::WebEncodingSet)
        .with_preset(rfc6143_preset)
        .with_preset(RfbextPreset)
        .with_preset(VmrcPreset)
        .with_encoding_filter(move |id| {
            match id {
                EncodingId::ARD_CURSOR_POSITION
                | EncodingId::ARD_DISPLAY_INFO
                | EncodingId::ARD_CURSOR_IMAGE_ALPHA
                | EncodingId::ARD_DISPLAY_INFO_2 => version == ProtocolVersion::V_ARD,

                // Allow everything else by default.
                _ => true,
            }
        });

    if version == ProtocolVersion::V_ARD {
        let session_key = if let Some(AuthenticatedData::ArdSessionKey(session_key)) = authenticated_data {
            session_key
        } else {
            bail!("authenticated to ARD server, but session key is not set");
        };

        builder.add_preset(ArdPreset { session_key });

        builder.add_setup_action(ArdAutoPasteboardAction::sync());
    }

    if let Some(desktop_size) = requested_desktop_size {
        builder.set_desktop_size(
            ironvnc::session::DesktopSize {
                width: desktop_size.width,
                height: desktop_size.height,
            },
            0,
        )
    }

    let (mut session, must_poll) = builder.build();

    let mut out = WriteBuf::new();

    // Initial handling of any session event which may be enqueued during session initialization.
    let flow = poll_session_events(
        &mut session,
        canvas,
        clipboard_backend,
        set_cursor_style_callback,
        &[],
        &mut out,
        must_poll,
    )
    .context("handle initial session events")?;

    // Send all the payload produced by events.
    writer_tx.send(out.into_inner()).await?;

    let SessionFlow::Continue(ready_to_process) = flow else {
        bail!("session terminated right away");
    };

    Ok((session, ready_to_process))
}

#[instrument("session", skip_all)]
#[allow(clippy::too_many_arguments)]
async fn active_session(
    mut framed: LocalFuturesFramed<ReadHalf<ErasedReadWrite>>,
    mut canvas: Canvas,
    writer_tx: &async_channel::Sender<Vec<u8>>,
    input_event_rx: async_channel::Receiver<UiEvent>,
    mut session: ironvnc::session::Session,
    mut ready_to_process: ReadyToProcess,
    wheel_speed_factor: f32,
    mut clipboard_backend: VncWebClipboard,
    set_cursor_style_callback: JsSetCursorStyleCallback,
) -> anyhow::Result<()> {
    let mut out = WriteBuf::new();

    'main_loop: loop {
        // Reset "filled" cursor prior to re-using the buffer.
        out.clear();

        let (frame, must_poll) = 'io_loop: loop {
            select! {
                result = framed.read_frame(|src| session.find_frame_length(src, &ready_to_process)).fuse() => {
                    if let Some(frame) = result.context("read frame")? {
                        trace!(length = frame.len(), "Frame received");

                        let must_poll = session.process_frame(&frame, &mut out, ready_to_process).context("process frame")?;

                        break 'io_loop (frame, must_poll);
                    }
                }
                input_event = input_event_rx.recv().fuse() => {
                    let input_event = input_event.context("GUI is stopped")?;

                    let must_poll = match input_event {
                        UiEvent::WindowResize { width, height } => {
                            session
                                .process_action(SetDesktopSizeAction { width, height, flags: 0 }, &mut out, ready_to_process)
                                .context("process set desktop size action")?
                        }
                        UiEvent::Input(InputEvent::Key { is_down, key }) => {
                            session
                                .process_action(KeyAction { is_down, key }, &mut out, ready_to_process)
                                .context("process key action")?
                        }
                        UiEvent::Input(InputEvent::PointerMoved { x, y }) => {
                            session
                                .process_action(MovePointerAction { x, y }, &mut out, ready_to_process)
                                .context("process pointer move action")?
                        }
                        UiEvent::Input(InputEvent::MouseButton { is_down, button }) => {
                            session
                                .process_action(MouseButtonAction { is_down, button }, &mut out, ready_to_process)
                                .context("process mouse button action")?
                        }
                        UiEvent::Input(InputEvent::MouseWheelLine { delta_line_x, delta_line_y}) => {
                            session
                                .process_action(MouseWheelAction { delta_line_x: delta_line_x * wheel_speed_factor, delta_line_y: delta_line_y * wheel_speed_factor}, &mut out, ready_to_process)
                                .context("process mouse wheel action")?
                        }
                        UiEvent::Input(InputEvent::MouseWheelPixel { delta_pixel_x, delta_pixel_y, state}) => {
                            session
                                .process_action(TouchWheelAction { delta_pixel_x: delta_pixel_x * wheel_speed_factor, delta_pixel_y: delta_pixel_y * wheel_speed_factor, state }, &mut out, ready_to_process)
                                .context("process touch wheel action")?
                        }
                        UiEvent::LocalClipboardChanged(transaction) => {
                            clipboard_backend.on_local_clipboard_changed(transaction)?;
                            continue 'io_loop;
                        }
                        UiEvent::SendClipboardPdu(clipboard) => {
                             match clipboard {
                                Clipboard::Text(text) => {
                                      session
                                        .process_action(CutTextAction { text }, &mut out, ready_to_process)
                                        .context("process clipboard pdu")?
                                }
                                Clipboard::Extended(_) => {
                                     session
                                        .process_action(CutTextActionExtended { clipboard }, &mut out, ready_to_process)
                                        .context("process clipboard pdu")?
                                }
                            }
                        }
                        UiEvent::Shutdown => {
                            break 'main_loop;
                        }
                    };

                    break 'io_loop (bytes::Bytes::new(), must_poll);
                }
            }
        };

        // Initial handling of any session event part enqueued during initialization.
        let flow = poll_session_events(
            &mut session,
            &mut canvas,
            &mut clipboard_backend,
            &set_cursor_style_callback,
            &frame,
            &mut out,
            must_poll,
        )
        .context("handle session events")?;

        // Send all the payload produced by the session handlers.
        writer_tx
            .send(out.filled().to_vec())
            .await
            .context("couldn’t send bytes")?;

        match flow {
            SessionFlow::Continue(token) => ready_to_process = token,
            SessionFlow::Terminate => break 'main_loop,
        }
    }

    // Flush any leftover output bytes.
    writer_tx
        .send(out.filled().to_vec())
        .await
        .context("couldn’t send bytes")?;

    // Close the writer task.
    writer_tx.close();

    Ok(())
}

#[must_use]
enum SessionFlow {
    Continue(ReadyToProcess),
    Terminate,
}

fn poll_session_events(
    session: &mut ironvnc::session::Session,
    canvas: &mut Canvas,
    clipboard_backend: &mut VncWebClipboard,
    set_cursor_style_callback: &JsSetCursorStyleCallback,
    frame: &[u8],
    out: &mut WriteBuf,
    must_poll: MustPoll,
) -> anyhow::Result<SessionFlow> {
    let mut terminate = false;

    while let Some(event) = session.pop_event(&must_poll) {
        match event {
            SessionEvent::FramebufferSetResizing { enabled } => {
                canvas.set_resizable(enabled);
            }
            SessionEvent::FramebufferResized { width, height } => {
                canvas.resize(
                    NonZeroU32::new(width.try_into()?).context("cannot resize to zero width")?,
                    NonZeroU32::new(height.try_into()?).context("cannot resize to zero height")?,
                )?;
            }
            SessionEvent::FramebufferUpdated {
                top,
                left,
                width,
                height,
            } => {
                // Zero-width updates are explicitly ignored, because it implies a null stride
                // which `imgref` will reject by panicking.
                if width == 0 {
                    continue;
                }

                let region = extract_partial_image(
                    &session.ctx.framebuffer,
                    Region {
                        left: usize::from(left),
                        top: usize::from(top),
                        width: usize::from(width),
                        height: usize::from(height),
                    },
                );

                canvas.draw(&region).context("canvas draw")?;
            }
            SessionEvent::PointerIconRestored => {
                set_cursor_style_callback.call(CursorStyle::Default);
            }
            SessionEvent::PointerHidden => {
                set_cursor_style_callback.call(CursorStyle::Hidden);
            }
            SessionEvent::PointerIconChanged => {
                if session.ctx.pointer_icon.is_valid() {
                    match encode_cursor(&session.ctx.pointer_icon) {
                        Ok(style) => set_cursor_style_callback.call(style),
                        Err(err) => warn!("Failed to encode cursor: {err:#}"),
                    }
                }
            }
            SessionEvent::PointerMoved { .. } => {
                // Not applicable for web.
            }
            SessionEvent::Clipboard(clipboard) => {
                clipboard_backend.on_process_clipboard_pdu(clipboard)?;
            }
            SessionEvent::Callback(callback) => {
                callback.call(session, out).context("callback failure")?;
            }
            SessionEvent::Custom(_) => {}
            SessionEvent::Terminate => terminate = true,
            SessionEvent::FileTransfer(_) => {
                warn!("FileTransfer is not implemented for WEB");
            }
            SessionEvent::Chat(_) => {
                warn!("Chat is not implemented for WEB");
            }
            SessionEvent::NewDisplaysAvailable => {
                warn!("Selecting a display is not implemented for WEB");
            }
        }
    }

    if terminate {
        Ok(SessionFlow::Terminate)
    } else {
        Ok(SessionFlow::Continue(session.poll_end(must_poll)))
    }
}

fn extract_partial_image(framebuffer: &Framebuffer, region: Region) -> ImgRegion {
    // PERF: needs actual benchmark to find a better heuristic
    if region.height > 64 || region.width > 512 {
        // Faster for high-height and bigger images
        let pixels = framebuffer.to_owned_sub_image(0, region.top, framebuffer.width(), region.height);
        ImgRegion::new(0, region.top, pixels)
    } else {
        // Faster for low-height and smaller images
        let pixels = framebuffer.to_owned_sub_image(region.left, region.top, region.width, region.height);
        ImgRegion::new(region.left, region.top, pixels)
    }
}

mod danger {
    use futures_rustls::pki_types;
    use futures_rustls::rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
    use futures_rustls::rustls::{DigitallySignedStruct, Error, SignatureScheme};

    #[derive(Debug)]
    pub(super) struct NoCertificateVerification;

    impl ServerCertVerifier for NoCertificateVerification {
        fn verify_server_cert(
            &self,
            _: &pki_types::CertificateDer<'_>,
            _: &[pki_types::CertificateDer<'_>],
            _: &pki_types::ServerName<'_>,
            _: &[u8],
            _: pki_types::UnixTime,
        ) -> Result<ServerCertVerified, Error> {
            Ok(ServerCertVerified::assertion())
        }

        fn verify_tls12_signature(
            &self,
            _: &[u8],
            _: &pki_types::CertificateDer<'_>,
            _: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, Error> {
            Ok(HandshakeSignatureValid::assertion())
        }

        fn verify_tls13_signature(
            &self,
            _: &[u8],
            _: &pki_types::CertificateDer<'_>,
            _: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, Error> {
            Ok(HandshakeSignatureValid::assertion())
        }

        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            vec![
                SignatureScheme::RSA_PKCS1_SHA1,
                SignatureScheme::ECDSA_SHA1_Legacy,
                SignatureScheme::RSA_PKCS1_SHA256,
                SignatureScheme::ECDSA_NISTP256_SHA256,
                SignatureScheme::RSA_PKCS1_SHA384,
                SignatureScheme::ECDSA_NISTP384_SHA384,
                SignatureScheme::RSA_PKCS1_SHA512,
                SignatureScheme::ECDSA_NISTP521_SHA512,
                SignatureScheme::RSA_PSS_SHA256,
                SignatureScheme::RSA_PSS_SHA384,
                SignatureScheme::RSA_PSS_SHA512,
                SignatureScheme::ED25519,
                SignatureScheme::ED448,
            ]
        }
    }
}
