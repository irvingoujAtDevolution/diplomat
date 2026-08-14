use core::any::{Any, TypeId};
use core::num::NonZeroUsize;
use core::time::Duration;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context as _, bail};
use bytes::Bytes;
use futures_util::future::Ready;
use futures_util::sink::With;
use futures_util::stream::FilterMap;
use ironard_avc_transport::ArdAvcSessionReadOutcome;
use ironvnc::ard_avc_impl::{
    ArdAvcEvent, ArdAvcMessage, ArdAvcNewAudioPacketAction, ArdAvcNewVideoPacketAction, ArdAvcPreset, ArdAvcSessionOpen,
};
use ironvnc::ard_impl::{
    ArdAutoPasteboardAction, ArdPreset, ArdSessionVisibilityAction, ArdSetDisplayAction, SetViewerInfoAction,
};
use ironvnc::ard_pdu::ArdServerInit;
use ironvnc::chat::action::ChatAction;
use ironvnc::connector::{AuthenticatedData, ClientConnector, GenericAuthIdentity, PreconnectionBlob};
use ironvnc::core::{Encode as _, EncodingId, PixelFormat, SecurityType, StaticName as _, WriteBuf, cast_int};
use ironvnc::file_transfer::WinPathBuf;
use ironvnc::file_transfer::action::{
    CreateRemoteDirectoryAction, DeleteRemoteFileAction, DirectoryDownloadAction, FileDownloadAction,
    FileTransferAbortAction, FileTransferSendNextChunkAction, FileTransferSessionEndAction,
    FileTransferSessionOpenAction, FileTransferUploadAction, RenameRemoteItemAction, RequestDirectoryContentAction,
    RequestDrivesAction,
};
use ironvnc::graphics::{Framebuffer, PixelLayout};
use ironvnc::idrac_impl::{
    BootOperationAction, IDracPreset, PowerOperationAction, UpdateStatisticsAction, VFlashBootAction,
    transfer_session_state,
};
use ironvnc::idrac_pdu::AccessMode;
use ironvnc::idrac_pdu::client_messages::Key2;
use ironvnc::realvnc_impl::Ra2Context;
use ironvnc::rfbext_impl::{CutTextActionExtended, RfbextPreset};
use ironvnc::rfc6143_impl::{
    KeyAction, MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction, rfc6143_preset,
};
use ironvnc::rfc6143_pdu::client::FramebufferUpdateRequest;
use ironvnc::rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc::session::{
    ChatEvent, ContentType, DesktopSize, DriveType, Extension, FileTransferCtx, FileTransferEvent, FileTransferKind,
    MustPoll, ReadyToProcess, RemoteObjectType, ResolutionQuality, Session, SessionEvent, SetDesktopSizeAction,
};
use ironvnc::stream_filter::IdracFilter;
use ironvnc::tightvnc_impl::TightPreset;
use ironvnc::tightvnc_pdu::TightServerInit;
use ironvnc::ultravnc_impl::{UltraDisplayMode, UltraPreset};
use ironvnc::vmware_impl::VmrcPreset;
use ironvnc_async::codec::Ra2Codec;
use ironvnc_async::connector::{ConnectionResult, ConnectionState};
use ironvnc_async::framed::StreamWrapper as _;
use ironvnc_cfg::{
    ArdQualityMode, ArdSessionSelectingClientInitCreator, ArdSessionSelection, IronClientInitCreator, IronEncodingSet,
    IronSecurityResultDecoderProvider, IronSecuritySelector, IronServerInitDecoderProvider,
};
use ironvnc_softbuffer::{
    ChatUiEvent, FileTransferContent, FileTransferStatus, FileTransferUiEvent, FileTransferUiSettings, FrontendHandle,
    InputEvent, PixelRegion, RemoteDisplay, RemoteDrive, RemoteDriveType, UiEvent,
};
use ironvnc_tokio::{ErasedReadWrite, FilteredStream, LocalTokioFramed, TokioEncryptedStream, TokioRa2Codec};
use rand::SeedableRng as _;
use rand::rngs::{ChaCha20Rng, SysRng};
use smallvec::SmallVec;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, tungstenite};
use tracing::{debug, error, info, trace, warn};

use crate::ard_avc::ArdAvcIoSession;
use crate::certificate_verification;
use crate::cli::IDracCommand;
use crate::dump::{OpenHandle, RecordTraffic, ReplayTraffic};
use crate::file_transfer::{NativeFileSystemProvider, NativeZipArchiver};
use crate::idrac_https_client::IdracHttpsClient;
use crate::manifest::{self, EncodingManifest, PixelFormatManifest, SessionManifest};
use crate::vmrc_https_client::VmrcHttpsClient;
use crate::vnc_ui_event_handler::VncUiEventHandler;

pub struct Dump {
    pub record: Option<PathBuf>,
    pub replay: Option<PathBuf>,
    pub manifest: Option<PathBuf>,
    pub checksum: Option<PathBuf>,
    /// `--record-dir`: record the `.vnc` + manifest + checksum into this directory under one
    /// session-derived base name. Mutually exclusive with the explicit `--record-*` paths.
    pub record_dir: Option<PathBuf>,
}

pub struct SessionOptions {
    pub enable_cursor: bool,
    pub enabled_encodings: HashSet<EncodingId>,
    pub enable_clipboard: bool,
    pub enable_extended_clipboard: bool,
    pub requested_desktop_size: Option<DesktopSize>,
    pub ultra_virtual_display: bool,
    pub quality_mode: ArdQualityMode,
    pub ard_session_selection: Option<ArdSessionSelection>,
    pub resolution_quality: ResolutionQuality,
    pub source_pixel_format: Option<PixelFormat>,
    pub preconnection_blob: Option<PreconnectionBlob>,
    pub is_vmrc: bool,
    pub request_shared_session: bool,
    pub sharing_approval_mode: AccessMode,
    pub idrac_command: Option<IDracCommand>,
    pub wheel_speed_factor: f32,
    pub dump: Dump,
    /// Gracefully end the active session after this duration. See `--exit-after-secs`.
    pub exit_after: Option<Duration>,
}

pub struct VncSession {
    input_event_tx: mpsc::UnboundedSender<UiEvent>,
    input_event_rx: mpsc::UnboundedReceiver<UiEvent>,
    host: String,
    port: u16,
    auth_identity: GenericAuthIdentity,
    options: SessionOptions,
    tunnel_settings: Option<TunnelSettings>,
}

#[derive(Debug)]
/// Settings that are used to connect to a platform-specific tunnel.
pub enum TunnelSettings {
    /// VMRC tunnel settings.
    Vmrc { vmid: String },
    /// iDRAC tunnel settings.
    Idrac {
        force_ws_port: bool,
        force_firmware_v7: bool,
        request_shared_session: bool,
        sharing_approval_mode: AccessMode,
    },
}

type CompatWsType = With<
    FilterMap<
        WebSocketStream<MaybeTlsStream<TcpStream>>,
        core::future::Ready<Option<Result<transport::WsReadMsg, tungstenite::Error>>>,
        fn(
            Result<tungstenite::Message, tungstenite::Error>,
        ) -> core::future::Ready<Option<Result<transport::WsReadMsg, tungstenite::Error>>>,
    >,
    tungstenite::Message,
    Vec<u8>,
    Ready<Result<tungstenite::Message, tungstenite::Error>>,
    fn(Vec<u8>) -> Ready<Result<tungstenite::Message, tungstenite::Error>>,
>;

struct IdracTunnelOptions {
    preconnection_blob: Option<PreconnectionBlob>,
    ard_session_selection: Option<ArdSessionSelection>,
    force_ws_port: bool,
    force_firmware_v7: bool,
    request_shared_session: bool,
    sharing_approval_mode: AccessMode,
}

