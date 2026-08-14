use core::num::NonZeroUsize;

use anyhow::{Context as _, anyhow, bail};
use bytes::Bytes;
use ironard_avc_pdu::{
    ARD_AVC_KEY_SIZE, ArdAvc, ArdAvcMediaStreamAnswer, ArdAvcMediaStreamAnswerFlags, ArdAvcServerMediaStreamError,
    ArdAvcServerSettings, ArdAvcSettingsResponse, ArdAvcSettingsResponseFlags, ArdAvcSettingsVideoFlags, MediaBlob,
    MediaStreamConfiguration, StreamConfiguration, StreamType,
};
use ironvnc_compression::zlib::{DecompressionConfig, Decompressor};
use ironvnc_core::{Decode as _, Encode as _, EncodingId, RectangleHeader, Secret, VncRand, VncSlice, WriteBuf};
use ironvnc_session::{
    Extension, Session, SessionAction, SessionCtx, SessionEvent, SessionPreset, SessionResult, SetDesktopSizeAction,
    make_action_handler, make_rectangle_handler,
};
use prost::Message as _;
use time::OffsetDateTime;
use tracing::{debug, error, warn};
use uuid::Uuid;

use crate::clock::Clock;
use crate::hevc_video_decoder::{HevcVideoDecoder, VideoDecoderConfig, create_hevc_video_decoder};
use crate::media_session::{AvcMediaSession, MediaType};
use crate::media_stream_negotiation::{MediaStream, make_audio_offer, make_video_offer};
use crate::utils::{extract_rtcp_ssrc, extract_rtp_ssrc, generate_ssrcs};
use crate::video::video_handle::VideoReceiver;

pub(crate) struct ArdAvcClock(pub(crate) Box<dyn Clock>);
pub(crate) struct ArdAvcRand(pub(crate) Box<dyn VncRand>);

type HevcDecoderFactoryFn<T> = Box<dyn FnOnce(VideoDecoderConfig) -> SessionResult<Box<T>> + Send + Sync>;
struct HevcDecoderFactory<T: HevcVideoDecoder>(HevcDecoderFactoryFn<T>);

type RegisterCallbacks = Box<dyn FnOnce(&mut Session) + Send + Sync>;

const MAX_NEGOTIATOR_MEDIA_BLOB_SIZE: usize = 1024 * 1024;

pub struct ArdAvcPreset {
    rand: Option<Box<dyn VncRand>>,
    clock: Option<Box<dyn Clock>>,
    register_callbacks: Option<RegisterCallbacks>,
}

impl ArdAvcPreset {
    /// Creates a new `ArdAvcPreset` that uses the platform-specific HEVC decoder.
    ///
    /// On macOS, this uses the VideoToolbox-based decoder. On other platforms,
    /// HEVC decoding is not available and session setup will fail when AVC video is negotiated.
    pub fn new_with_platform_hevc_decoder(rand: Box<dyn VncRand>) -> Self {
        Self::new_with_custom_hevc_decoder(rand, |config: VideoDecoderConfig| {
            let decoder = create_hevc_video_decoder(config)?;
            Ok(Box::new(decoder))
        })
    }

    /// Creates a new `ArdAvcPreset` with a custom HEVC decoder factory.
    ///
    /// This is primarily intended for testing, where a dummy decoder can be provided
    /// instead of the platform-specific one.
    pub fn new_with_custom_hevc_decoder<T: HevcVideoDecoder + 'static>(
        rand: Box<dyn VncRand>,
        factory: impl FnOnce(VideoDecoderConfig) -> SessionResult<Box<T>> + Send + Sync + 'static,
    ) -> Self {
        Self {
            rand: Some(rand),
            clock: None,
            register_callbacks: Some(Box::new(move |session| {
                session
                    .ctx_mut()
                    .extensions
                    .insert(HevcDecoderFactory::<T>(Box::new(factory)));
                session.register_rectangle_handler(make_rectangle_handler((EncodingId::ARD_AVC, on_avc_message::<T>)));
                session.register_action_handler(make_action_handler(on_ard_avc_new_audio_packet));
                session.register_action_handler(make_action_handler(on_ard_avc_new_video_packet::<T>));
                session.register_action_handler(make_action_handler(on_set_desktop_size::<T>));
            })),
        }
    }

    #[cfg(feature = "internal")]
    #[must_use]
    pub fn with_clock(mut self, clock: Box<dyn Clock>) -> Self {
        self.clock = Some(clock);
        self
    }
}

