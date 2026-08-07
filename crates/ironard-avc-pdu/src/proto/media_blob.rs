use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

// Media Blob Message Protobuf Schema
//
// syntax = "proto2";
//
// package media_blob;
//
// message AudioSettings
// {
//   required uint32 rtpSSRC = 1;
//   optional uint32 audioUnitModel = 2;
//   required uint32 supportFlags = 3;
//   required uint32 payloadFlags = 4;
//   required uint32 secondaryFlags = 5;
//   required bool useSBR = 6;
// }
//
// message VideoRuleCollection {
//   required int32 transport = 1;
//   required int32 operation = 2;
//   required uint32 formats = 3;
//   required uint32 preferredFormat = 4;
//   optional uint32 formatsExt1 = 5;
//   optional uint32 preferredFormatsExt1 = 6;
// }
//
// message VideoPayloadSettings {
//   required uint32 payload = 1;
//   repeated VideoRuleCollection videoRulesCollections = 2;
//   required string featureString = 3;
//   required uint32 parameterSet = 4;
// }
//
// message VideoSettings {
//   required uint32 rtpSSRC = 1;
//   required bool allowRTCPFB = 2;
//   repeated VideoPayloadSettings videoPayloadCollections = 3;
//   optional uint32 customVideoWidth = 4;
//   optional uint32 customVideoHeight = 5;
//   optional uint32 tilesPerFrame = 6;
//   required bool ltrpEnabled = 7;
//   required uint32 pixelFormats = 8;
//   required uint32 hdrModesSupported = 9;
//   optional bool fecEnabled = 10;
//   optional bool rtxEnabled = 11;
//   optional bool blackFrameOnClearScreenEnabled = 12;
// }
//
// message ScreenSettings {}
//
// message BandwidthSetting {
//   required uint32 configuration = 1;
//   required uint32 maxBandwidth = 2;
//   optional uint32 configurationExtension = 3;
// }
//
// message CaptionSetting {}
//
// message MultiwayAudioStream {}
//
// message MomentsSettings {}
//
// message MultiwayVideoStream {}
//
// message FaceTimeSettings {}
//
// message MediaBlob {
//   optional bool allowDynamicBitrate = 1;
//   optional bool allowContents = 2;
//   optional AudioSettings audioSettings = 3;
//   optional VideoSettings videoSettings = 4;
//   optional VideoSettings screenSettings = 5;
//   optional string userAgent = 6;
//   optional string basebandCodec = 7;
//   optional uint32 basebandCodecSampleRate = 8;
//   repeated BandwidthSetting bandwidthSettings = 9;
//   optional CaptionSetting captionSettings = 10;
//   repeated MultiwayAudioStream multiwayAudioStreams = 11;
//   optional MomentsSettings momentsSettings = 12;
//   optional uint64 ntpTime = 13;
//   required uint32 blobVersion = 14;
//   repeated MultiwayVideoStream multiwayVideoStreams = 15;
//   required uint32 mediaControlInfoVersion = 16;
//   optional FaceTimeSettings faceTimeSettings = 17;
//   optional uint32 accessNetworkType = 18;
// }

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
pub struct AudioSettings {
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "1"))]
    pub rtp_ssrc: u32,
    #[cfg_attr(feature = "protobuf", prost(uint32, optional, tag = "2"))]
    pub audio_unit_model: Option<u32>,
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "3"))]
    pub support_flags: u32,
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "4"))]
    pub payload_flags: u32,
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "5"))]
    pub secondary_flags: u32,
    #[cfg_attr(feature = "protobuf", prost(bool, required, tag = "6"))]
    pub use_sbr: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
pub struct VideoRuleCollection {
    #[cfg_attr(feature = "protobuf", prost(int32, required, tag = "1"))]
    pub transport: i32,
    #[cfg_attr(feature = "protobuf", prost(int32, required, tag = "2"))]
    pub operation: i32,
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "3"))]
    pub formats: u32,
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "4"))]
    pub preferred_format: u32,
    #[cfg_attr(feature = "protobuf", prost(uint32, optional, tag = "5"))]
    pub formats_ext1: Option<u32>,
    #[cfg_attr(feature = "protobuf", prost(uint32, optional, tag = "6"))]
    pub preferred_formats_ext1: Option<u32>,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
pub struct VideoPayloadSettings {
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "1"))]
    pub payload: u32,
    #[cfg_attr(feature = "protobuf", prost(message, repeated, tag = "2"))]
    pub video_rules_collections: Vec<VideoRuleCollection>,
    #[cfg_attr(feature = "protobuf", prost(string, required, tag = "3"))]
    pub feature_string: String,
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "4"))]
    pub parameter_set: u32,
}