impl TunnelSettings {
    /// Connect to the platform-specific tunnel.
    async fn connect_to_tunnel(
        self,
        host: String,
        port: u16,
        auth_identity: GenericAuthIdentity,
        preconnection_blob: Option<PreconnectionBlob>,
        ard_session_selection: Option<ArdSessionSelection>,
    ) -> anyhow::Result<(
        ConnectionResult,
        LocalTokioFramed<ErasedReadWrite>,
        Option<IdracConnectionResult>,
    )> {
        match self {
            TunnelSettings::Vmrc { vmid } => {
                let (connection_result, erased) =
                    Self::connect_to_vmrc_tunnel(host, auth_identity, preconnection_blob, ard_session_selection, vmid)
                        .await?;

                Ok((connection_result, erased, None))
            }
            TunnelSettings::Idrac {
                force_ws_port,
                force_firmware_v7,
                request_shared_session,
                sharing_approval_mode,
            } => {
                Self::connect_to_idrac_tunnel(
                    host,
                    port,
                    auth_identity,
                    IdracTunnelOptions {
                        preconnection_blob,
                        ard_session_selection,
                        force_ws_port,
                        force_firmware_v7,
                        request_shared_session,
                        sharing_approval_mode,
                    },
                )
                .await
            }
        }
    }

    async fn connect_to_vmrc_tunnel(
        host: String,
        auth_identity: GenericAuthIdentity,
        preconnection_blob: Option<PreconnectionBlob>,
        ard_session_selection: Option<ArdSessionSelection>,
        vmid: String,
    ) -> anyhow::Result<(ConnectionResult, LocalTokioFramed<ErasedReadWrite>)> {
        let https_client = VmrcHttpsClient::start_session(
            host.clone(),
            auth_identity
                .username
                .clone()
                .expect("username is required for VMRC authentication"),
            auth_identity
                .password
                .clone()
                .expect("password is required for VMRC authentication"),
            vmid,
        )
        .await
        .context("failed starting session")?
        .check_version()
        .await
        .context("failed checking version")?;

        let ticket = https_client
            .acquire_web_mks_ticket()
            .await
            .context("failed acquiring ticket")?;

        let ws_stream = Self::connect_to_ws(&ticket).await?;

        let framed = LocalTokioFramed::new(ws_stream);

        trace!("WSS connection established");

        // The tunnel transport is always TLS/WebSocket; the `transport_upgraded` flag from connect_vnc
        // is therefore irrelevant here (the caller marks tunnel captures unreplayable).
        let (connection_result, erased, _) =
            connect_vnc(host, auth_identity, preconnection_blob, ard_session_selection, framed).await?;
        Ok((connection_result, erased))
    }

    async fn connect_to_idrac_tunnel(
        host: String,
        port: u16,
        auth_identity: GenericAuthIdentity,
        options: IdracTunnelOptions,
    ) -> anyhow::Result<(
        ConnectionResult,
        LocalTokioFramed<ErasedReadWrite>,
        Option<IdracConnectionResult>,
    )> {
        let IdracTunnelOptions {
            preconnection_blob,
            ard_session_selection,
            force_ws_port,
            force_firmware_v7,
            request_shared_session,
            sharing_approval_mode,
        } = options;

        let http_client = IdracHttpsClient::get_kvm_session_info(
            host.clone(),
            port,
            auth_identity
                .username
                .clone()
                .expect("username is required for iDRAC authentication"),
            auth_identity
                .password
                .clone()
                .expect("password is required for iDRAC authentication"),
        )
        .await
        .context("failed getting iDRAC session info")?
        .get_tunnel_address(force_ws_port, force_firmware_v7)
        .await
        .context("failed getting tunnel address")?;

        let vcsid2 = http_client.vcsid2();

        let ws_stream = Self::connect_to_ws(http_client.ticket()).await?;

        // Create a FilteredStream, so we will be able to pass the VNC authentication
        // without the risk of being interrupted by the iDRAC messages.
        let mut filtered = FilteredStream::new(ws_stream);

        let filter = Box::new(IdracFilter::new(vcsid2, request_shared_session, sharing_approval_mode));

        filtered.insert_filter(filter);

        let framed = LocalTokioFramed::new(filtered);

        trace!("WSS connection established");

        let (connection_result, erased, _) =
            connect_vnc(host, auth_identity, preconnection_blob, ard_session_selection, framed).await?;
        let mut idrac_connection_result = None;

        let erased: Box<dyn Any> = erased.into_inner_no_leftover();

        // We have passed the VNC connection, so we can remove the filter.
        let Ok(mut stream) = erased.downcast::<FilteredStream<transport::WsStream<CompatWsType>>>() else {
            bail!("unable to downcast the stream");
        };

        if let Some(idrac_filter) = stream.filters_mut().get_mut(&IdracFilter::INTEREST) {
            idrac_connection_result = Some(IdracConnectionResult {
                vcsid2,
                session: idrac_filter.take_virtual_session(),
            });
        }
        let stream = stream.into_inner();

        let erased: LocalTokioFramed<ErasedReadWrite> = LocalTokioFramed::new(Box::new(stream));

        Ok((connection_result, erased, idrac_connection_result))
    }

    async fn connect_to_ws(ticket: &str) -> anyhow::Result<transport::WsStream<CompatWsType>> {
        let mut req = ticket.into_client_request()?;
        req.headers_mut().insert(
            reqwest::header::SEC_WEBSOCKET_PROTOCOL,
            http::header::HeaderValue::from_static("binary"),
        );

        let config = certificate_verification::danger::create_insecure_config();

        let config = tokio_tungstenite::Connector::Rustls(Arc::new(config));

        let (ws_stream, _) = tokio_tungstenite::connect_async_tls_with_config(req, None, false, Some(config))
            .await
            .context("failed ws connection")?;

        {
            use futures_util::{SinkExt as _, StreamExt as _, future};

            #[expect(
                clippy::as_conversions,
                reason = "`as` cast is essential to help compiler infer the target type"
            )]
            let compat: CompatWsType = ws_stream
                .filter_map(
                    (|item| {
                        let mapped = item
                            .map(|msg| match msg {
                                tungstenite::Message::Text(s) => Some(transport::WsReadMsg::Payload(Bytes::from(s))),
                                tungstenite::Message::Binary(data) => Some(transport::WsReadMsg::Payload(data)),
                                tungstenite::Message::Ping(_) | tungstenite::Message::Pong(_) => None,
                                tungstenite::Message::Close(_) => Some(transport::WsReadMsg::Close),
                                tungstenite::Message::Frame(_) => {
                                    unreachable!("raw frames are never returned when reading")
                                }
                            })
                            .transpose();

                        core::future::ready(mapped)
                    })
                        as fn(
                            Result<tungstenite::Message, tungstenite::Error>,
                        )
                            -> core::future::Ready<Option<Result<transport::WsReadMsg, tungstenite::Error>>>,
                )
                .with(|item| {
                    future::ready(Ok::<_, tungstenite::Error>(tungstenite::Message::Binary(Bytes::from(
                        item,
                    ))))
                });

            Ok(transport::WsStream::new(compat))
        }
    }
}

/// Useful data that is given during the connection to the iDRAC over a WebSocket
/// which is used later in the session.
struct IdracConnectionResult {
    vcsid2: Key2,
    session: Session,
}