impl SessionPreset for ArdAvcPreset {
    fn apply(&mut self, session: &mut Session) -> SessionResult<()> {
        session.ctx_mut().extensions.insert(ArdAvcRand(
            self.rand
                .take()
                .expect("rand is always present as enforced by the ArdAvcPreset"),
        ));

        if let Some(clock) = self.clock.take() {
            session.ctx_mut().extensions.insert(ArdAvcClock(clock));
        };

        let register = self
            .register_callbacks
            .take()
            .expect("register_decoder_support is always present as enforced by ArdAvcPreset constructors");
        register(session);

        Ok(())
    }
}

#[derive(Debug, PartialEq)]
pub struct ArdAvcSessionOpen {
    /// A UDP port to which the server is going to send audio updates.
    pub audio_port: u16,
    pub audio_send_master_key: Secret<[u8; 46]>,
    pub audio_recv_master_key: Secret<[u8; 46]>,
    /// A UDP port to which the server is going to send video updates.
    pub video_port: u16,
    pub video_send_master_key: Secret<[u8; 46]>,
    pub video_recv_master_key: Secret<[u8; 46]>,
}

#[derive(Debug, Clone)]
pub struct ArdAvcMessage {
    pub bytes: Bytes,
    pub network_packet_size: usize,
    pub is_rtp: bool,
    pub arrival_time: OffsetDateTime,
}

#[derive(Debug)]
pub enum ArdAvcEvent {
    /// A start request of ARD AVC session.
    ArdAvcSessionOpen(ArdAvcSessionOpen),
    /// A stop request of ARD AVC session.
    ArdAvcSessionClosed,
    /// An audio response message needs to be sent to the server.
    ArdAvcAudioRtcpResponse(Vec<u8>),
    /// A video response message needs to be sent to the server.
    ArdAvcVideoRtcpResponse(Vec<u8>),
}

#[expect(dead_code, reason = "to be used")]
#[derive(Debug)]
struct ArdAvcCtx {
    display_count: NonZeroUsize,
    audio_port: u16,
    audio_encryption_key_viewer_server: Secret<[u8; ARD_AVC_KEY_SIZE]>,
    audio_encryption_key_server_viewer: Secret<[u8; ARD_AVC_KEY_SIZE]>,
    audio_local_ssrc: u32,
    video_port: u16,
    video_encryption_key_viewer_server: Secret<[u8; ARD_AVC_KEY_SIZE]>,
    video_encryption_key_server_viewer: Secret<[u8; ARD_AVC_KEY_SIZE]>,
    supports_60_fps: bool,
    video_local_ssrc: u32,
}