#[derive(Clone, PartialEq)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
pub struct VideoSettings {
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "1"))]
    pub rtp_ssrc: u32,
    #[cfg_attr(feature = "protobuf", prost(bool, required, tag = "2"))]
    pub allow_rtcpfb: bool,
    #[cfg_attr(feature = "protobuf", prost(message, repeated, tag = "3"))]
    pub video_payload_collections: Vec<VideoPayloadSettings>,
    #[cfg_attr(feature = "protobuf", prost(uint32, optional, tag = "4"))]
    pub custom_video_width: Option<u32>,
    #[cfg_attr(feature = "protobuf", prost(uint32, optional, tag = "5"))]
    pub custom_video_height: Option<u32>,
    #[cfg_attr(feature = "protobuf", prost(uint32, optional, tag = "6"))]
    pub tiles_per_frame: Option<u32>,
    #[cfg_attr(feature = "protobuf", prost(bool, required, tag = "7"))]
    pub ltrp_enabled: bool,
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "8"))]
    pub pixel_formats: u32,
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "9"))]
    pub hdr_modes_supported: u32,
    #[cfg_attr(feature = "protobuf", prost(bool, optional, tag = "10"))]
    pub fec_enabled: Option<bool>,
    #[cfg_attr(feature = "protobuf", prost(bool, optional, tag = "11"))]
    pub rtx_enabled: Option<bool>,
    #[cfg_attr(feature = "protobuf", prost(bool, optional, tag = "12"))]
    pub black_frame_on_clear_screen_enabled: Option<bool>,
}

#[expect(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
struct ScreenSettings {}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
pub struct BandwidthSetting {
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "1"))]
    pub configuration: u32,
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "2"))]
    pub max_bandwidth: u32,
    #[cfg_attr(feature = "protobuf", prost(uint32, optional, tag = "3"))]
    pub configuration_extension: Option<u32>,
}

impl BandwidthSetting {
    fn predefined_video() -> Vec<Self> {
        vec![
            BandwidthSetting {
                configuration: 4074,
                max_bandwidth: 0,
                configuration_extension: Some(16384),
            },
            BandwidthSetting {
                configuration: 0,
                max_bandwidth: 40000000,
                configuration_extension: Some(12288),
            },
            BandwidthSetting {
                configuration: 0,
                max_bandwidth: 60000000,
                configuration_extension: Some(262144),
            },
            BandwidthSetting {
                configuration: 4,
                max_bandwidth: 6500,
                configuration_extension: None,
            },
            BandwidthSetting {
                configuration: 0,
                max_bandwidth: 6000000,
                configuration_extension: Some(131072),
            },
            BandwidthSetting {
                configuration: 16,
                max_bandwidth: 4100,
                configuration_extension: None,
            },
            BandwidthSetting {
                configuration: 0,
                max_bandwidth: 20000000,
                configuration_extension: Some(98304),
            },
            BandwidthSetting {
                configuration: 1,
                max_bandwidth: 299,
                configuration_extension: None,
            },
        ]
    }