impl VncSession {
    pub fn init(
        host: String,
        port: u16,
        auth_identity: GenericAuthIdentity,
        options: SessionOptions,
        tunnel_settings: Option<TunnelSettings>,
    ) -> Self {
        let (input_event_tx, input_event_rx) = mpsc::unbounded_channel();

        Self {
            input_event_tx,
            input_event_rx,
            host,
            port,
            auth_identity,
            options,
            tunnel_settings,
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
            mut options,
            tunnel_settings,
        } = self;

        info!(%host, %port, "Connecting to server...");

        let connect_result = connect(
            host.clone(),
            port,
            auth_identity,
            options.preconnection_blob.clone(),
            options.ard_session_selection.clone(),
            tunnel_settings,
            &options.dump,
        )
        .await
        .context("connect");

        let (connection_result, mut framed, idrac_data, transport_upgraded, open_handle) = match connect_result {
            Ok(value) => value,
            Err(error) => {
                frontend_handle.emit_connection_failure(error);
                return;
            }
        };

        info!(
            server_name = %String::from_utf8_lossy(connection_result.server_init.name().as_bytes()),
            security_type = %connection_result.security,
            version = %connection_result.version,
            "Connected"
        );

        frontend_handle.emit_connected(
            connection_result.server_init.framebuffer_width(),
            connection_result.server_init.framebuffer_height(),
        );

        // `--record-dir`: now that the handshake is done and `server_init` is known, derive the
        // descriptive base name, open the deferred `.vnc` recording, and point the manifest +
        // checksum sidecars at the matching filenames so all three share one base.
        if let Some(record_dir) = options.dump.record_dir.clone() {
            let server_init = &connection_result.server_init;
            // The triplet reflects the server's wire pixel format (what the recorded bytes are in).
            // It can differ from the manifest's negotiated current-display format only if a custom
            // source format was requested — which the replay harness rejects anyway.
            let base = manifest::derive_base_name(
                &String::from_utf8_lossy(server_init.name().as_bytes()),
                usize::from(server_init.framebuffer_width()),
                usize::from(server_init.framebuffer_height()),
                &server_init.pixel_format(),
            );
            if let Some(handle) = open_handle {
                handle.open(record_dir.join(format!("{base}.vnc")));
            }
            options.dump.manifest = Some(record_dir.join(format!("{base}.json")));
            options.dump.checksum = Some(record_dir.join(format!("{base}.checksum.json")));
            info!(dir = %record_dir.display(), %base, "recording session to auto-named files");
        }

        let wheel_speed_factor = options.wheel_speed_factor;

        info!("Start active session");

        // Snapshot the checksum path before `options` is moved into `ignite_session`; it is consumed
        // at session teardown to record the final-framebuffer ground-truth checksum.
        let checksum_path = options.dump.checksum.clone();
        // Snapshot the optional graceful-exit timer before `options` is moved.
        let exit_after = options.exit_after;

        let run_session = || async {
            let (session, ready_to_process) = ignite_session(
                &mut framed,
                &frontend_handle,
                connection_result,
                options,
                idrac_data,
                transport_upgraded,
            )
            .await
            .context("ignite session")?;

            let ctx = ActiveSessionCtx {
                frontend_handle: &frontend_handle,
                session,
                host,
                wheel_speed_factor,
                checksum_path,
                exit_after,
                ard_avc_audio_session: None,
                ard_avc_video_session: None,
            };

            active_session(framed, input_event_rx, ready_to_process, ctx)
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
    preconnection_blob: Option<PreconnectionBlob>,
    ard_session_selection: Option<ArdSessionSelection>,
    tunnel_settings: Option<TunnelSettings>,
    dump: &Dump,
) -> anyhow::Result<(
    ConnectionResult,
    LocalTokioFramed<ErasedReadWrite>,
    Option<IdracConnectionResult>,
    // `transport_upgraded`: true when the stream was wrapped in TLS/RA2, so a raw-stream recording is
    // encrypted and not wire-level replayable. Tunnels (VMRC/iDRAC) always count as upgraded.
    bool,
    // `--record-dir` deferred-recording handle: the caller supplies the descriptive `.vnc` path once
    // `server_init` is known. `None` unless `--record-dir` is set on a direct (non-tunnel) connection.
    Option<OpenHandle>,
)> {
    match tunnel_settings {
        None => {
            let stream: ErasedReadWrite = if let Some(ref replay) = dump.replay {
                Box::new(ReplayTraffic::new(replay.clone())?)
            } else {
                let stream = TcpStream::connect((host.clone(), port))
                    .await
                    .context("couldn't connect to host using TCP")?;
                Box::new(stream)
            };

            // `--record-dir`: defer the .vnc open until the caller derives the name post-handshake.
            // Otherwise honour the explicit `--record-traffic` path, or don't record.
            #[expect(
                clippy::as_conversions,
                reason = "`as` cast is essential to help compiler infer the target type"
            )]
            let (framed, open_handle) = if dump.record_dir.is_some() {
                let (record, handle) = RecordTraffic::new_deferred(stream);
                (LocalTokioFramed::new(Box::new(record) as ErasedReadWrite), Some(handle))
            } else if let Some(ref record_path) = dump.record {
                let record = RecordTraffic::new(record_path.clone(), stream)?;
                (LocalTokioFramed::new(Box::new(record) as ErasedReadWrite), None)
            } else {
                (LocalTokioFramed::new(stream), None)
            };

            trace!("TCP connection established");

            let (connection_result, erased, transport_upgraded) =
                connect_vnc(host, auth_identity, preconnection_blob, ard_session_selection, framed).await?;

            Ok((connection_result, erased, None, transport_upgraded, open_handle))
        }
        Some(tunnel_settings) => {
            let (connection_result, framed, idrac) = tunnel_settings
                .connect_to_tunnel(host, port, auth_identity, preconnection_blob, ard_session_selection)
                .await?;
            // Tunnels run over TLS/WebSocket; their captures are not wire-level replayable, and the
            // raw stream is not recorded, so there is no deferred .vnc handle.
            Ok((connection_result, framed, idrac, true, None))
        }
    }
}

/// Returns `(connection_result, framed, transport_upgraded)`. `transport_upgraded` is true when the
/// VNC security handshake wrapped the stream in TLS (VeNCrypt) or RA2 — meaning any traffic recorded
/// at the raw stream layer is encrypted and cannot be wire-level replayed.
async fn connect_vnc<S>(
    host: String,
    auth_identity: GenericAuthIdentity,
    preconnection_blob: Option<PreconnectionBlob>,
    ard_session_selection: Option<ArdSessionSelection>,
    mut framed: LocalTokioFramed<S>,
) -> anyhow::Result<(ConnectionResult, LocalTokioFramed<ErasedReadWrite>, bool)>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + 'static,
{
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
            let stream = framed.into_inner();
            let erased: LocalTokioFramed<ErasedReadWrite> =
                LocalTokioFramed::new_with_leftover(Box::new(stream.0), stream.1);
            return Ok((result, erased, false));
        }
        ConnectionState::TransportUpgrade(upgrade_type) => {
            let stream = framed.into_inner_no_leftover();

            let upgraded: LocalTokioFramed<ErasedReadWrite> = match upgrade_type.security_type() {
                SecurityType::VENCRYPT => {
                    let config = certificate_verification::danger::create_insecure_config();
                    let server_name = ServerName::try_from(host.clone()).context("invalid subject name")?;

                    let tls_stream = tokio_rustls::TlsConnector::from(Arc::new(config))
                        .connect(server_name, stream)
                        .await
                        .context("TLS handshake failed")?;

                    LocalTokioFramed::new(Box::new(tls_stream))
                }
                SecurityType::RSA_AES => {
                    let context: Box<dyn Any> = upgrade_type
                        .context()
                        .context("RA2 context is missed. Can't do transport upgrade")?;

                    let Ok(context) = context.downcast::<Ra2Context>() else {
                        bail!("Ra2Context downcast failed");
                    };

                    let ra2_stream = TokioEncryptedStream::new(stream, TokioRa2Codec::new(Ra2Codec::new(context)));

                    LocalTokioFramed::new(Box::new(ra2_stream))
                }
                other => bail!("transport upgrade is not implemented for {other} security type"),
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
        ConnectionState::Connected(result) => Ok((result, upgraded, true)),
        ConnectionState::TransportUpgrade(_) => {
            bail!("double security upgrade attempted (this is a bug?)")
        }
    }
}

