use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;

pub use bandwidth::BandwidthConfiguration;
use bandwidth::new_bandwidth_configurations;
use ironvnc_core::{Error, ErrorContext};
pub use screen::HdrModes;
use screen::ScreenConfiguration;

use crate::proto::{MediaBlob, VideoSettings};

mod bandwidth;
mod screen;
mod video_rule_collections;

const DEFAULT_FRAME_RATE: u8 = 30;

/// INVARIANT: tiles per frame value is in range [1; 8].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TilesPerFrame(u8);

impl TilesPerFrame {
    pub fn new(tiles_per_frame: u32) -> Result<Self, Error> {
        if !(1..=8).contains(&tiles_per_frame) {
            return Err(Error::Other {
                context: ErrorContext::new("tiles per frame must be in the range [1; 8]")
                    .with_reason(format!("got {tiles_per_frame}")),
            });
        }
        #[expect(clippy::as_conversions, reason = "`tiles_per_frame` is in [1; 8] range`")]
        Ok(Self(tiles_per_frame as u8))
    }
}

impl From<TilesPerFrame> for u8 {
    fn from(value: TilesPerFrame) -> Self {
        value.0
    }
}

impl From<TilesPerFrame> for u16 {
    fn from(value: TilesPerFrame) -> Self {
        u16::from(value.0)
    }
}

impl From<TilesPerFrame> for u32 {
    fn from(value: TilesPerFrame) -> Self {
        u32::from(value.0)
    }
}

impl From<TilesPerFrame> for usize {
    fn from(value: TilesPerFrame) -> Self {
        usize::from(value.0)
    }
}

impl PartialEq<u8> for TilesPerFrame {
    fn eq(&self, other: &u8) -> bool {
        self.0 == *other
    }
}

impl PartialEq<TilesPerFrame> for u8 {
    fn eq(&self, other: &TilesPerFrame) -> bool {
        self == &other.0
    }
}

impl PartialOrd<u8> for TilesPerFrame {
    fn partial_cmp(&self, other: &u8) -> Option<Ordering> {
        self.0.partial_cmp(other)
    }
}

impl PartialOrd<TilesPerFrame> for u8 {
    fn partial_cmp(&self, other: &TilesPerFrame) -> Option<Ordering> {
        self.partial_cmp(&other.0)
    }
}

impl Default for TilesPerFrame {
    fn default() -> Self {
        TilesPerFrame(1)
    }
}

/// Local configuration.
pub struct LocalConfiguration {
    pub black_frame_on_clear_screen_enabled: bool,
    pub tiles_per_frame: TilesPerFrame,
    pub fec_enabled: bool,
    pub rtx_enabled: bool,
}

impl Default for LocalConfiguration {
    fn default() -> Self {
        Self {
            black_frame_on_clear_screen_enabled: true,
            tiles_per_frame: TilesPerFrame::new(4).expect("4 is a valid value for tiles per frame"),
            fec_enabled: false,
            rtx_enabled: false,
        }
    }
}

/// Helper structure used to pass some configuration from specific stream configuration to [`MediaStreamConfiguration`].
#[derive(Debug, Default)]
struct AdditionalConfiguration {
    pub remote_ssrc: u32,
    pub payload_type: u32,
}

/// Video stream configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoStreamConfiguration {
    pub video_hdr_mode: HdrModes,
    pub frame_rate: u8,
    pub custom_width: u32,
    pub custom_height: u32,
    pub pixel_format: u32,
    pub tiles_per_frame: TilesPerFrame,
    pub ltrp_enabled: bool,
    pub fec_enabled: bool,
    pub rtx_enabled: bool,
    pub tx_codec_type: u32,
    pub rx_codec_type: u32,
    pub tx_codec_feature_list_string: String,
    pub rx_codec_feature_list_string: String,
    pub tx_max_bitrate: u32,
    pub tx_min_bitrate: u32,
    pub rx_max_bitrate: u32,
    pub rx_min_bitrate: u32,
    pub enable_cvo: bool,
    pub cvo_extension_id: u32,
    pub key_frame_interval: u32,
    pub is_video_protected: bool,
    pub video_resolution: u32,
    pub remote_video_initial_orientation: u8,
    pub should_send_black_frames_on_clear_screen: bool,
}