    fn predefined_audio() -> Vec<Self> {
        vec![
            BandwidthSetting {
                configuration: 0,
                max_bandwidth: 40000000,
                configuration_extension: Some(12288),
            },
            BandwidthSetting {
                configuration: 4,
                max_bandwidth: 6500,
                configuration_extension: None,
            },
            BandwidthSetting {
                configuration: 4074,
                max_bandwidth: 0,
                configuration_extension: Some(16384),
            },
            BandwidthSetting {
                configuration: 1,
                max_bandwidth: 299,
                configuration_extension: None,
            },
            BandwidthSetting {
                configuration: 16,
                max_bandwidth: 4100,
                configuration_extension: None,
            },
            BandwidthSetting {
                configuration: 0,
                max_bandwidth: 60000000,
                configuration_extension: Some(262144),
            },
            BandwidthSetting {
                configuration: 0,
                max_bandwidth: 20000000,
                configuration_extension: Some(98304),
            },
            BandwidthSetting {
                configuration: 0,
                max_bandwidth: 6000000,
                configuration_extension: Some(131072),
            },
        ]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
pub struct CaptionSetting {}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
pub struct MultiwayAudioStream {}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
pub struct MomentsSettings {}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
pub struct MultiwayVideoStream {}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
pub struct FaceTimeSettings {}

#[derive(Clone, PartialEq)]
#[cfg_attr(feature = "protobuf", derive(prost::Message))]
pub struct MediaBlob {
    #[cfg_attr(feature = "protobuf", prost(bool, optional, tag = "1"))]
    pub allow_dynamic_bitrate: Option<bool>,
    #[cfg_attr(feature = "protobuf", prost(bool, optional, tag = "2"))]
    pub allow_contents: Option<bool>,
    #[cfg_attr(feature = "protobuf", prost(message, optional, tag = "3"))]
    pub audio_settings: Option<AudioSettings>,
    #[cfg_attr(feature = "protobuf", prost(message, optional, tag = "4"))]
    pub video_settings: Option<VideoSettings>,
    #[cfg_attr(feature = "protobuf", prost(message, optional, tag = "5"))]
    pub screen_settings: Option<VideoSettings>,
    #[cfg_attr(feature = "protobuf", prost(string, optional, tag = "6"))]
    pub user_agent: Option<String>,
    #[cfg_attr(feature = "protobuf", prost(string, optional, tag = "7"))]
    pub baseband_codec: Option<String>,
    #[cfg_attr(feature = "protobuf", prost(uint32, optional, tag = "8"))]
    pub baseband_codec_sample_rate: Option<u32>,
    #[cfg_attr(feature = "protobuf", prost(message, repeated, tag = "9"))]
    pub bandwidth_settings: Vec<BandwidthSetting>,
    #[cfg_attr(feature = "protobuf", prost(message, optional, tag = "10"))]
    pub caption_settings: Option<CaptionSetting>,
    #[cfg_attr(feature = "protobuf", prost(message, repeated, tag = "11"))]
    pub multiway_audio_streams: Vec<MultiwayAudioStream>,
    #[cfg_attr(feature = "protobuf", prost(message, optional, tag = "12"))]
    pub moments_settings: Option<MomentsSettings>,
    #[cfg_attr(feature = "protobuf", prost(uint64, optional, tag = "13"))]
    pub ntp_time: Option<u64>,
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "14"))]
    pub blob_version: u32,
    #[cfg_attr(feature = "protobuf", prost(message, repeated, tag = "15"))]
    pub multiway_video_streams: Vec<MultiwayVideoStream>,
    #[cfg_attr(feature = "protobuf", prost(uint32, required, tag = "16"))]
    pub media_control_info_version: u32,
    #[cfg_attr(feature = "protobuf", prost(message, optional, tag = "17"))]
    pub face_time_settings: Option<FaceTimeSettings>,
    #[cfg_attr(feature = "protobuf", prost(uint32, optional, tag = "18"))]
    pub access_network_type: Option<u32>,
}

impl MediaBlob {
    // All the values have been extracted from a real session packet.
    // Then, https://www.protobufpal.com/ was used to get the values.
    // The media blob payload was extracted from a real packet, and specified on the side alongside
    // the reverse-engineered protobuf schema.
    const USER_AGENT: &str = "Viceroy 1.7.0";
    const ALLOW_DYNAMIC_BITRATE: Option<bool> = Some(true);
    const ALLOW_CONTENTS: Option<bool> = Some(true);
    const BLOB_VERSION: u32 = 2;
    const ACCESS_NETWORK_TYPE: u32 = 1;
    const BASEBAND_CODEC_SAMPLE_RATE: Option<u32> = Some(0);
    const MEDIA_CONTROL_INFO_VERSION: u32 = 0;
    const VIDEO_RULE_TRANSPORT: i32 = 1;
    const VIDEO_RULE_COLLECTION_FORMATS: u32 = 50115;
    pub const VIDEO_BLOB_TILES_PER_FRAME: u8 = 4;