/// Builds the manifest's enabled-encoding list: the requested set (sorted by id for byte-reproducible
/// output), plus — for ARD sessions — the effective genuine encoding implied by the quality mode
/// (which isn't in the user's explicit set). Mirrors the ARD branch of `with_encoding_filter`, so the
/// C# harness can correctly reject unsupported ARD-quality captures (ZLIB_THOUSANDS / ZLIB_16GRAY /
/// ZLIB_HALFTONE).
fn enabled_encodings_manifest(
    requested: &HashSet<EncodingId>,
    version: ProtocolVersion,
    quality_mode: ArdQualityMode,
) -> Vec<EncodingManifest> {
    let mut encodings: Vec<EncodingManifest> = requested.iter().copied().map(EncodingManifest::from).collect();

    if version == ProtocolVersion::V_ARD {
        let effective = match quality_mode {
            ArdQualityMode::Adaptive => EncodingId::ARD_MVS,
            ArdQualityMode::High => EncodingId::ZLIB_THOUSANDS,
            ArdQualityMode::Medium => EncodingId::ZLIB_16GRAY,
            ArdQualityMode::Low => EncodingId::ZLIB_HALFTONE,
            ArdQualityMode::Full => EncodingId::ZLIB,
        };
        let effective_manifest = EncodingManifest::from(effective);
        if !encodings.iter().any(|e| e.id == effective_manifest.id) {
            encodings.push(effective_manifest);
        }
    }

    encodings.sort_by_key(|e| e.id);
    encodings
}

async fn ignite_session(
    framed: &mut LocalTokioFramed<ErasedReadWrite>,
    frontend_handle: &FrontendHandle,
    connection_result: ConnectionResult,
    options: SessionOptions,
    idrac_connection_result: Option<IdracConnectionResult>,
    transport_upgraded: bool,
) -> anyhow::Result<(Session, ReadyToProcess)> {
    let ConnectionResult {
        version,
        server_init,
        authenticated_data,
        security,
    } = connection_result;

    let mut builder = Session::builder(server_init.boxed_clone(), PixelLayout::Bgra);

    // Snapshot what the manifest needs before `options` is partially moved into the encoding filter
    // closure below.
    let enabled_encodings_snapshot = options.enabled_encodings.clone();
    let source_pixel_format_requested = options.source_pixel_format.is_some();
    let resolution_quality_snapshot = options.resolution_quality;
    let quality_mode_snapshot = options.quality_mode;
    let manifest_path = options.dump.manifest.clone();

    let enabled_encodings = &options.enabled_encodings;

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

    if let Some(source_pixel_format) = options.source_pixel_format {
        if allow_setting_pixel_format {
            builder.set_source_pixel_format(source_pixel_format);
        } else {
            warn!("Cannot set the custom pixel format because Tight JPEG or Tight PNG is enabled.")
        }
    }

    let ard_avc_encoding_enabled = enabled_encodings.contains(&EncodingId::ARD_AVC);

    builder = builder
        .with_encoding_set(IronEncodingSet)
        .with_preset(rfc6143_preset)
        .with_preset(RfbextPreset)
        .with_preset(VmrcPreset)
        .with_encoding_filter(move |id| {
            let enabled = &options.enabled_encodings;

            match id {
                // Genuine encodings
                EncodingId::ARD_AVC => {
                    version == ProtocolVersion::V_ARD && enabled.contains(&id) && cfg!(target_os = "macos")
                }
                EncodingId::ARD_MVS => {
                    version == ProtocolVersion::V_ARD && options.quality_mode == ArdQualityMode::Adaptive
                        || enabled.contains(&id)
                }
                EncodingId::ZLIB_THOUSANDS => {
                    version == ProtocolVersion::V_ARD && options.quality_mode == ArdQualityMode::High
                        || enabled.contains(&id)
                }
                EncodingId::ZLIB_16GRAY => {
                    version == ProtocolVersion::V_ARD && options.quality_mode == ArdQualityMode::Medium
                        || enabled.contains(&id)
                }
                EncodingId::ZLIB_HALFTONE => {
                    version == ProtocolVersion::V_ARD && options.quality_mode == ArdQualityMode::Low
                        || enabled.contains(&id)
                }
                EncodingId::ZLIB => {
                    // Enable Zlib for non-ARD session, or for ARD session with `ArdQualityMode::Full`
                    enabled.contains(&id) && version != ProtocolVersion::V_ARD
                        || version == ProtocolVersion::V_ARD && options.quality_mode == ArdQualityMode::Full
                }

                // Pseudo-encodings
                EncodingId::CURSOR => options.enable_cursor,
                EncodingId::EXTENDED_CLIPBOARD => options.enable_clipboard && options.enable_extended_clipboard,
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
                | EncodingId::VMWARE_SERVER_PUSH_2 => options.is_vmrc,

                // Fallback by checking the set of explicitly enabled genuine encodings.
                _ => enabled.contains(&id),
            }
        });

    if version == ProtocolVersion::V_ARD {
        let ard_server_init = server_init.boxed_clone();
        let ard_server_init = ard_server_init.into_any_owned();
        let ard_server_init = ard_server_init
            .downcast_ref::<ArdServerInit<'_>>()
            .expect("ArdServerInit is expected if server's version is ARD");

        debug!(?ard_server_init);

        let session_key = if let Some(AuthenticatedData::ArdSessionKey(session_key)) = authenticated_data {
            session_key
        } else {
            bail!("authenticated to ARD server, but session key is not set");
        };

        builder.add_preset(ArdPreset::new(session_key));

        if ard_avc_encoding_enabled {
            let rand = ChaCha20Rng::try_from_rng(&mut SysRng).expect("failed to construct ChaCha20Rng");
            builder.add_preset(ArdAvcPreset::new_with_platform_hevc_decoder(Box::new(rand)));
        }

        builder.add_setup_action(SetViewerInfoAction);
        builder.add_setup_action(ArdAutoPasteboardAction::sync());
    }

    match security {
        SecurityType::ULTRA => {
            builder.add_preset(UltraPreset);
            frontend_handle.emit_file_transfer_update_ui_settings(
                FileTransferUiSettings::all()
                    // Canceling the file transfer process and closing the file transfer window during an active transfer
                    // are not allowed due to the UltraVNC server issue.
                    // The server does not process incoming messages during the transfer,
                    // making it impossible to stop the file transfer using `Abort` message.
                    .with_cancel_transfer(false),
            );
        }
        SecurityType::TIGHT => {
            let server_init = server_init
                .into_any_owned()
                .downcast_ref::<TightServerInit<'_>>()
                .expect("TightServerInit is expected")
                .clone();

            let preset = TightPreset::new(server_init);

            let file_transfer_ui_settings = FileTransferUiSettings::new()
                .with_download_file(preset.supported_messages.file_download_request)
                .with_upload_file(
                    preset.supported_messages.file_upload_request && preset.supported_messages.file_upload_data,
                )
                .with_cancel_transfer(
                    preset.supported_messages.file_download_cancel && preset.supported_messages.file_upload_failed,
                )
                // TightVNC doesn't advertise this message as supported, but it has an implementation.
                // Therefore, we will enable the UI button to allow creating remote directory.
                .with_create_remote_directory(true)
                // The TightVNC Server has an error in the logic used to convert Windows time format to the UNIX time format,
                // specifically for the file list. So, the mod time data provided is incorrect.
                // We specify this incorrect mod time for the entry for consistency, but it won't be used in the UI.
                //
                // Explanation: [here](conversion) server converts Windows time into Unix.
                // And then, [here](setting) sets the data from HighPart. But after conversion, the mod time is located in LowPart.
                // So the server will send us 0 because HighPart is empty.
                //
                // [conversion]: https://github.com/TurboVNC/tightvnc/blob/main/vnc_winsrc/winvnc/vncClient.cpp#L1295-L1297
                // [setting]: https://github.com/TurboVNC/tightvnc/blob/main/vnc_winsrc/winvnc/vncClient.cpp#L1302
                .with_last_modified_time(false);

            frontend_handle.emit_file_transfer_update_ui_settings(file_transfer_ui_settings);

            builder.add_preset(preset);
        }
        _ => {}
    }

    if let Some(desktop_size) = options.requested_desktop_size {
        let flags = if options.ultra_virtual_display {
            UltraDisplayMode::Virtual.as_u8()
        } else {
            0
        };

        builder.set_desktop_size(desktop_size, u32::from(flags));
    }

    if let Some(command) = options.idrac_command {
        match command {
            IDracCommand::PowerOperation { option } => {
                builder.add_setup_action(PowerOperationAction { option: option.0 })
            }
            IDracCommand::BootOperation { option } => {
                builder.add_setup_action(BootOperationAction { option: option.0 })
            }
            IDracCommand::VFlashBoot { id } => builder.add_setup_action(VFlashBootAction { id }),
            IDracCommand::UpdateStatistics { state } => builder.add_setup_action(UpdateStatisticsAction { state }),
        }
    }

    if let Some(result) = &idrac_connection_result {
        builder.add_preset(IDracPreset::new(
            result.vcsid2,
            options.request_shared_session,
            options.sharing_approval_mode,
        ));
    }

    let (mut session, must_poll) = builder.build().context("session initialization failed")?;
    session.ctx_mut().resolution_quality = options.resolution_quality;

    if let Some(mut result) = idrac_connection_result {
        transfer_session_state(&mut result.session, &mut session);
    };

    if let Some(manifest_path) = &manifest_path {
        let ctx = session.ctx();
        let manifest = SessionManifest {
            protocol_version: version.to_string(),
            server_name: String::from_utf8_lossy(ctx.server_name.as_bytes()).into_owned(),
            framebuffer_width: ctx.framebuffer.width(),
            framebuffer_height: ctx.framebuffer.height(),
            pixel_format: PixelFormatManifest::from(&ctx.current_display().pixel_format),
            source_pixel_format_requested,
            allow_setting_pixel_format,
            resolution_quality: format!("{resolution_quality_snapshot:?}"),
            enabled_encodings: enabled_encodings_manifest(&enabled_encodings_snapshot, version, quality_mode_snapshot),
            // A capture is wire-level replayable only if the recorded bytes are plaintext VNC. A
            // transport upgrade (TLS VeNCrypt / RA2 / tunnel) encrypts everything after the
            // handshake, so the recording cannot be replayed by the byte-stream harness.
            replayable: !transport_upgraded,
        };

        manifest::write(manifest_path, &manifest).context("write session manifest")?;
        info!(path = %manifest_path.display(), replayable = !transport_upgraded, "wrote session manifest");

        if transport_upgraded && options.dump.record.is_some() {
            warn!(
                "Transport was upgraded (TLS/RA2/tunnel): the recorded traffic is encrypted and is \
                 NOT wire-level replayable. The manifest is marked replayable=false."
            );
        }
    }

    let mut out = WriteBuf::new();

    // Initial handling of any session event which may be enqueued during session initialization.
    let mut ctx = ActiveSessionCtx {
        frontend_handle,
        session,
        wheel_speed_factor: 1.0,
        host: String::new(),
        checksum_path: None,
        exit_after: None,
        ard_avc_audio_session: None,
        ard_avc_video_session: None,
    };
    let flow = poll_session_events(&mut ctx, &[], &mut out, must_poll)
        .await
        .context("handle initial session events")?;

    // Send all the payload produced by events.
    framed.write_all(out.filled()).await?;

    let SessionFlow::Continue(ready_to_process) = flow else {
        bail!("session terminated right away");
    };

    Ok((ctx.session, ready_to_process))
}