impl VideoStreamConfiguration {
    // TODO: Decode PixelFormat from the u32 value.
    const _VIDEO_STREAM_MODE: u8 = 4;
    const _CONNECTION_TYPE: u8 = 7;
    const _OPERATING_MODE: u8 = 9;
    const _BITRATE_ARBITER_MODE: u8 = 5;
    const _TRANSPORT_PROTOCOL_TYPE: u8 = 1;
    const PREFERRED_CLIENT_CODEC: u32 = 102;
    pub const DEFAULT_PIXEL_FORMAT: u32 = 875704438;
    pub const MAX_BANDWIDTH: u32 = 60000000;
    pub const MIN_BANDWIDTH: u32 = 20000000;

    /// Creates new configuration specific for video stream.
    fn new(screen_settings: VideoSettings, supports_60_fps: bool) -> Result<(Self, AdditionalConfiguration), Error> {
        let screen_configuration = ScreenConfiguration::setup_screen(&screen_settings, LocalConfiguration::default())?;

        let video_rules = screen_configuration.video_rule_collections.find_best_video_rules()?;
        let best_rule = video_rules.first().expect("per invariant: always `Some`");

        let payload = best_rule.payload;
        let frame_rate = if supports_60_fps { 60 } else { 30 };

        let custom_width = if screen_configuration.custom_video_width != 0 {
            screen_configuration.custom_video_width
        } else {
            best_rule.width
        };

        let custom_height = if screen_configuration.custom_video_height != 0 {
            screen_configuration.custom_video_height
        } else {
            best_rule.height
        };

        let codec_type = payload_to_codec_type(payload).unwrap_or(0);

        let client_codec_type = u32::from(codec_type == Self::PREFERRED_CLIENT_CODEC);

        let Some(feature_list_string) = screen_configuration.feature_strings.get(&payload) else {
            return Err(Error::Other {
                context: ErrorContext::new("missing feature string for payload")
                    .with_reason(format!("payload = {payload}")),
            });
        };

        let additional_info = AdditionalConfiguration {
            remote_ssrc: screen_settings.rtp_ssrc,
            payload_type: payload,
        };

        Ok((
            Self {
                video_hdr_mode: pick_best_hdr_mode(screen_configuration.hdr_modes)?,
                tx_codec_feature_list_string: feature_list_string.clone(),
                rx_codec_feature_list_string: feature_list_string.clone(),
                frame_rate,
                custom_width,
                custom_height,
                pixel_format: Self::DEFAULT_PIXEL_FORMAT,
                tiles_per_frame: screen_configuration.tiles_per_frame,
                ltrp_enabled: screen_configuration.ltrp_enabled,
                fec_enabled: screen_configuration.fec_enabled,
                rtx_enabled: screen_configuration.rtx_enabled,
                tx_codec_type: client_codec_type,
                rx_codec_type: client_codec_type,
                tx_max_bitrate: Self::MAX_BANDWIDTH,
                tx_min_bitrate: Self::MIN_BANDWIDTH,
                rx_max_bitrate: Self::MAX_BANDWIDTH,
                rx_min_bitrate: Self::MIN_BANDWIDTH,
                enable_cvo: false,
                cvo_extension_id: 0,
                key_frame_interval: 0,
                is_video_protected: false,
                video_resolution: 12,
                remote_video_initial_orientation: 3,
                should_send_black_frames_on_clear_screen: screen_configuration.black_frame_on_clear_screen_enabled,
            },
            additional_info,
        ))
    }

    /// Checks whether the configuration is valid.
    fn check_validity(&self) -> Result<(), Error> {
        if self.tx_codec_type > 1 || self.rx_codec_type > 1 {
            return Err(Error::Other {
                context: ErrorContext::new("tx/rx codec type is invalid").with_reason(format!(
                    "tx_codec_type = {}, rx_codec_type = {}",
                    self.tx_codec_type, self.rx_codec_type
                )),
            });
        }

        if self.frame_rate == 0 {
            return Err(Error::Other {
                context: ErrorContext::new("frame rate cannot be 0"),
            });
        }

        if self.enable_cvo && !(1..=14).contains(&self.cvo_extension_id) {
            return Err(Error::Other {
                context: ErrorContext::new("cvo extension id must be between 1 and 14")
                    .with_reason(format!("got {}", self.cvo_extension_id)),
            });
        }

        Ok(())
    }
}

