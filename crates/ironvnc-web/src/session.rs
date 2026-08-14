use core::any::Any;
use core::cell::RefCell;
use core::num::{NonZeroU16, NonZeroU32};
use core::str::FromStr as _;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

use anyhow::{Context as _, anyhow, bail};
use futures_rustls::pki_types::ServerName;
use futures_util::io::{ReadHalf, WriteHalf};
use futures_util::{FutureExt as _, select};
use gloo_net::websocket;
use gloo_net::websocket::futures::WebSocket;
use iron_remote_desktop::{CursorStyle, DesktopSize, Extension, IronErrorKind};
use ironvnc::ard_impl::{ArdAutoPasteboardAction, ArdPreset, ArdSessionVisibilityAction, SetViewerInfoAction};
use ironvnc::connector::{AuthenticatedData, ClientConnector, GenericAuthIdentity, PreconnectionBlob};
use ironvnc::core::{EncodingId, PixelFormat, Secret, SecurityType, WriteBuf};
use ironvnc::graphics::{PixelLayout, Region};
use ironvnc::idrac_pdu::AccessMode;
use ironvnc::input::Keysym;
use ironvnc::realvnc_impl::Ra2Context;
use ironvnc::rfbext_impl::{CutTextActionExtended, RfbextPreset};
use ironvnc::rfc6143_impl::{
    KeyAction, MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction, rfc6143_preset,
};
use ironvnc::rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc::session::{MustPoll, ReadyToProcess, ResolutionQuality, SessionEvent, SetDesktopSizeAction};
use ironvnc::ultravnc_impl::{UltraDisplayMode, UltraPreset};
use ironvnc::vmware_impl::VmrcPreset;
use ironvnc_async::codec::Ra2Codec;
use ironvnc_async::connector::{ConnectionResult, ConnectionState};
use ironvnc_cfg::danger::NoCertificateVerification;
use ironvnc_cfg::{
    ArdQualityMode, ArdSessionSelectingClientInitCreator, ArdSessionSelection, ArdSessionTarget, EnabledEncodings,
    IronClientInitCreator, IronEncodingSet, IronSecurityResultDecoderProvider, IronSecuritySelector,
    IronServerInitDecoderProvider, ParsedAccessMode, jpeg_quality_level_to_encoding_id, parse_pixel_format,
};
use ironvnc_clipboard_types::Clipboard;
use ironvnc_futures::{ErasedReadWrite, FuturesEncryptedStream, FuturesRa2Codec, LocalFuturesFramed};
use rand::SeedableRng as _;
use rand::rngs::{ChaCha20Rng, SysRng};
use tracing::{debug, error, info, instrument, trace, warn};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlCanvasElement;

use crate::canvas::Canvas;
use crate::clipboard::{ClipboardData, JsClipboardCallbacks, VncWebClipboard};
use crate::cursor::{JsSetCursorStyleCallback, encode_cursor};
use crate::error::IronError;
use crate::input::{InputEvent, InputTransaction};

fn parse_preconnection_blob(value: JsValue) -> Option<PreconnectionBlob> {
    if let Some(blob) = value.as_string() {
        return Some(PreconnectionBlob::new(0, blob));
    }

    let values = js_sys::Array::from(&value);
    let blob = values.get(0).as_string()?;
    let id = values.get(1).as_f64()?;
    if !(0.0..=f64::from(u32::MAX)).contains(&id) || id.fract() != 0.0 {
        return None;
    }

    #[expect(clippy::as_conversions, reason = "the ID is range-checked above")]
    let id = id as u32;
    Some(PreconnectionBlob::new(id, blob))
}

#[derive(Clone)]
struct SessionOptions {
    pub enable_cursor: bool,
    pub enabled_encodings: EnabledEncodings,
    pub enable_extended_clipboard: bool,
    pub requested_desktop_size: Option<DesktopSize>,
    pub requested_pixel_format: Option<PixelFormat>,
    pub ultra_virtual_display: bool,
    pub resolution_quality: ResolutionQuality,
    pub request_shared_session: bool,
    pub vm_id: Option<String>,
    pub sharing_approval_mode: Option<AccessMode>,
    pub force_ws_port: bool,
    pub force_firmware_v7: bool,
    pub ard_quality_mode: ArdQualityMode,
    pub ard_session_selection: Option<ArdSessionSelection>,
    pub preconnection_blob: Option<PreconnectionBlob>,
}

#[derive(Clone)]
pub(crate) struct SessionBuilder(Rc<RefCell<SessionBuilderInner>>);

struct SessionBuilderInner {
    username: Option<String>,
    destination: Option<String>,
    password: Option<String>,
    proxy_address: Option<String>,
    auth_token: Option<String>,
    render_canvas: Option<HtmlCanvasElement>,
    set_cursor_style_callback: Option<js_sys::Function>,
    set_cursor_style_callback_context: Option<JsValue>,
    remote_clipboard_changed_callback: Option<js_sys::Function>,
    force_clipboard_update_callback: Option<js_sys::Function>,
    dynamic_resizing_supported_callback: Option<js_sys::Function>,
    canvas_resized_callback: Option<js_sys::Function>,
    session_options: SessionOptions,
}