/// Computes the canonical RGB8 CRC32 over the final framebuffer and writes it to `checksum_path` as
/// the deterministic ground truth, logging on error.
fn write_final_checksum(checksum_path: &Path, framebuffer: &Framebuffer) {
    let crc = crc32fast::hash(&framebuffer.to_rgb_bytes());

    if let Err(error) = manifest::write_checksum(checksum_path, crc) {
        error!(error = %error, "Error while writing framebuffer checksum");
    } else {
        info!(path = %checksum_path.display(), crc32 = %format!("{crc:08x}"), "wrote framebuffer checksum");
    }
}

async fn active_session(
    mut framed: LocalTokioFramed<ErasedReadWrite>,
    input_event_rx: mpsc::UnboundedReceiver<UiEvent>,
    ready_to_process: ReadyToProcess,
    mut ctx: ActiveSessionCtx<'_>,
) -> anyhow::Result<()> {
    let mut out = WriteBuf::new();

    let session_result = active_session_impl(&mut framed, input_event_rx, ready_to_process, &mut ctx, &mut out).await;

    // The framebuffer now holds the final decoded state. Compute the canonical RGB8 CRC32 ground
    // truth before shutting down the session, if a checksum path was provided. Only do this when the
    // session ended successfully (normal termination, including the `--exit-after-secs` break path
    // which returns Ok); a failed/truncated session must not emit a misleading "ground truth".
    if session_result.is_ok()
        && let Some(checksum_path) = &ctx.checksum_path
    {
        write_final_checksum(checksum_path, &ctx.session.ctx().framebuffer);
    }

    let _ = ctx
        .session
        .shutdown(&mut out)
        .inspect_err(|error| error!(error = %error, "Error while shutting down session"));

    // Flush any leftover output bytes.
    let _ = framed
        .write_all(out.filled())
        .await
        .inspect_err(|error| error!(error = %error, "Error while flushing leftover output bytes"));

    session_result
}

struct ActiveSessionCtx<'a> {
    frontend_handle: &'a FrontendHandle,
    session: Session,
    wheel_speed_factor: f32,
    host: String,
    checksum_path: Option<PathBuf>,
    exit_after: Option<Duration>,
    ard_avc_audio_session: Option<Box<ArdAvcIoSession>>,
    ard_avc_video_session: Option<Box<ArdAvcIoSession>>,
}