impl Default for VideoStreamConfiguration {
    fn default() -> Self {
        VideoStreamConfiguration {
            video_hdr_mode: Default::default(),
            frame_rate: DEFAULT_FRAME_RATE,
            custom_width: 0,
            custom_height: 0,
            pixel_format: 0,
            tiles_per_frame: Default::default(),
            ltrp_enabled: false,
            fec_enabled: false,
            rtx_enabled: false,
            tx_codec_type: 0,
            rx_codec_type: 0,
            tx_codec_feature_list_string: String::new(),
            rx_codec_feature_list_string: String::new(),
            tx_max_bitrate: 0,
            tx_min_bitrate: 0,
            rx_max_bitrate: 0,
            rx_min_bitrate: 0,
            enable_cvo: false,
            cvo_extension_id: 0,
            key_frame_interval: 0,
            is_video_protected: false,
            video_resolution: 0,
            remote_video_initial_orientation: 0,
            should_send_black_frames_on_clear_screen: false,
        }
    }
}

/// Stream type.
#[derive(Debug, Copy, Clone)]
pub enum StreamType {
    Video { support_60_fps: bool },
    Audio,
}

/// Specific stream configuration.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamConfiguration {
    Video(VideoStreamConfiguration),
}

impl StreamConfiguration {
    /// Checks whether the configuration is valid.
    fn check_validity(&self) -> Result<(), Error> {
        match self {
            Self::Video(video_stream_configuration) => video_stream_configuration.check_validity(),
        }
    }
}

/// The media stream configuration that contains common configuration along with
/// specific configuration for video or audio stream.
#[derive(Debug, Clone)]
pub struct MediaStreamConfiguration {
    pub local_ssrc: u32,
    pub remote_ssrc: u32,
    pub rtp_timeout_interval: Option<f32>,
    pub rtcp_enabled: bool,
    pub rtcp_timeout_interval: Option<f32>,
    pub rtcp_send_interval: f32,
    pub jitter_buffer_mode: Option<u32>,
    pub tx_payload_type: u32,
    pub rx_payload_type: u32,
    pub rate_adaptation_enabled: bool,
    pub remote_bandwidth_configurations: Vec<BandwidthConfiguration>,
    pub stream_configuration: StreamConfiguration,
}

impl MediaStreamConfiguration {
    const _MEDIA_STREAM_DIRECTION: u8 = 2;
    const _ACCESS_NETWORK_TYPE: u32 = 1;