fn on_avc_message<T: HevcVideoDecoder + 'static>(
    ctx: &mut SessionCtx,
    _: RectangleHeader,
    payload: &[u8],
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let avc = ArdAvc::decode(payload)?;

    match avc {
        ArdAvc::Settings(settings) => {
            debug!(?settings);
            let avc_ctx = handle_avc_settings(settings, ctx, out)?;
            ctx.extensions.insert(avc_ctx);
        }
        ArdAvc::AnswerMessage(answer) => {
            debug!(?answer, "ARD AVC answering message");

            let avc_ctx = ctx
                .extensions
                .remove::<ArdAvcCtx>()
                .context("received ArdAvcAnswerMessage without ArdAvcServerSettings before")?;

            let media_stream_configuration = handle_avc_media_stream_answer(answer, avc_ctx.video_local_ssrc)?;

            ctx.event_queue
                .enqueue(SessionEvent::Custom(Extension::new(ArdAvcEvent::ArdAvcSessionOpen(
                    ArdAvcSessionOpen {
                        audio_port: avc_ctx.audio_port,
                        audio_send_master_key: avc_ctx.audio_encryption_key_viewer_server,
                        audio_recv_master_key: avc_ctx.audio_encryption_key_server_viewer,
                        video_port: avc_ctx.video_port,
                        video_send_master_key: avc_ctx.video_encryption_key_viewer_server,
                        video_recv_master_key: avc_ctx.video_encryption_key_server_viewer,
                    },
                ))));

            let StreamConfiguration::Video(video) = media_stream_configuration.stream_configuration;

            let decoder = {
                let framebuffer_width: u16 = ctx.framebuffer.width().try_into().context("target width is too big")?;
                let framebuffer_height: u16 = ctx
                    .framebuffer
                    .height()
                    .try_into()
                    .context("target height is too big")?;

                debug!(
                    ?framebuffer_width,
                    ?framebuffer_height,
                    "Initializing HEVC video decoder"
                );
                let config = VideoDecoderConfig {
                    tiles_per_frame: video.tiles_per_frame,
                    feature_string: video.rx_codec_feature_list_string.clone(),
                    target_surface_width: framebuffer_width,
                    target_surface_height: framebuffer_height,
                    pixel_layout: ctx.framebuffer.pixel_layout(),
                };

                let factory = ctx
                    .extensions
                    .remove::<HevcDecoderFactory<T>>()
                    .context("HEVC decoder factory is not available")?;
                factory.0(config).context("failed to create HEVC decoder")?
            };

            // INVARIANTS:
            // - `remote_ssrc + tiles_per_frame` is guaranteed to be <= u32::MAX
            //   due to the prior check in `MediaStreamConfiguration::new` method.
            // - `local_ssrc + tiles_per_frame` is guaranteed to be <= u32::MAX
            //   due to the check in `generate_ssrcs` function.
            let video_handler = VideoReceiver::new(
                media_stream_configuration.local_ssrc,
                media_stream_configuration.remote_ssrc,
                video,
                decoder,
            );

            let video_handler = if let Some(clock) = ctx.extensions.remove::<ArdAvcClock>().map(|c| c.0) {
                video_handler.with_clock(clock)
            } else {
                video_handler
            };

            let video_session = ArdAvcVideoSession { video_handler };
            let audio_session = ArdAvcAudioSession(AvcMediaSession::new(
                // TODO: parse SSRC from the audio stream config
                media_stream_configuration.local_ssrc,
                media_stream_configuration.remote_ssrc,
                MediaType::Audio,
            ));
            ctx.extensions.insert(audio_session);
            ctx.extensions.insert(video_session);
        }
        ArdAvc::MediaStreamError(ArdAvcServerMediaStreamError {
            message_flags, // If 1, it means there is already an ARD AVC session on the server.
            error_type,
            error_subcode,
        }) => {
            error!(
                ?message_flags,
                ?error_type,
                ?error_subcode,
                "ARD server sent a media stream error"
            );
            ctx.event_queue
                .enqueue(SessionEvent::Custom(Extension::new(ArdAvcEvent::ArdAvcSessionClosed)));

            // Remove AVC session extensions if there are.
            ctx.extensions.remove::<ArdAvcVideoSession<T>>();
            ctx.extensions.remove::<ArdAvcAudioSession>();
        }
    }

    Ok(())
}