async fn active_session_impl(
    framed: &mut LocalTokioFramed<ErasedReadWrite>,
    mut input_event_rx: mpsc::UnboundedReceiver<UiEvent>,
    mut ready_to_process: ReadyToProcess,
    ctx: &mut ActiveSessionCtx<'_>,
    out: &mut WriteBuf,
) -> anyhow::Result<()> {
    // Optional graceful-exit timer (driven by `--exit-after-secs`). Pinned once so the deadline is
    // anchored at session start; when `exit_after` is `None`, the corresponding select! branch is
    // guarded off and never polled.
    let exit_timer = ctx.exit_after.map(tokio::time::sleep);
    tokio::pin!(exit_timer);

    // Set once the exit-after timer fires: stop reading from the stream and instead apply only the
    // frames already buffered in `framed` (received and recorded, but not yet processed), so the
    // final-framebuffer checksum reflects exactly the recorded byte stream. See `--exit-after-secs`.
    let mut draining = false;

    'main_loop: loop {
        // Reset "filled" cursor prior to re-using the buffer.
        out.clear();
        let (frame, must_poll) = 'io_loop: loop {
            if draining {
                // Drain a single already-buffered complete frame (no socket read). When none
                // remain, every recorded frame has been applied and the session ends gracefully.
                match framed
                    .try_decode_buffered_frame(|src| ctx.session.find_frame_length(src, &ready_to_process))
                    .context("decode buffered frame")?
                {
                    Some(frame) => {
                        trace!(length = frame.len(), "Draining buffered frame");
                        let must_poll = ctx
                            .session
                            .process_frame(&frame, out, ready_to_process)
                            .context("process frame")?;
                        break 'io_loop (frame, must_poll);
                    }
                    None => break 'main_loop,
                }
            }

            tokio::select! {
                () = async { match exit_timer.as_mut().as_pin_mut() { Some(s) => s.await, None => core::future::pending().await } } => {
                    info!("exit-after timer fired; draining buffered frames then ending session");
                    draining = true;
                    continue 'io_loop;
                }
                result = framed.read_frame(|src| ctx.session.find_frame_length(src, &ready_to_process)) => {
                    if let Some(frame) = result.context("read frame")? {
                        trace!(length = frame.len(), "Frame received");

                        let must_poll = ctx.session.process_frame(&frame, out, ready_to_process).context("process frame")?;

                        break 'io_loop (frame, must_poll);
                    }
                }
                Some(result) = read_ard_avc_message_if_set(ctx.ard_avc_audio_session.as_mut()) => {
                    let outcome = result.context("failed to receive ARD AVC audio message")?;
                    let message = ArdAvcMessage {
                        bytes: outcome.bytes,
                        network_packet_size: outcome.network_packet_size,
                        is_rtp: outcome.is_rtp,
                        arrival_time: outcome.arrival_time,
                    };
                    let must_poll = ctx.session
                        .process_action(ArdAvcNewAudioPacketAction(message), out, ready_to_process)
                        .context("process ARD AVC new audio packet")?;

                    break 'io_loop (Bytes::new(), must_poll);
                }
                Some(result) = read_ard_avc_message_if_set(ctx.ard_avc_video_session.as_mut()) => {
                    let outcome = result.context("failed to receive ARD AVC video message")?;
                    let message = ArdAvcMessage {
                        bytes: outcome.bytes,
                        network_packet_size: outcome.network_packet_size,
                        is_rtp: outcome.is_rtp,
                        arrival_time: outcome.arrival_time,
                    };
                    let must_poll = ctx.session
                        .process_action(ArdAvcNewVideoPacketAction(message), out, ready_to_process)
                        .context("process ARD AVC new audio packet")?;

                    break 'io_loop (Bytes::new(), must_poll);
                }
                input_event = input_event_rx.recv() => {
                    let input_event = input_event.context("GUI is stopped")?;

                    let must_poll = match input_event {
                        UiEvent::WindowResize { width, height } => {
                            ctx.session
                                .process_action(SetDesktopSizeAction { width, height, flags: 0 }, out, ready_to_process)
                                .context("process set desktop size action")?
                        }
                        UiEvent::WindowClosed => {
                            break 'main_loop;
                        }
                        UiEvent::RedrawRequested => {
                            emit_whole_image_region(&ctx.session.ctx_mut().framebuffer, ctx.frontend_handle)
                                .context("emit whole image region")?;
                            continue 'io_loop;
                        }
                        UiEvent::Input(InputEvent::Key { is_down, key }) => {
                            ctx.session
                                .process_action(KeyAction { is_down, key }, out, ready_to_process)
                                .context("process key action")?
                        }
                        UiEvent::Input(InputEvent::PointerMoved { x, y }) => {
                            ctx.session
                                .process_action(MovePointerAction { x, y }, out, ready_to_process)
                                .context("process pointer move action")?
                        }
                        UiEvent::Input(InputEvent::MouseButton { is_down, button }) => {
                            ctx.session
                                .process_action(MouseButtonAction { is_down, button }, out, ready_to_process)
                                .context("process mouse button action")?
                        }
                        UiEvent::Input(InputEvent::MouseWheelLine { delta_line_x, delta_line_y}) => {
                            ctx.session
                                .process_action(MouseWheelAction { delta_line_x: delta_line_x * ctx.wheel_speed_factor, delta_line_y: delta_line_y * ctx.wheel_speed_factor}, out, ready_to_process)
                                .context("process mouse wheel action")?
                        }
                        UiEvent::Input(InputEvent::MouseWheelPixel { delta_pixel_x, delta_pixel_y, state}) => {
                            ctx.session
                                .process_action(TouchWheelAction { delta_pixel_x: delta_pixel_x * ctx.wheel_speed_factor, delta_pixel_y: delta_pixel_y * ctx.wheel_speed_factor, state }, out, ready_to_process)
                                .context("process touch wheel action")?
                        }
                        UiEvent::Clipboard(clipboard) => {
                            ctx.session
                                .process_action(CutTextActionExtended { clipboard }, out, ready_to_process)
                                .context("process clipboard pdu")?
                        }
                        UiEvent::FileDropped(path) => {
                            ctx.frontend_handle.emit_file_transfer_upload_file(path);
                            continue;
                        }
                        UiEvent::Chat(chat_event) => {
                            let action = match chat_event {
                                ChatUiEvent::Open => {
                                    ChatAction::Open
                                }
                                ChatUiEvent::Close => {
                                    ChatAction::Close
                                }
                                ChatUiEvent::Message(message) => {
                                    ChatAction::Message(message)
                                }
                            };

                            ctx.session
                                .process_action(action, out, ready_to_process)
                                .context("process chat action")?
                        }
                        UiEvent::ArdSessionVisibility { show, text } => {
                            ctx.session
                                .process_action(ArdSessionVisibilityAction { show, text }, out, ready_to_process)
                                .context("process ARD session visibility action")?
                        }
                        UiEvent::SetDisplay(display_id) => {
                            ctx.frontend_handle.emit_display_select_finish();
                            if ctx.session.ctx().current_display_id != display_id {
                                ctx.session
                                .process_action(ArdSetDisplayAction{ display_id }, out, ready_to_process).context("process display setting action")?
                            } else {
                                continue;
                            }
                        }
                        UiEvent::SelectDisplaysRequested => {
                            let mut available_displays = ctx.session
                            .ctx_mut()
                            .displays
                            .iter()
                            .map(|(k, v)| {
                                (
                                    *k,
                                    RemoteDisplay {
                                        width: v.width,
                                        height: v.height,
                                        scale_factor: v.scale_factor,
                                    },
                                )
                            })
                            .collect::<Vec<(u32, RemoteDisplay)>>();

                            available_displays.sort_by_key(|display| display.0);

                            ctx.frontend_handle.emit_select_display(available_displays);
                            continue;
                        }
                        UiEvent::FileTransferUi(event) => {
                            match event {
                                FileTransferUiEvent::Open => {
                                    ctx.session
                                        .process_action(
                                            FileTransferSessionOpenAction {
                                                fs_provider: Box::new(NativeFileSystemProvider),
                                                zip_archiver: Box::new(NativeZipArchiver {}),
                                            },
                                            out,
                                            ready_to_process,
                                        )
                                        .context("process a file transfer session open action")?
                                },
                                FileTransferUiEvent::Close => {
                                    ctx.session
                                        .process_action(FileTransferSessionEndAction, out, ready_to_process)
                                        .context("process a file transfer session close action")?
                                },
                                FileTransferUiEvent::ListDrives => {
                                    ctx.session
                                        .process_action(
                                            RequestDrivesAction,
                                            out,
                                            ready_to_process,
                                        )
                                        .context("process request drives action")?
                                },
                                FileTransferUiEvent::OpenDrive(drive) => {
                                    ctx.session
                                        .process_action(RequestDirectoryContentAction{ path: WinPathBuf::from(format!("{drive}:")) }, out, ready_to_process)
                                        .context("process request directory content action")?
                                }
                                FileTransferUiEvent::ChangeDirectory{parent, directory_name} => {
                                    let mut path = WinPathBuf::from(parent);
                                    path.push(directory_name);

                                    ctx.session
                                        .process_action(RequestDirectoryContentAction{ path }, out, ready_to_process)
                                        .context("process request directory content action")?
                                }
                                FileTransferUiEvent::ReloadCurrentDirectory(path) => {
                                    ctx.session
                                        .process_action(RequestDirectoryContentAction{ path: WinPathBuf::from(path) }, out, ready_to_process)
                                        .context("process request directory content action")?
                                }
                                FileTransferUiEvent::UploadItem{file_path, dst_path, compression} => {
                                    ctx.session
                                        .process_action(FileTransferUploadAction {
                                            path: WinPathBuf::from(file_path),
                                            dst_path: WinPathBuf::from(dst_path),
                                            compression,
                                            zip_archiver: Box::new(NativeZipArchiver {}),
                                        }, out, ready_to_process)
                                    .context("process file transfer upload file action")?
                                }
                                FileTransferUiEvent::DownloadFile{ parent, file_name, file_size, compression } => {
                                    let mut path = WinPathBuf::from(parent);
                                    path.push(&file_name);

                                    ctx.session
                                        .process_action(FileDownloadAction {
                                            path,
                                            file_size,
                                            compression,
                                        }, out, ready_to_process)
                                    .context("process file transfer upload file action")?
                                }
                                FileTransferUiEvent::DownloadDirectory{ parent, directory_name, compression } => {
                                    let mut path = WinPathBuf::from(parent);
                                    path.push(directory_name);

                                     ctx.session
                                        .process_action(DirectoryDownloadAction {
                                            path,
                                            compression,
                                        }, out, ready_to_process)
                                    .context("process file transfer upload file action")?
                                }
                                FileTransferUiEvent::CancelFileTransfer => {
                                    ctx.session
                                        .process_action(FileTransferAbortAction, out, ready_to_process)
                                        .context("process cancel file transfer action")?
                                }
                                FileTransferUiEvent::RenameItem{ path, name, new_name } => {
                                    let mut new_path = WinPathBuf::from(path.clone());
                                    let mut path = WinPathBuf::from(path);

                                    new_path.push(new_name);
                                    path.push(name);

                                    ctx.session
                                        .process_action(RenameRemoteItemAction { path, new_path, },
                                        out, ready_to_process)
                                    .context("process item rename action")?
                                }
                                FileTransferUiEvent::DeleteItem{ path, name } => {
                                    let mut path = WinPathBuf::from(path);
                                    path.push(name);

                                    ctx.session
                                        .process_action(DeleteRemoteFileAction { path },
                                        out, ready_to_process)
                                    .context("process file delete action")?
                                }
                                FileTransferUiEvent::CreateDirectory{ parent, directory_name } => {
                                    let mut path = WinPathBuf::from(parent);
                                    path.push(directory_name);

                                   ctx.session
                                        .process_action(CreateRemoteDirectoryAction { path },
                                        out, ready_to_process)
                                    .context("process directory create action")?
                                }
                            }
                        }
                    };

                    break 'io_loop (Bytes::new(), must_poll);
                }
                true = ft_need_to_send_file_chunk(&ctx.session) => {
                    let must_poll = ctx.session
                        .process_action(FileTransferSendNextChunkAction, out, ready_to_process)
                        .context("process send next file chunk action")?;

                    break 'io_loop (Bytes::new(), must_poll);
                }
            }
        };

        // Initial handling of any session event part enqueued during initialization.
        let flow = poll_session_events(ctx, &frame, out, must_poll)
            .await
            .context("handle session events")?;

        // Send all the payload produced by the session handlers.
        framed.write_all(out.filled()).await?;

        match flow {
            SessionFlow::Continue(token) => ready_to_process = token,
            SessionFlow::Terminate => break 'main_loop,
        }

        if ctx.frontend_handle.is_closed() {
            debug!("The frontend is closed, stopping VNC session immediately...");
            break 'main_loop;
        }
    }

    Ok(())
}