impl iron_remote_desktop::SessionBuilder for SessionBuilder {
    type Session = Session;
    type Error = IronError;

    fn create() -> Self {
        Self(Rc::new(RefCell::new(SessionBuilderInner {
            username: None,
            destination: None,
            password: None,
            proxy_address: None,
            auth_token: None,
            render_canvas: None,
            set_cursor_style_callback: None,
            set_cursor_style_callback_context: None,
            remote_clipboard_changed_callback: None,
            force_clipboard_update_callback: None,
            dynamic_resizing_supported_callback: None,
            canvas_resized_callback: None,
            session_options: SessionOptions {
                enable_cursor: true,
                enabled_encodings: EnabledEncodings::default(),
                enable_extended_clipboard: true,
                requested_desktop_size: None,
                requested_pixel_format: None,
                ultra_virtual_display: false,
                resolution_quality: ResolutionQuality::default(),
                request_shared_session: false,
                vm_id: None,
                sharing_approval_mode: None,
                force_ws_port: false,
                force_firmware_v7: false,
                ard_quality_mode: ArdQualityMode::default(),
                ard_session_selection: None,
                preconnection_blob: None,
            },
        })))
    }

    /// Required
    fn username(&self, username: String) -> Self {
        self.0.borrow_mut().username = Some(username);
        self.clone()
    }

    /// Required
    fn destination(&self, destination: String) -> Self {
        self.0.borrow_mut().destination = Some(destination);
        self.clone()
    }

    /// Optional
    fn server_domain(&self, _server_domain: String) -> Self {
        warn!("server_domain is ignored by IronVNC");
        self.clone()
    }

    /// Required
    fn password(&self, password: String) -> Self {
        self.0.borrow_mut().password = Some(password);
        self.clone()
    }

    /// Required
    fn proxy_address(&self, address: String) -> Self {
        self.0.borrow_mut().proxy_address = Some(address);
        self.clone()
    }

    /// Required
    fn auth_token(&self, token: String) -> Self {
        self.0.borrow_mut().auth_token = Some(token);
        self.clone()
    }

    /// Optional
    fn desktop_size(&self, desktop_size: DesktopSize) -> Self {
        self.0.borrow_mut().session_options.requested_desktop_size = Some(desktop_size);
        self.clone()
    }