fn handle_avc_settings(
    settings: ArdAvcServerSettings,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<ArdAvcCtx> {
    debug!(?settings, "Received");

    let mut displays_count = 1;
    if settings
        .video2_flags
        .contains(ArdAvcSettingsVideoFlags::VIDEO_SUPPORTED)
    {
        debug!("ARD server supports two displays");
        displays_count += 1;
    }
    debug!(audio_stream_udp_port = ?settings.audio_port, video_stream1_udp_port = ?settings.video_port, ?displays_count);

    let session_id = Uuid::new_v4();

    let rand = ctx
        .extensions
        .get_mut::<ArdAvcRand>()
        .expect("ArdAvcRand is always presented as enforced by ArdAvcPreset");

    let mut audio_encryption_key_viewer_server = Secret::new([0; ARD_AVC_KEY_SIZE]);
    rand.0.fill_bytes(audio_encryption_key_viewer_server.as_mut());

    let mut audio_encryption_key_server_viewer = Secret::new([0; ARD_AVC_KEY_SIZE]);
    rand.0.fill_bytes(audio_encryption_key_server_viewer.as_mut());

    let mut video_encryption_key_viewer_server = Secret::new([0; ARD_AVC_KEY_SIZE]);
    rand.0.fill_bytes(video_encryption_key_viewer_server.as_mut());

    let mut video_encryption_key_server_viewer = Secret::new([0; ARD_AVC_KEY_SIZE]);
    rand.0.fill_bytes(video_encryption_key_server_viewer.as_mut());

    let audio_call_id = Uuid::new_v4();
    let video_call_id = Uuid::new_v4();

    let (audio_local_ssrc, video_local_ssrc) = generate_ssrcs(rand, MediaBlob::VIDEO_BLOB_TILES_PER_FRAME);

    let mut buffer = WriteBuf::new();

    let video_stream_1_offer = make_video_offer(video_call_id, video_local_ssrc, &mut buffer).map(VncSlice::from)?;
    buffer.clear();

    let audio_stream_offer = make_audio_offer(audio_call_id, audio_local_ssrc, &mut buffer).map(VncSlice::from)?;

    let response = ArdAvcSettingsResponse {
        unknown: 0x03, // the ARD viewer set it to this value unconditionally.
        flags: ArdAvcSettingsResponseFlags::ENABLE_60_FPS | ArdAvcSettingsResponseFlags::APPLE_REMOTE_DESKTOP_CLIENT,
        session_id,
        audio_encryption_key_viewer_server,
        audio_encryption_key_server_viewer,
        audio_stream_offer,
        video_encryption_key_viewer_server,
        video_encryption_key_server_viewer,
        video_stream_1_offer,
    };

    response.encode_buf(out)?;

    let avc_ctx = ArdAvcCtx {
        display_count: NonZeroUsize::new(displays_count).expect("at least 1 display is always available"),
        audio_port: settings.audio_port,
        audio_encryption_key_viewer_server: response.audio_encryption_key_viewer_server,
        audio_encryption_key_server_viewer: response.audio_encryption_key_server_viewer,
        audio_local_ssrc,
        video_port: settings.video_port,
        video_encryption_key_viewer_server: response.video_encryption_key_viewer_server,
        video_encryption_key_server_viewer: response.video_encryption_key_server_viewer,
        supports_60_fps: true,
        video_local_ssrc,
    };

    Ok(avc_ctx)
}

fn handle_avc_media_stream_answer(
    answer: ArdAvcMediaStreamAnswer<'_>,
    video_local_ssrc: u32,
) -> SessionResult<MediaStreamConfiguration> {
    let video_media_stream = MediaStream::from_bytes(&answer.video_stream)?;

    let mut video_negotiator_media_blob = WriteBuf::new();
    let mut zlib_decompressor = Decompressor::new(
        DecompressionConfig::default()
            .with_header()
            .with_max_output_size(MAX_NEGOTIATOR_MEDIA_BLOB_SIZE),
    );
    zlib_decompressor
        .decompress(
            video_media_stream.negotiator_media_blob.as_slice(),
            &mut video_negotiator_media_blob,
        )
        .context("failed to decompress video stream negotiator media blob")?;

    let video_media_blob = MediaBlob::decode(video_negotiator_media_blob.filled())
        .map_err(|err| anyhow!("failed to decode video stream negotiator media blob: {err}"))?;

    if video_media_blob
        .video_settings
        .as_ref()
        .is_some_and(|video_settings| video_settings.fec_enabled())
    {
        warn!("Server reported RTP FEC is enabled, but we don't support it");
    }

    let video_supports_60_fps = if answer.version > 1 {
        answer
            .message_flags
            .contains(ArdAvcMediaStreamAnswerFlags::VIDEO_SUPPORTS_60FPS)
    } else {
        // If the message version is below 2, assume 60 FPS for video stream
        true
    };

    let video_stream_configuration = MediaStreamConfiguration::new(
        video_media_blob,
        StreamType::Video {
            support_60_fps: video_supports_60_fps,
        },
        video_local_ssrc,
    )?;

    debug!("Video stream configuration: {video_stream_configuration:#?}");

    Ok(video_stream_configuration)
}

struct ArdAvcAudioSession(AvcMediaSession);

#[derive(Clone)]
pub struct ArdAvcNewAudioPacketAction(pub ArdAvcMessage);
impl SessionAction for ArdAvcNewAudioPacketAction {}

fn on_ard_avc_new_audio_packet(action: ArdAvcNewAudioPacketAction, ctx: &mut SessionCtx) -> SessionResult<()> {
    let Some(audio_session) = ctx.extensions.get_mut::<ArdAvcAudioSession>() else {
        bail!("received new ARD AVC audio packet, but audio session is not present");
    };

    let bytes = action.0.bytes;
    let arrival_time = action.0.arrival_time;
    let network_packet_size = action.0.network_packet_size;

    if action.0.is_rtp {
        let packet_ssrc = extract_rtp_ssrc(&bytes).context("failed to extract the SSRC from an audio RTP packet")?;

        if audio_session.0.remote_ssrc() != packet_ssrc {
            // Ignore the RTP packet with an unknown SSRC.
            return Ok(());
        }

        let result = audio_session
            .0
            .process_rtp(bytes, network_packet_size, arrival_time)
            .context("failed to handle RTP audio packet");

        match result {
            Ok(Some(_rtp)) => {
                // TODO: Handle RTP audio packet
                Ok(())
            }
            Ok(None) => {
                // RTP packet was invalid. Ignore it.
                Ok(())
            }
            Err(err) => Err(err),
        }
    } else {
        let ssrc = extract_rtcp_ssrc(&bytes).context("failed to extract the SSRC from an audio RTCP packet")?;

        if audio_session.0.remote_ssrc() != ssrc {
            // Ignore the RTCP packet with an unknown SSRC.
            return Ok(());
        }

        audio_session
            .0
            .process_rtcp(&mut ctx.event_queue, bytes, arrival_time)
            .context("failed to handle RTCP audio packet")?;

        // TODO: Handle RTCP audio packets

        Ok(())
    }
}

#[cfg(feature = "internal")]
pub struct ArdAvcVideoSession<T: HevcVideoDecoder> {
    pub video_handler: VideoReceiver<T>,
}

#[cfg(not(feature = "internal"))]
struct ArdAvcVideoSession<T: HevcVideoDecoder> {
    video_handler: VideoReceiver<T>,
}

#[derive(Clone)]
pub struct ArdAvcNewVideoPacketAction(pub ArdAvcMessage);
impl SessionAction for ArdAvcNewVideoPacketAction {}

fn on_ard_avc_new_video_packet<T: HevcVideoDecoder + 'static>(
    action: ArdAvcNewVideoPacketAction,
    ctx: &mut SessionCtx,
) -> SessionResult<()> {
    let Some(video_session) = ctx.extensions.get_mut::<ArdAvcVideoSession<T>>() else {
        bail!("received new ARD AVC video packet, but video session is not present");
    };

    let bytes = action.0.bytes;
    let arrival_time = action.0.arrival_time;
    let network_packet_size = action.0.network_packet_size;

    if action.0.is_rtp {
        let packet_ssrc = extract_rtp_ssrc(&bytes).context("failed to extract the SSRC from a video RTP packet")?;

        // TODO: Do we need to reject the RTP packet with an unknown SSRC?
        // `AvcMediaSession::process_rtp` has a logic for RTP reinit, when recv has started
        // that is based on SSRC change. This check makes the reinit logic unreachable.
        let Some(media_session) = video_session.video_handler.media_session_mut(packet_ssrc) else {
            // Ignore the RTP packet with an unknown SSRC.
            return Ok(());
        };

        let result = media_session
            .process_rtp(bytes, network_packet_size, arrival_time)
            .context("failed to process RTP video packet");

        match result {
            Ok(Some(rtp)) => video_session
                .video_handler
                .handle(&mut ctx.event_queue, rtp, &mut ctx.framebuffer)
                .context("failed to handle RTP video packet"),
            Ok(None) => {
                // RTP packet was invalid. Ignore it.
                Ok(())
            }
            Err(err) => Err(err),
        }
    } else {
        let ssrc = extract_rtcp_ssrc(&bytes).context("failed to extract the SSRC from a video RTCP packet")?;

        let Some(media_session) = video_session.video_handler.media_session_mut(ssrc) else {
            // Ignore the RTCP packet with an unknown SSRC.
            return Ok(());
        };

        media_session
            .process_rtcp(&mut ctx.event_queue, bytes, arrival_time)
            .context("failed to handle RTCP video packet")?;

        Ok(())
    }
}

fn on_set_desktop_size<T: HevcVideoDecoder + 'static>(
    SetDesktopSizeAction { width, height, .. }: SetDesktopSizeAction,
    ctx: &mut SessionCtx,
    _: &mut WriteBuf,
) -> SessionResult<()> {
    let Some(video_session) = ctx.extensions.get_mut::<ArdAvcVideoSession<T>>() else {
        return Ok(());
    };

    video_session
        .video_handler
        .reset_session_resolution(width, height)
        .context("failed to reset session resolution")
}