#[must_use]
enum SessionFlow {
    Continue(ReadyToProcess),
    Terminate,
}

async fn poll_session_events(
    ctx: &mut ActiveSessionCtx<'_>,
    _frame: &[u8],
    out: &mut WriteBuf,
    must_poll: MustPoll,
) -> anyhow::Result<SessionFlow> {
    let mut terminate = false;
    let mut image_regions = None;

    while let Some(event) = ctx.session.pop_event(&must_poll) {
        match event {
            SessionEvent::FramebufferSetResizing { enabled } => {
                ctx.frontend_handle.emit_window_resizable(enabled);
            }
            SessionEvent::FramebufferResized { width, height } => {
                ctx.frontend_handle.emit_resolution_change(width, height);
            }
            SessionEvent::FramebufferUpdated {
                top,
                left,
                width,
                height,
            } => {
                // Zero-width updates are explicitly ignored.
                if width == 0 {
                    continue;
                }

                let pixels = ctx.session.ctx_mut().framebuffer.sub_image_raw(
                    usize::from(left),
                    usize::from(top),
                    usize::from(width),
                    usize::from(height),
                );

                let width = NonZeroUsize::new(usize::from(width)).context("width is zero")?;
                let height = NonZeroUsize::new(usize::from(height)).context("height is zero")?;
                let pixels = PixelRegion::new(usize::from(left), usize::from(top), width, height, pixels)
                    .context("create pixel region")?;
                image_regions.get_or_insert_with(SmallVec::new).push(pixels);
            }
            SessionEvent::PointerIconRestored => {
                ctx.frontend_handle.emit_pointer_default();
            }
            SessionEvent::PointerHidden => {
                ctx.frontend_handle.emit_pointer_hidden();
            }
            SessionEvent::PointerIconChanged => {
                ctx.frontend_handle.emit_pointer_default();
                // TODO(#348): Implement software cursor rendering
            }
            SessionEvent::PointerMoved { x, y } => {
                ctx.frontend_handle.emit_pointer_position(f64::from(x), f64::from(y));
            }
            SessionEvent::Clipboard(clipboard) => {
                ctx.frontend_handle.emit_clipboard_update(clipboard);
            }
            SessionEvent::NewDisplaysAvailable => {
                let available_displays = ctx
                    .session
                    .ctx_mut()
                    .displays
                    .iter()
                    .map(|(k, v)| {
                        (
                            *k,
                            RemoteDisplay {
                                width: v.width,
                                height: v.height,
                                scale_factor: v.scale_factor,
                            },
                        )
                    })
                    .collect::<Vec<(u32, RemoteDisplay)>>();
                ctx.frontend_handle.emit_select_display(available_displays);
            }
            SessionEvent::Callback(callback) => {
                callback.call(&mut ctx.session, out).context("callback failure")?;
            }
            SessionEvent::Custom(event) => {
                handle_custom_session_event(event, ctx)
                    .await
                    .context("failed to handle custom event")?;
            }
            SessionEvent::Terminate => terminate = true,
            SessionEvent::FileTransfer(file_transfer_event) => match file_transfer_event {
                FileTransferEvent::SessionOpened => {
                    debug!("Opened file transfer session");
                    ctx.session.ctx_mut().file_transfer_available = true;
                }
                FileTransferEvent::NotAvailable => {
                    warn!("File transfer is not available");
                    ctx.session.ctx_mut().file_transfer_available = false;
                }
                FileTransferEvent::SessionEnded => {
                    debug!("Ended file transfer session");
                }
                FileTransferEvent::FileTransferStarted {
                    file_name: filename,
                    size,
                    kind,
                } => {
                    info!(filename=?filename, size = bytes_pretty_format(size), "Started file transfer");
                    ctx.session.ctx_mut().file_transfer_ctx = Some(FileTransferCtx {
                        filename,
                        size,
                        transferred_bytes: 0,
                        kind,
                    });
                }
                FileTransferEvent::TransferredChunk { size } => {
                    if let Some(file_transfer_ctx) = &mut ctx.session.ctx_mut().file_transfer_ctx {
                        file_transfer_ctx.transferred_bytes += size;

                        let filename = file_transfer_ctx.filename.as_str();
                        #[expect(
                            clippy::as_conversions,
                            reason = "there is no other way for getting a float from usize"
                        )]
                        let completeness =
                            (file_transfer_ctx.transferred_bytes as f32 / file_transfer_ctx.size as f32) * 100.0;

                        debug!("`{filename}` transfer progress: {completeness:.02}%",);
                        ctx.frontend_handle
                            .emit_file_transfer_status(FileTransferStatus::InProgress(completeness));
                    }
                }
                // The `winit` crate, which is used to dispatch events to the frontend, has an issue when processing
                // a large batch of events. When the event queue becomes overloaded, `winit` may fail to emit
                // all events to the handler and some events remains stuck in the queue.
                // This results in delayed event processing, where the application is always lagging behind the latest events.
                // The `EventLoop` struggles to catch up, and this state persists for the entire runtime of the application.
                // The corresponding issue in `winit` - https://github.com/rust-windowing/winit/issues/4096
                //
                // This issue is related to the delta file transfer, where the server sends many messages almost simultaneously,
                // flooding the event loop.
                // To resolve this, we emit a `DeltaChunk` event instead of `TransferredChunk` for delta packets.
                // This ensures that events will not overwhelm the event loop, because we don't emit any frontend events here.
                FileTransferEvent::DeltaTransfer { size } => {
                    if let Some(file_transfer_ctx) = &mut ctx.session.ctx_mut().file_transfer_ctx {
                        file_transfer_ctx.transferred_bytes += size;
                    }
                }
                FileTransferEvent::FileTransferFinished => {
                    let file_transfer_ctx = ctx
                        .session
                        .ctx_mut()
                        .file_transfer_ctx
                        .as_ref()
                        .context("FileTransferCtx should be present before FileTransferFinished event")?;

                    let filename = file_transfer_ctx.filename.as_str();
                    info!(?filename, "File transfer finished");

                    ctx.session.ctx_mut().file_transfer_ctx = None;

                    ctx.frontend_handle.emit_file_transfer_status(FileTransferStatus::Idle);

                    // After the file transfer ends, we need to send FramebufferUpdateRequest to the server,
                    // so it continues to send graphical updates.
                    request_framebuffer_full_update(&mut ctx.session, out)?;
                }
                FileTransferEvent::FileTransferFailed { error } => {
                    error!(?error, "File transfer finished with an error");

                    ctx.frontend_handle.emit_file_transfer_status(FileTransferStatus::Idle);

                    ctx.session.ctx_mut().file_transfer_ctx = None;

                    request_framebuffer_full_update(&mut ctx.session, out)?;
                }
                FileTransferEvent::ReceivedContent(content) => match content {
                    ContentType::DirectoryContent { path, entries } => {
                        let entries = entries
                            .into_iter()
                            .map(|entry| ironvnc_softbuffer::RemoteItem {
                                ty: match entry.ty {
                                    RemoteObjectType::Directory => ironvnc_softbuffer::RemoteItemType::Directory,
                                    RemoteObjectType::File => ironvnc_softbuffer::RemoteItemType::File,
                                },
                                creation_time: entry.creation_time,
                                access_time: entry.access_time,
                                write_time: entry.write_time,
                                size: entry.size,
                                name: entry.name,
                            })
                            .collect();

                        ctx.frontend_handle.emit_file_transfer_ui_content_update(
                            FileTransferContent::CurrentDirectory {
                                directory_path: path,
                                entries,
                            },
                        );
                    }
                    ContentType::DrivesContent(entries) => {
                        let entries = entries
                            .iter()
                            .map(|drive| RemoteDrive {
                                letter: drive.letter,
                                drive_type: match drive.drive_type {
                                    DriveType::Fixed => RemoteDriveType::Fixed,
                                    DriveType::Removable => RemoteDriveType::Removable,
                                    DriveType::CdRom => RemoteDriveType::CdRom,
                                    DriveType::Remote => RemoteDriveType::Remote,
                                },
                            })
                            .collect();

                        ctx.frontend_handle
                            .emit_file_transfer_ui_content_update(FileTransferContent::Drives { entries });
                    }
                    ContentType::ContentRequestError { error } => {
                        error!(?error, "Error happened during a content request");
                    }
                },
                FileTransferEvent::CommandResponse { command, item, status } => {
                    info!(?status, path=?item, ?command, "Server sent command response");
                }
            },
            SessionEvent::Chat(chat_event) => match chat_event {
                ChatEvent::Open => {
                    ctx.frontend_handle.emit_chat_open();
                }
                ChatEvent::Message(message) => {
                    ctx.frontend_handle.emit_chat_message(message);
                }
                ChatEvent::Finish => {
                    ctx.frontend_handle.emit_chat_finish();
                }
            },
        }
    }

    // Send the accumulated updates.
    if let Some(image_regions) = image_regions {
        ctx.frontend_handle.emit_framebuffer_update(image_regions);
    }

    if terminate {
        Ok(SessionFlow::Terminate)
    } else {
        Ok(SessionFlow::Continue(ctx.session.poll_end(must_poll)))
    }
}