    /// Required
    fn render_canvas(&self, canvas: HtmlCanvasElement) -> Self {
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
    fn set_cursor_style_callback(&self, callback: js_sys::Function) -> Self {
        self.0.borrow_mut().set_cursor_style_callback = Some(callback);
        self.clone()
    }

    /// Optional
    fn set_cursor_style_callback_context(&self, context: JsValue) -> Self {
        self.0.borrow_mut().set_cursor_style_callback_context = Some(context);
        self.clone()
    }

    /// Optional
    fn remote_clipboard_changed_callback(&self, callback: js_sys::Function) -> Self {
        self.0.borrow_mut().remote_clipboard_changed_callback = Some(callback);
        self.clone()
    }

    /// Optional
    fn force_clipboard_update_callback(&self, callback: js_sys::Function) -> Self {
        self.0.borrow_mut().force_clipboard_update_callback = Some(callback);
        self.clone()
    }

    fn canvas_resized_callback(&self, callback: js_sys::Function) -> Self {
        self.0.borrow_mut().canvas_resized_callback = Some(callback);
        self.clone()
    }

    fn extension(&self, ext: Extension) -> Self {
        iron_remote_desktop::extension_match! {
            match ext;
            |vm_id: String| { self.0.borrow_mut().session_options.vm_id = Some(vm_id) };
            |force_firmware_v7: bool| { self.0.borrow_mut().session_options.force_firmware_v7 = force_firmware_v7 };
            |force_ws_port: bool| { self.0.borrow_mut().session_options.force_ws_port = force_ws_port };
            |enabled_encodings: String| {
                match EnabledEncodings::from_str(&enabled_encodings) {
                    Ok(encodings) => self.0.borrow_mut().session_options.enabled_encodings = encodings,
                    Err(error) => error!(error = format!("{error:#}"))
                }
            };
            |pixel_format: String| {
                match parse_pixel_format(&pixel_format) {
                    Ok(pixel_format) => {
                        self.0.borrow_mut().session_options.requested_pixel_format = Some(pixel_format)
                    }
                    Err(error) => error!(%error, "Failed to parse pixel format"),
                }
            };
            |enable_cursor: bool| { self.0.borrow_mut().session_options.enable_cursor = enable_cursor };
            |enable_extended_clipboard: bool| {
                self.0.borrow_mut().session_options.enable_extended_clipboard = enable_extended_clipboard
            };
            |jpeg_quality_level: f64| {
                #[expect(clippy::as_conversions, reason = "there is no other way to cast from f64 to u8")]
                match jpeg_quality_level_to_encoding_id(jpeg_quality_level as u8) {
                    Ok(encoding) => {
                        self.0.borrow_mut().session_options.enabled_encodings.0.insert(encoding);
                    },
                    Err(error) => error!(error = format!("{error:#}"))
                }
            };
            |ultra_virtual_display: bool| { self.0.borrow_mut().session_options.ultra_virtual_display = ultra_virtual_display };
            |resolution_quality: String| {
                match ResolutionQuality::from_str(&resolution_quality) {
                    Ok(quality) => self.0.borrow_mut().session_options.resolution_quality = quality,
                    Err(err) => error!(?err)
                }
            };
            |request_shared_session: bool| { self.0.borrow_mut().session_options.request_shared_session = request_shared_session };
            |sharing_approval_mode: String| {
                match ParsedAccessMode::from_str(&sharing_approval_mode) {
                    Ok(access_mode) => self.0.borrow_mut().session_options.sharing_approval_mode = Some(access_mode.0),
                    Err(err) => error!(?err)
                }
            };
            |ard_quality_mode: String| {
                match ArdQualityMode::from_str(&ard_quality_mode) {
                    Ok(quality_mode) => self.0.borrow_mut().session_options.ard_quality_mode = quality_mode,
                    Err(err) => error!(?err)
                }
            };
            |ard_session_target: String| {
                match ArdSessionTarget::from_str(&ard_session_target) {
                    Ok(target) => {
                        self.0.borrow_mut().session_options.ard_session_selection = Some(ArdSessionSelection::new(target))
                    }
                    Err(err) => error!(?err),
                }
            };
            |preconnection_blob: JsValue| {
                match parse_preconnection_blob(preconnection_blob) {
                    Some(preconnection_blob) => self.0.borrow_mut().session_options.preconnection_blob = Some(preconnection_blob),
                    None => error!("Expected preconnection_blob extension to contain a blob string and a u32 ID"),
                }
            };
            |dynamic_resizing_supported_callback: JsValue| {
                match dynamic_resizing_supported_callback.dyn_into::<js_sys::Function>() {
                    Ok(callback) => self.0.borrow_mut().dynamic_resizing_supported_callback = Some(callback),
                    Err(err) => error!(?err)
                }
            };
        }

        self.clone()
    }

    async fn connect(&self) -> Result<Self::Session, Self::Error> {
        let ctx = ConnectCtx::from_builder_inner(&self.0.borrow())?;

        info!("Connect to VNC host");

        let rand = ChaCha20Rng::try_from_rng(&mut SysRng).expect("failed to build ChaCha20Rng");
        let auth_identity = GenericAuthIdentity::new(ctx.username, ctx.password, Some(Box::new(rand)));
        let (input_event_tx, input_event_rx) = async_channel::bounded(10);

        let url = format!("{}?token={}", ctx.proxy_address, ctx.auth_token.as_ref());
        let ws = WebSocket::open(&url).context("Couldn't open WebSocket")?;

        // NOTE: Ideally, when the WebSocket can’t be opened, the above call should fail with details on why is that
        // (e.g., the proxy hostname could not be resolved, proxy service is not running), but errors are never
        // bubbled up in practice, so instead we poll the WebSocket state until we know its connected (i.e., the
        // WebSocket handshake is a success and user data can be exchanged).
        loop {
            match ws.state() {
                websocket::State::Closing | websocket::State::Closed => {
                    return Err(IronError::from(anyhow::anyhow!(
                        "Failed to connect to {} (WebSocket is `{:?}`)",
                        ctx.proxy_address,
                        ws.state()
                    ))
                    .with_kind(IronErrorKind::ProxyConnect));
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

        let (connection_result, stream) = connect(
            ws,
            ctx.destination,
            auth_identity,
            ctx.preconnection_blob,
            ctx.ard_session_selection,
        )
        .await?;

        info!(
            server_name = %String::from_utf8_lossy(connection_result.server_init.name().as_bytes()),
            security_type = %connection_result.security,
            version = %connection_result.version,
            framebuffer_width = %connection_result.server_init.framebuffer_width(),
            framebuffer_height = %connection_result.server_init.framebuffer_height(),
            "Connected"
        );

        let (stream_reader, stream_writer) = futures_util::AsyncReadExt::split(stream);
        let (writer_tx, writer_rx) = async_channel::bounded(10);
        spawn_local(writer_task(writer_rx, stream_writer));

        let clipboard_backend = ctx
            .clipboard_callbacks
            .map(|callbacks| VncWebClipboard::new(callbacks, input_event_tx.clone()));

        return Ok(Session {
            desktop_size: DesktopSize {
                width: connection_result.server_init.framebuffer_width(),
                height: connection_result.server_init.framebuffer_height(),
            },
            writer_tx,
            input_event_tx,
            render_canvas: ctx.render_canvas,
            pressed_keys: RefCell::new(BTreeSet::new()),
            run_ctx: RefCell::new(Some(RunCtx {
                input_event_rx,
                connection_result,
                stream_reader,
                clipboard_backend,
                set_cursor_style_callback: ctx.set_cursor_style_callback,
                dynamic_resizing_supported_callback: ctx.dynamic_resizing_supported_callback,
                canvas_resized_callback: ctx.canvas_resized_callback,
                session_options: self.0.borrow().session_options.clone(),
            })),
        });

        // Local helper.
        struct ConnectCtx {
            destination: String,
            proxy_address: String,
            auth_token: Secret<String>,
            username: Option<String>,
            password: Option<Secret<String>>,
            render_canvas: HtmlCanvasElement,
            clipboard_callbacks: Option<JsClipboardCallbacks>,
            set_cursor_style_callback: JsSetCursorStyleCallback,
            dynamic_resizing_supported_callback: Option<js_sys::Function>,
            canvas_resized_callback: Option<js_sys::Function>,
            preconnection_blob: Option<PreconnectionBlob>,
            ard_session_selection: Option<ArdSessionSelection>,
        }

        impl ConnectCtx {
            fn from_builder_inner(inner: &SessionBuilderInner) -> anyhow::Result<Self> {
                let clipboard_callbacks = inner
                    .remote_clipboard_changed_callback
                    .as_ref()
                    .cloned()
                    .zip(inner.force_clipboard_update_callback.as_ref().cloned())
                    .map(
                        |(on_remote_clipboard_changed, on_force_clipboard_update)| JsClipboardCallbacks {
                            on_remote_clipboard_changed,
                            on_force_clipboard_update,
                        },
                    );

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
                    render_canvas: inner.render_canvas.clone().context("render_canvas missing")?,
                    clipboard_callbacks,
                    set_cursor_style_callback,
                    dynamic_resizing_supported_callback: inner.dynamic_resizing_supported_callback.clone(),
                    canvas_resized_callback: inner.canvas_resized_callback.clone(),
                    preconnection_blob: inner.session_options.preconnection_blob.clone(),
                    ard_session_selection: inner.session_options.ard_session_selection.clone(),
                };

                Ok(ctx)
            }
        }
    }
}

#[derive(Debug)]
pub(crate) enum UiEvent {
    WindowResize { width: u16, height: u16 },
    LocalClipboardChanged(ClipboardData),
    SendClipboardPdu(Clipboard),
    Input(InputEvent),
    ArdSessionVisibility { show: bool, text: String },
    SetWheelSpeedFactor(f32),
    Shutdown,
}

pub(crate) struct SessionTerminationInfo;

impl iron_remote_desktop::SessionTerminationInfo for SessionTerminationInfo {
    fn reason(&self) -> String {
        "session is terminated".to_owned()
    }
}

pub(crate) struct Session {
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
    clipboard_backend: Option<VncWebClipboard>,
    set_cursor_style_callback: JsSetCursorStyleCallback,
    dynamic_resizing_supported_callback: Option<js_sys::Function>,
    canvas_resized_callback: Option<js_sys::Function>,
    session_options: SessionOptions,
}

impl iron_remote_desktop::Session for Session {
    type SessionTerminationInfo = SessionTerminationInfo;
    type InputTransaction = InputTransaction;
    type ClipboardData = ClipboardData;
    type Error = IronError;

    async fn run(&self) -> Result<Self::SessionTerminationInfo, Self::Error> {
        let RunCtx {
            input_event_rx,
            connection_result,
            stream_reader,
            mut clipboard_backend,
            set_cursor_style_callback,
            dynamic_resizing_supported_callback,
            canvas_resized_callback,
            session_options,
        } = self
            .run_ctx
            .borrow_mut()
            .take()
            .context("VNC session can be started only once")?;

        let framed = LocalFuturesFramed::new(stream_reader);

        debug!("Initialize canvas");

        let width = NonZeroU16::new(connection_result.server_init.framebuffer_width())
            .context("server returned empty screen resolution")?;
        let height = NonZeroU16::new(connection_result.server_init.framebuffer_height())
            .context("server returned empty screen resolution")?;

        let mut canvas = Canvas::new(
            self.render_canvas.clone(),
            NonZeroU32::from(width),
            NonZeroU32::from(height),
        )
        .context("canvas initialization")?;

        debug!("Canvas initialized");

        info!("Ignite session");

        let (session, ready_to_process) = ignite_session(
            &self.writer_tx,
            connection_result,
            &mut canvas,
            clipboard_backend.as_mut(),
            &set_cursor_style_callback,
            dynamic_resizing_supported_callback.as_ref(),
            canvas_resized_callback.as_ref(),
            session_options,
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
            clipboard_backend,
            set_cursor_style_callback,
            dynamic_resizing_supported_callback,
            canvas_resized_callback,
        )
        .await
        .context("active session")?;

        info!("VNC session terminated");

        Ok(SessionTerminationInfo)
    }

    fn desktop_size(&self) -> DesktopSize {
        self.desktop_size
    }

    fn apply_inputs(&self, transaction: Self::InputTransaction) -> Result<(), Self::Error> {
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

    fn release_all_inputs(&self) -> Result<(), Self::Error> {
        let mut pressed_keys = self.pressed_keys.borrow_mut();

        for key in pressed_keys.iter().copied() {
            self.input_event_tx
                .try_send(UiEvent::Input(InputEvent::Key { is_down: false, key }))
                .context("input events channel is full")?;
        }

        pressed_keys.clear();

        Ok(())
    }

    fn synchronize_lock_keys(
        &self,
        _scroll_lock: bool,
        _num_lock: bool,
        _caps_lock: bool,
        _kana_lock: bool,
    ) -> Result<(), Self::Error> {
        warn!("synchronize_lock_keys are not supported for now in IronVNC");

        Ok(())
    }

    fn shutdown(&self) -> Result<(), Self::Error> {
        self.input_event_tx
            .try_send(UiEvent::Shutdown)
            .context("input events channel is full")?;

        Ok(())
    }

    async fn on_clipboard_paste(&self, content: &Self::ClipboardData) -> Result<(), Self::Error> {
        self.input_event_tx
            .try_send(UiEvent::LocalClipboardChanged(content.clone()))
            .context("input events channel is full")?;

        Ok(())
    }

    fn resize(
        &self,
        width: u32,
        height: u32,
        _scale_factor: Option<u32>,
        _physical_width: Option<u32>,
        _physical_height: Option<u32>,
    ) {
        let width = u16::try_from(width).unwrap_or(u16::MAX);
        let height = u16::try_from(height).unwrap_or(u16::MAX);

        self.input_event_tx
            .try_send(UiEvent::WindowResize { width, height })
            .expect("send resize event to writer task");
    }

    fn supports_unicode_keyboard_shortcuts(&self) -> bool {
        true
    }

    fn invoke_extension(&self, ext: Extension) -> Result<JsValue, Self::Error> {
        iron_remote_desktop::extension_match! {
            match ext;
            |wheel_speed_factor: f64| {
                #[expect(clippy::as_conversions, reason = "there is no other way to cast from f64 to f32")]
                let wheel_speed_factor = wheel_speed_factor as f32;
                self.input_event_tx
                    .try_send(UiEvent::SetWheelSpeedFactor(wheel_speed_factor))
                    .context("input events channel is full")?
            };
            |ard_show_session: bool| {
                if ard_show_session {
                    self.input_event_tx
                        .try_send(UiEvent::ArdSessionVisibility {
                            show: true,
                            text: String::new(),
                        })
                        .context("input events channel is full")?
                }
            };
            |ard_hide_session: String| {
                self.input_event_tx
                    .try_send(UiEvent::ArdSessionVisibility {
                        show: false,
                        text: ard_hide_session,
                    })
                    .context("input events channel is full")?
            };
            |ard_lock_screen: String| {
                self.input_event_tx
                    .try_send(UiEvent::ArdSessionVisibility {
                        show: false,
                        text: ard_lock_screen,
                    })
                    .context("input events channel is full")?
            };
            |ard_unlock_screen: bool| {
                if ard_unlock_screen {
                    self.input_event_tx
                        .try_send(UiEvent::ArdSessionVisibility {
                            show: true,
                            text: String::new(),
                        })
                        .context("input events channel is full")?
                }
            };
        }

        Ok(JsValue::null())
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
            stream_writer.write_all(&frame).await.context("couldn't write frame")?;
            stream_writer.flush().await.context("couldn't flush")?;
        }

        stream_writer.close().await.context("failed to close stream")?;

        Ok(())
    }
}

async fn connect(
    ws: WebSocket,
    destination: String,
    auth_identity: GenericAuthIdentity,
    preconnection_blob: Option<PreconnectionBlob>,
    ard_session_selection: Option<ArdSessionSelection>,
) -> Result<(ConnectionResult, ErasedReadWrite), IronError> {
    let mut framed = LocalFuturesFramed::new(ws);

    trace!("TCP connection established");

    let mut connector = ClientConnector::new(
        auth_identity,
        Box::new(IronSecuritySelector),
        match ard_session_selection {
            Some(selection) => Box::new(ArdSessionSelectingClientInitCreator::new(selection)),
            None => Box::new(IronClientInitCreator),
        },
        Box::new(IronServerInitDecoderProvider),
        Box::new(IronSecurityResultDecoderProvider),
    );
    if let Some(blob) = preconnection_blob {
        connector.set_preconnection_blob(blob)?;
    }

    let connection_state = ironvnc_async::connector::connect(&mut framed, &mut connector)
        .await
        .context("VNC connection sequence failed")?;

    let mut upgraded = match connection_state {
        ConnectionState::Connected(result) => {
            // No security upgrade required at the stream level, early exit.

            let web_socket = Box::new(framed.into_inner_no_leftover());
            return Ok((result, web_socket));
        }
        ConnectionState::TransportUpgrade(upgrade_type) => {
            let stream = framed.into_inner_no_leftover();

            let upgraded: LocalFuturesFramed<ErasedReadWrite> = match upgrade_type.security_type() {
                SecurityType::VENCRYPT => {
                    // TODO(@CBenoit): VNC clean path

                    let config = futures_rustls::rustls::client::ClientConfig::builder()
                        .dangerous()
                        .with_custom_certificate_verifier(Arc::new(NoCertificateVerification))
                        .with_no_client_auth();

                    let server_name = ServerName::try_from(destination).context("invalid subject name")?;

                    let tls_stream = futures_rustls::TlsConnector::from(Arc::new(config))
                        .connect(server_name, stream)
                        .await
                        .context("TLS handshake failed")?;

                    LocalFuturesFramed::new(Box::new(tls_stream))
                }
                SecurityType::RSA_AES => {
                    let context: Box<dyn Any> = upgrade_type
                        .context()
                        .context("RA2 context is missed. Can't do transport upgrade")?;

                    let Ok(context) = context.downcast::<Ra2Context>() else {
                        return Err(anyhow!("failed to downcast to Ra2Context").into());
                    };

                    let ra2_stream = FuturesEncryptedStream::new(stream, FuturesRa2Codec::new(Ra2Codec::new(context)));

                    LocalFuturesFramed::new(Box::new(ra2_stream))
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
        ConnectionState::Connected(result) => Ok((result, upgraded.into_inner_no_leftover())),
        ConnectionState::TransportUpgrade(_) => {
            Err(anyhow!("double security upgrade attempted (this is a bug?)").into())
        }
    }
}

/// Assemble the encoding set + presets shared by every `ironvnc-web` session, so the production
/// client (`ignite_session`) and the bench replay (`bench::setup_replay`) register the exact same
/// decoders and cannot drift. The caller supplies the encoding filter: production gates it on the
/// runtime `SessionOptions`, while the bench — replaying a fixed capture whose client→server writes
/// are discarded — advertises everything.
pub(crate) fn apply_web_session_presets(
    builder: ironvnc::session::SessionBuilder,
    version: ProtocolVersion,
    security: SecurityType,
    authenticated_data: Option<AuthenticatedData>,
    encoding_filter: impl FnMut(EncodingId) -> bool + 'static,
) -> anyhow::Result<ironvnc::session::SessionBuilder> {
    let mut builder = builder
        .with_encoding_set(IronEncodingSet)
        .with_preset(rfc6143_preset)
        .with_preset(RfbextPreset)
        .with_preset(VmrcPreset)
        .with_encoding_filter(encoding_filter);

    if version == ProtocolVersion::V_ARD {
        let Some(AuthenticatedData::ArdSessionKey(session_key)) = authenticated_data else {
            bail!("authenticated to ARD server, but session key is not set");
        };

        builder.add_preset(ArdPreset::new(session_key));
        builder.add_setup_action(ArdAutoPasteboardAction::sync());
        builder.add_setup_action(SetViewerInfoAction);
    }

    if security == SecurityType::ULTRA {
        builder.add_preset(UltraPreset);
    }

    Ok(builder)
}

#[expect(clippy::too_many_arguments)]
async fn ignite_session(
    writer_tx: &async_channel::Sender<Vec<u8>>,
    connection_result: ConnectionResult,
    canvas: &mut Canvas,
    clipboard_backend: Option<&mut VncWebClipboard>,
    set_cursor_style_callback: &JsSetCursorStyleCallback,
    dynamic_resizing_supported_callback: Option<&js_sys::Function>,
    canvas_resized_callback: Option<&js_sys::Function>,
    session_options: SessionOptions,
) -> anyhow::Result<(ironvnc::session::Session, ReadyToProcess)> {
    let ConnectionResult {
        version,
        security,
        server_init,
        authenticated_data,
    } = connection_result;

    let mut builder = ironvnc::session::Session::builder(server_init, PixelLayout::Rgba);

    let enabled_encodings = &session_options.enabled_encodings.0;

    // Some encodings do not work well with a pixel format other than the server's default.
    // For example, Tight encoding with JPEG compression enabled. When it's enabled, server can send
    // rectangles compressed using different methods within one framebuffer update.
    // If we request other pixel format, the basic compression or fill compression methods will use the
    // requested pixel format. However, the JPEG compression will use the server's default pixel format.
    // This can result in visual artifacts.
    // The same behavior for Tight PNG encoding.
    let allow_setting_pixel_format = if enabled_encodings.contains(&EncodingId::TIGHT_PNG) {
        false
    } else if enabled_encodings.contains(&EncodingId::TIGHT) {
        (i32::from(EncodingId::JPEG_QUALITY_LEVEL_0)..=i32::from(EncodingId::JPEG_QUALITY_LEVEL_9))
            .map(EncodingId::from)
            .all(|id| !enabled_encodings.contains(&id))
    } else {
        true
    };

    if let Some(pixel_format) = session_options.requested_pixel_format {
        if allow_setting_pixel_format {
            builder.set_source_pixel_format(pixel_format);
        } else {
            warn!("Cannot set the custom pixel format because Tight JPEG or Tight PNG is enabled.")
        }
    }

    builder = apply_web_session_presets(builder, version, security, authenticated_data, move |id| {
        let enabled = &session_options.enabled_encodings.0;

        match id {
            EncodingId::ARD_AVC => {
                false // ARD_AVC is not supported in the web client.
            }
            EncodingId::ZLIB => {
                // Enable Zlib for non-ARD session, or for ARD session with `ArdQualityMode::Full`
                version == ProtocolVersion::V_ARD && session_options.ard_quality_mode == ArdQualityMode::Full
                    || enabled.contains(&id) && version != ProtocolVersion::V_ARD
            }
            EncodingId::ZLIB_THOUSANDS => {
                version == ProtocolVersion::V_ARD && session_options.ard_quality_mode == ArdQualityMode::High
            }
            EncodingId::ZLIB_16GRAY => {
                version == ProtocolVersion::V_ARD && session_options.ard_quality_mode == ArdQualityMode::Medium
            }
            EncodingId::ZLIB_HALFTONE => {
                version == ProtocolVersion::V_ARD && session_options.ard_quality_mode == ArdQualityMode::Low
            }

            // Pseudo-encodings
            EncodingId::CURSOR => session_options.enable_cursor,
            EncodingId::EXTENDED_CLIPBOARD => session_options.enable_extended_clipboard,
            EncodingId::EXTENDED_DESKTOP_SIZE => true,
            EncodingId::DESKTOP_SIZE => true,
            EncodingId::CONTINUOUS_UPDATES => true,
            EncodingId::FENCE => true,
            EncodingId::COPY_RECT => true,
            EncodingId::DESKTOP_NAME => true,
            EncodingId::LAST_RECT => true,
            // Always advertise mid-range zlib/Tight compression preference from IronEncodingSet.
            EncodingId::COMPRESSION_LEVEL_6 => true,
            EncodingId::ARD_CURSOR_POSITION
            | EncodingId::ARD_DISPLAY_INFO
            | EncodingId::ARD_CURSOR_IMAGE_ALPHA
            | EncodingId::ARD_DISPLAY_INFO_2 => version == ProtocolVersion::V_ARD,
            EncodingId::VMWARE_SERVER_CAPS
            | EncodingId::VMWARE_H264_MULTIMON
            | EncodingId::VMWARE_TOPOLOGY_CHANGE
            | EncodingId::VMWARE_UPDATE_CACHE
            | EncodingId::VMWARE_OFF_SCREEN_COPY_RECT
            | EncodingId::VMWARE_CURSOR
            | EncodingId::VMWARE_CURSOR_POSITION
            | EncodingId::VMWARE_CURSOR_STATE
            | EncodingId::VMWARE_KEY_REPEAT
            | EncodingId::VMWARE_LED_STATE
            | EncodingId::VMWARE_SERVER_PUSH_2 => session_options.vm_id.is_some(),

            // Fallback by checking the set of explicitly enabled genuine encodings.
            _ => enabled.contains(&id),
        }
    })?;

    if let Some(desktop_size) = session_options.requested_desktop_size {
        let flags = if session_options.ultra_virtual_display {
            UltraDisplayMode::Virtual.as_u8()
        } else {
            0
        };

        builder.set_desktop_size(
            ironvnc::session::DesktopSize {
                width: desktop_size.width,
                height: desktop_size.height,
            },
            u32::from(flags),
        );
    }

    builder.set_resolution_quality(session_options.resolution_quality);

    let (mut session, must_poll) = builder.build().context("session initialization failed")?;

    let mut out = WriteBuf::new();

    // Initial handling of any session event which may be enqueued during session initialization.
    let flow = poll_session_events(
        &mut session,
        canvas,
        clipboard_backend,
        set_cursor_style_callback,
        dynamic_resizing_supported_callback,
        canvas_resized_callback,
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
#[expect(clippy::too_many_arguments)]
async fn active_session(
    mut framed: LocalFuturesFramed<ReadHalf<ErasedReadWrite>>,
    mut canvas: Canvas,
    writer_tx: &async_channel::Sender<Vec<u8>>,
    input_event_rx: async_channel::Receiver<UiEvent>,
    mut session: ironvnc::session::Session,
    mut ready_to_process: ReadyToProcess,
    mut clipboard_backend: Option<VncWebClipboard>,
    set_cursor_style_callback: JsSetCursorStyleCallback,
    dynamic_resizing_supported_callback: Option<js_sys::Function>,
    canvas_resized_callback: Option<js_sys::Function>,
) -> anyhow::Result<()> {
    let mut out = WriteBuf::new();

    let mut wheel_speed_factor = 1.0;

    'main_loop: loop {
        // Reset "filled" cursor prior to re-using the buffer.
        out.clear();

        let must_poll = 'io_loop: loop {
            select! {
                result = framed.read_frame(|src| session.find_frame_length(src, &ready_to_process)).fuse() => {
                    if let Some(frame) = result.context("read frame")? {
                        trace!(length = frame.len(), "Frame received");

                        let must_poll = session.process_frame(&frame, &mut out, ready_to_process).context("process frame")?;

                        break 'io_loop must_poll;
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
                        UiEvent::ArdSessionVisibility { show, text } => {
                            session
                                .process_action(ArdSessionVisibilityAction { show, text }, &mut out, ready_to_process)
                                .context("process ARD session visibility action")?
                        }
                        UiEvent::LocalClipboardChanged(transaction) => {
                            if let Some(clipboard_backend) = &mut clipboard_backend {
                                clipboard_backend.on_local_clipboard_changed(transaction)?;
                            }
                            continue 'io_loop;
                        }
                        UiEvent::SendClipboardPdu(clipboard) => {
                            session
                                .process_action(CutTextActionExtended { clipboard }, &mut out, ready_to_process)
                                .context("process clipboard pdu")?
                        }
                        UiEvent::SetWheelSpeedFactor(factor) => {
                            wheel_speed_factor = factor;
                            continue 'io_loop;
                        }
                        UiEvent::Shutdown => {
                            break 'main_loop;
                        }
                    };

                    break 'io_loop must_poll;
                }
            }
        };
        // Initial handling of any session event part enqueued during initialization.
        let flow = poll_session_events(
            &mut session,
            &mut canvas,
            clipboard_backend.as_mut(),
            &set_cursor_style_callback,
            dynamic_resizing_supported_callback.as_ref(),
            canvas_resized_callback.as_ref(),
            &mut out,
            must_poll,
        )
        .context("handle session events")?;

        // Send all the payload produced by the session handlers.
        writer_tx
            .send(out.filled().to_vec())
            .await
            .context("couldn't send bytes")?;

        match flow {
            SessionFlow::Continue(token) => ready_to_process = token,
            SessionFlow::Terminate => break 'main_loop,
        }
    }

    // Flush any leftover output bytes.
    writer_tx
        .send(out.filled().to_vec())
        .await
        .context("couldn't send bytes")?;

    // Close the writer task.
    writer_tx.close();

    Ok(())
}

#[must_use]
pub(crate) enum SessionFlow {
    Continue(ReadyToProcess),
    Terminate,
}

/// Drains pending session events through the production handlers: canvas resize, dirty-region
/// extract + draw, cursor/clipboard/JS callbacks. Shared with the bench replay (feature `bench`),
/// which passes `None`/no-op callbacks and reads the render stats off `canvas.stats`.
#[expect(clippy::too_many_arguments)]
pub(crate) fn poll_session_events(
    session: &mut ironvnc::session::Session,
    canvas: &mut Canvas,
    mut clipboard_backend: Option<&mut VncWebClipboard>,
    set_cursor_style_callback: &JsSetCursorStyleCallback,
    dynamic_resizing_supported_callback: Option<&js_sys::Function>,
    canvas_resized_callback: Option<&js_sys::Function>,
    out: &mut WriteBuf,
    must_poll: MustPoll,
) -> anyhow::Result<SessionFlow> {
    let mut terminate = false;

    while let Some(event) = session.pop_event(&must_poll) {
        match event {
            SessionEvent::FramebufferSetResizing { enabled } => {
                if enabled && let Some(callback) = dynamic_resizing_supported_callback {
                    // We are not interested in the return value of this callback.
                    let _ = callback.call0(&JsValue::NULL);
                }
            }
            SessionEvent::FramebufferResized { width, height } => {
                canvas.resize(
                    NonZeroU32::new(width.try_into()?).context("cannot resize to zero width")?,
                    NonZeroU32::new(height.try_into()?).context("cannot resize to zero height")?,
                )?;

                if let Some(callback) = canvas_resized_callback {
                    // We are not interested in the return value of this callback.
                    let _ = callback.call0(&JsValue::NULL);
                }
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

                let framebuffer = &session.ctx_mut().framebuffer;
                let region = Region {
                    left: usize::from(left),
                    top: usize::from(top),
                    width: usize::from(width),
                    height: usize::from(height),
                };

                // A resize handled mid-message shrinks the framebuffer while updates for the old
                // geometry are still queued; those stale regions are repainted right after, so skip.
                if region.left + region.width > framebuffer.width() || region.top + region.height > framebuffer.height()
                {
                    warn!(
                        ?region,
                        framebuffer_width = framebuffer.width(),
                        framebuffer_height = framebuffer.height(),
                        "Skipping stale framebuffer update region"
                    );
                    continue;
                }

                canvas.draw(framebuffer, region).context("canvas draw")?;
            }
            SessionEvent::PointerIconRestored => {
                set_cursor_style_callback.call(CursorStyle::Default);
            }
            SessionEvent::PointerHidden => {
                set_cursor_style_callback.call(CursorStyle::Hidden);
            }
            SessionEvent::PointerIconChanged => {
                if session.ctx_mut().pointer_icon.is_valid() {
                    match encode_cursor(&session.ctx_mut().pointer_icon) {
                        Ok(style) => set_cursor_style_callback.call(style),
                        Err(err) => warn!("Failed to encode cursor: {err:#}"),
                    }
                }
            }
            SessionEvent::PointerMoved { .. } => {
                // Not applicable for web.
            }
            SessionEvent::Clipboard(clipboard) => {
                if let Some(backend) = clipboard_backend.as_deref_mut() {
                    backend.on_process_clipboard_pdu(clipboard)?;
                }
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