    /// Creates a new configuration for the media stream.
    pub fn new(media_blob: MediaBlob, stream_type: StreamType, local_ssrc: u32) -> Result<Self, Error> {
        let remote_bandwidth_configurations = new_bandwidth_configurations(&media_blob.bandwidth_settings);

        let (stream_configuration, additional_configuration) = match stream_type {
            StreamType::Video { support_60_fps } => {
                if let Some(screen_settings) = media_blob.screen_settings {
                    let (video_stream_configuration, additional_configuration) =
                        VideoStreamConfiguration::new(screen_settings, support_60_fps)?;

                    // AVConference assigns SSRCs for each media stream by incrementing the base `remote_ssrc`.
                    // Check that `remote_ssrc + (tiles_per_frame - 1)` does not overflow u32 to avoid issues
                    // when computing SSRCs for individual media streams.
                    if additional_configuration
                        .remote_ssrc
                        .checked_add(u32::from(video_stream_configuration.tiles_per_frame) - 1)
                        .is_none()
                    {
                        return Err(Error::Other {
                            context: ErrorContext::new(
                                "invalid video stream configuration: `remote_ssrc + (tiles_per_frame - 1)` exceeds u32::MAX",
                            ),
                        });
                    }

                    // AVConference assigns SSRCs for each media stream by incrementing the base `local_ssrc`.
                    // Check that `local_ssrc + (tiles_per_frame - 1)` does not overflow u32 to avoid issues
                    // when computing SSRCs for individual media streams.
                    if local_ssrc
                        .checked_add(u32::from(video_stream_configuration.tiles_per_frame) - 1)
                        .is_none()
                    {
                        return Err(Error::Other {
                            context: ErrorContext::new(
                                "invalid video stream configuration: `local_ssrc + (tiles_per_frame - 1)` exceeds u32::MAX",
                            ),
                        });
                    }

                    (
                        StreamConfiguration::Video(video_stream_configuration),
                        additional_configuration,
                    )
                } else {
                    return Err(Error::Other {
                        context: ErrorContext::new("video stream media blob is incorrect: missing screen settings"),
                    });
                }
            }
            StreamType::Audio => {
                unimplemented!();
            }
        };

        // Check whether the payload type is valid
        if !(96..=127).contains(&additional_configuration.payload_type) {
            return Err(Error::Other {
                context: ErrorContext::new("payload type must be between 96 and 127")
                    .with_reason(format!("got {}", additional_configuration.payload_type)),
            });
        }

        stream_configuration.check_validity()?;

        Ok(Self {
            local_ssrc,
            remote_ssrc: additional_configuration.remote_ssrc,
            rtp_timeout_interval: None,
            rtcp_enabled: true,
            rtcp_timeout_interval: Some(3.0),
            rtcp_send_interval: 1.0,
            tx_payload_type: additional_configuration.payload_type,
            rx_payload_type: additional_configuration.payload_type,
            jitter_buffer_mode: Some(0),
            rate_adaptation_enabled: true,
            remote_bandwidth_configurations,
            stream_configuration,
        })
    }
}

impl PartialEq for MediaStreamConfiguration {
    fn eq(&self, other: &Self) -> bool {
        let rtp_timeout_interval_eq = match (self.rtp_timeout_interval, other.rtp_timeout_interval) {
            (None, None) => true,
            (Some(a), Some(b)) => ironvnc_core::float_eq!(a, b),
            _ => false,
        };

        let rtcp_timeout_interval_eq = match (self.rtcp_timeout_interval, other.rtcp_timeout_interval) {
            (None, None) => true,
            (Some(a), Some(b)) => ironvnc_core::float_eq!(a, b),
            _ => false,
        };

        self.local_ssrc == other.local_ssrc
            && self.remote_ssrc == other.remote_ssrc
            && rtp_timeout_interval_eq
            && self.rtcp_enabled == other.rtcp_enabled
            && rtcp_timeout_interval_eq
            && ironvnc_core::float_eq!(self.rtcp_send_interval, other.rtcp_send_interval)
            && self.jitter_buffer_mode == other.jitter_buffer_mode
            && self.tx_payload_type == other.tx_payload_type
            && self.rx_payload_type == other.rx_payload_type
            && self.rate_adaptation_enabled == other.rate_adaptation_enabled
            && self.remote_bandwidth_configurations == other.remote_bandwidth_configurations
            && self.stream_configuration == other.stream_configuration
    }
}

/// Obtains codec type from the payload.
fn payload_to_codec_type(payload: u32) -> Option<u32> {
    Some(match payload {
        0 => 5,
        8 => 6,
        13 => 9,
        97 => 1,
        98 => 2,
        99 => 13,
        100 => 102,
        101 => 16,
        104 => 8,
        106 => 7,
        107 => 3,
        108 => 4,
        110 => 300,
        111 => 17,
        112 => 18,
        113 => 20,
        117 => 10,
        119 => 11,
        121 => 15,
        122 => 14,
        123 => 100,
        124 => 301,
        125 => 302,
        126 => 101,
        _ => {
            return None;
        }
    })
}

/// Picks the best HDR mode from the supported modes.
fn pick_best_hdr_mode(hdr_modes: HdrModes) -> Result<HdrModes, Error> {
    if hdr_modes.contains(HdrModes::MODE_4) {
        Ok(HdrModes::MODE_4)
    } else if hdr_modes.contains(HdrModes::MODE_1) {
        Ok(HdrModes::MODE_1)
    } else {
        Err(Error::Other {
            context: ErrorContext::new("negotiation of HDR modes is incorrect"),
        })
    }
}