async fn handle_custom_session_event(event: Extension, ctx: &mut ActiveSessionCtx<'_>) -> anyhow::Result<()> {
    match event.type_id() {
        id if id == TypeId::of::<ArdAvcEvent>() => {
            let Some(ard_avc_event) = event.downcast::<ArdAvcEvent>() else {
                unreachable!();
            };

            match ard_avc_event {
                ArdAvcEvent::ArdAvcSessionOpen(ArdAvcSessionOpen {
                    audio_port,
                    audio_send_master_key,
                    audio_recv_master_key,
                    video_port,
                    video_send_master_key,
                    video_recv_master_key,
                }) => {
                    info!("Starting ARD AVC session");
                    let ard_avc_audio = ArdAvcIoSession::new(
                        audio_port,
                        ctx.host.as_str(),
                        audio_send_master_key,
                        audio_recv_master_key,
                    )
                    .await
                    .context("failed to setup ARD AVC audio session")?;

                    let ard_avc_video = ArdAvcIoSession::new(
                        video_port,
                        ctx.host.as_str(),
                        video_send_master_key,
                        video_recv_master_key,
                    )
                    .await
                    .context("failed to setup ARD AVC video session")?;

                    ctx.ard_avc_audio_session = Some(Box::new(ard_avc_audio));
                    ctx.ard_avc_video_session = Some(Box::new(ard_avc_video));
                }
                ArdAvcEvent::ArdAvcSessionClosed => {
                    info!("Stopping ARD AVC UDP servers");
                    ctx.ard_avc_audio_session = None;
                    ctx.ard_avc_video_session = None;
                }
                ArdAvcEvent::ArdAvcAudioRtcpResponse(audio_response) => {
                    if let Some(ref mut ard_avc_audio_session) = ctx.ard_avc_audio_session {
                        ard_avc_audio_session
                            .send_rtcp(&audio_response)
                            .await
                            .context("failed to send RTCP audio response")?;
                    } else {
                        warn!(
                            "Attempted to send ARD AVC audio response, but no active AVC client is present; response dropped."
                        );
                    }
                }
                ArdAvcEvent::ArdAvcVideoRtcpResponse(video_response) => {
                    if let Some(ref mut ard_avc_video_session) = ctx.ard_avc_video_session {
                        ard_avc_video_session
                            .send_rtcp(&video_response)
                            .await
                            .context("failed to send RTCP video response")?;
                    } else {
                        warn!(
                            "Attempted to send ARD AVC video response, but no active AVC client is present; response dropped."
                        );
                    }
                }
            }
        }
        _ => {}
    };

    Ok(())
}

fn emit_whole_image_region(framebuffer: &Framebuffer, frontend_handle: &FrontendHandle) -> anyhow::Result<()> {
    let pixels = framebuffer.as_native_bytes().to_vec();
    let width = NonZeroUsize::new(framebuffer.width()).context("framebuffer width is zero")?;
    let height = NonZeroUsize::new(framebuffer.height()).context("framebuffer height is zero")?;
    let region = PixelRegion::new(0, 0, width, height, pixels).context("create pixel region for whole Framebuffer")?;

    frontend_handle.emit_single_pixel_region_update(region);

    Ok(())
}

// It's async only to be used inside the `select!` statement.
async fn ft_need_to_send_file_chunk(session: &Session) -> bool {
    session
        .ctx()
        .file_transfer_ctx
        .as_ref()
        .is_some_and(|file_transfer_ctx| file_transfer_ctx.kind == FileTransferKind::Upload)
}

async fn read_ard_avc_message_if_set(
    ard_avc_server: Option<&mut Box<ArdAvcIoSession>>,
) -> Option<anyhow::Result<ArdAvcSessionReadOutcome>> {
    match ard_avc_server {
        Some(ard_avc_server) => Some(ard_avc_server.read_message().await),
        None => None,
    }
}

fn request_framebuffer_full_update(session: &mut Session, out: &mut WriteBuf) -> anyhow::Result<()> {
    FramebufferUpdateRequest {
        incremental: false,
        x_position: 0,
        y_position: 0,
        width: cast_int!(
            session.ctx().framebuffer.width(),
            FramebufferUpdateRequest::NAME,
            "width"
        )?,
        height: cast_int!(
            session.ctx().framebuffer.height(),
            FramebufferUpdateRequest::NAME,
            "height"
        )?,
    }
    .encode_buf(out)
    .context("framebuffer update request")?;

    Ok(())
}

fn bytes_pretty_format(bytes: usize) -> String {
    #[expect(
        clippy::as_conversions,
        reason = "there is no other way for getting a float from usize"
    )]
    let mut bytes = bytes as f64;

    let mut out = String::new();
    for unit in ["B", "kiB", "MiB", "GiB"] {
        if bytes < 1024.0 {
            out = format!("{bytes:.1} {unit}");
            break;
        }

        bytes /= 1024.0;
    }

    out
}