    /// Constructs and returns a [`MediaBlob`] for a video stream with the given RTP SSRC.
    ///
    /// The returned struct contains preconfigured screen settings, bandwidth settings,
    /// and other parameters extracted from a real AVC session's video stream offer.
    pub fn predefined_video(rtp_ssrc: u32) -> Self {
        MediaBlob {
            allow_dynamic_bitrate: Self::ALLOW_DYNAMIC_BITRATE,
            allow_contents: Self::ALLOW_CONTENTS,
            audio_settings: None,
            video_settings: None,
            screen_settings: Some(VideoSettings {
                rtp_ssrc,
                allow_rtcpfb: false,
                video_payload_collections: vec![
                    VideoPayloadSettings {
                        payload: 123,
                        video_rules_collections: vec![
                            VideoRuleCollection {
                                transport: Self::VIDEO_RULE_TRANSPORT,
                                operation: 1,
                                formats: Self::VIDEO_RULE_COLLECTION_FORMATS,
                                preferred_format: 0,
                                formats_ext1: None,
                                preferred_formats_ext1: None,
                            },
                            VideoRuleCollection {
                                transport: Self::VIDEO_RULE_TRANSPORT,
                                operation: 2,
                                formats: Self::VIDEO_RULE_COLLECTION_FORMATS,
                                preferred_format: 0,
                                formats_ext1: None,
                                preferred_formats_ext1: None,
                            },
                            VideoRuleCollection {
                                transport: Self::VIDEO_RULE_TRANSPORT,
                                operation: 1,
                                formats: Self::VIDEO_RULE_COLLECTION_FORMATS,
                                preferred_format: 0,
                                formats_ext1: None,
                                preferred_formats_ext1: None,
                            },
                            VideoRuleCollection {
                                transport: Self::VIDEO_RULE_TRANSPORT,
                                operation: 2,
                                formats: Self::VIDEO_RULE_COLLECTION_FORMATS,
                                preferred_format: 0,
                                formats_ext1: None,
                                preferred_formats_ext1: None,
                            },
                        ],
                        feature_string: String::from(
                            "FLS;MS:-1;LF:-1;LTR;CABAC;POS:0;EOD:1;HTS:2;RR:3;AR:8/5,5/8;XR:8/5,5/8;",
                        ),
                        parameter_set: 1,
                    },
                    VideoPayloadSettings {
                        payload: 100,
                        video_rules_collections: vec![
                            VideoRuleCollection {
                                transport: Self::VIDEO_RULE_TRANSPORT,
                                operation: 1,
                                formats: Self::VIDEO_RULE_COLLECTION_FORMATS,
                                preferred_format: 0,
                                formats_ext1: None,
                                preferred_formats_ext1: None,
                            },
                            VideoRuleCollection {
                                transport: Self::VIDEO_RULE_TRANSPORT,
                                operation: 2,
                                formats: Self::VIDEO_RULE_COLLECTION_FORMATS,
                                preferred_format: 0,
                                formats_ext1: None,
                                preferred_formats_ext1: None,
                            },
                        ],
                        feature_string: String::from("FLS;LF:-1;POS:5;EOD:1;HTS:2;RR:3;AR:8/5,5/8;XR:8/5,5/8;"),
                        parameter_set: 14,
                    },
                ],
                custom_video_width: None,
                custom_video_height: None,
                tiles_per_frame: Some(u32::from(Self::VIDEO_BLOB_TILES_PER_FRAME)),
                ltrp_enabled: true,
                pixel_formats: 63,
                hdr_modes_supported: 1,
                fec_enabled: None,
                rtx_enabled: None,
                black_frame_on_clear_screen_enabled: Some(true),
            }),
            user_agent: Some(String::from(Self::USER_AGENT)),
            baseband_codec: None,
            baseband_codec_sample_rate: Self::BASEBAND_CODEC_SAMPLE_RATE,
            bandwidth_settings: BandwidthSetting::predefined_video(),
            caption_settings: None,
            multiway_audio_streams: Vec::new(),
            moments_settings: None,
            // TODO: calculate NTP time (see https://tickelton.gitlab.io/articles/ntp-timestamps/)
            ntp_time: Some(17051873348650366976),
            blob_version: Self::BLOB_VERSION,
            multiway_video_streams: Vec::new(),
            media_control_info_version: Self::MEDIA_CONTROL_INFO_VERSION,
            face_time_settings: None,
            access_network_type: Some(Self::ACCESS_NETWORK_TYPE),
        }
    }

    /// Constructs and returns a [`MediaBlob`] for an audio stream with the given RTP SSRC.
    ///
    /// The returned struct contains preconfigured audio settings, bandwidth settings,
    /// and other parameters extracted from a real AVC session's audio stream offer.
    pub fn predefined_audio(rtp_ssrc: u32) -> Self {
        MediaBlob {
            allow_dynamic_bitrate: Self::ALLOW_DYNAMIC_BITRATE,
            allow_contents: Self::ALLOW_CONTENTS,
            audio_settings: Some(AudioSettings {
                rtp_ssrc,
                audio_unit_model: Some(0),
                support_flags: 0,
                payload_flags: 7807,
                secondary_flags: 0,
                use_sbr: false,
            }),
            video_settings: None,
            screen_settings: None,
            user_agent: Some(String::from(Self::USER_AGENT)),
            baseband_codec: None,
            baseband_codec_sample_rate: Self::BASEBAND_CODEC_SAMPLE_RATE,
            bandwidth_settings: BandwidthSetting::predefined_audio(),
            caption_settings: None,
            multiway_audio_streams: Vec::new(),
            moments_settings: None,
            // TODO: calculate NTP time (see https://tickelton.gitlab.io/articles/ntp-timestamps/)
            ntp_time: Some(17051873337137678336),
            blob_version: Self::BLOB_VERSION,
            multiway_video_streams: Vec::new(),
            media_control_info_version: Self::MEDIA_CONTROL_INFO_VERSION,
            face_time_settings: None,
            access_network_type: Some(Self::ACCESS_NETWORK_TYPE),
        }
    }

    #[cfg(feature = "protobuf")]
    /// Encodes the [`MediaBlob`].
    pub fn encode_proto(&self) -> Vec<u8> {
        use prost::Message as _;

        self.encode_to_vec()
    }
}
