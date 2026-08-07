use ironard_avc_pdu::{
    BandwidthConfiguration, BandwidthSetting, HdrModes, LocalConfiguration, MediaBlob, MediaStreamConfiguration,
    StreamConfiguration, StreamType, TilesPerFrame, VideoPayloadSettings, VideoRuleCollection,
    VideoStreamConfiguration,
};
use rstest::rstest;

struct MediaBlobBuilder {
    remote_ssrc: u32,
    with_screen_settings: bool,
    tiles_per_frame: Option<Option<u32>>,
    hdr_modes_supported: Option<u32>,
    custom_dimensions: Option<(u32, u32)>,
    video_payload_collections: Option<Vec<VideoPayloadSettings>>,
    bandwidth_settings: Option<Vec<BandwidthSetting>>,
}

impl MediaBlobBuilder {
    fn new(remote_ssrc: u32) -> Self {
        Self {
            remote_ssrc,
            with_screen_settings: true,
            tiles_per_frame: None,
            hdr_modes_supported: None,
            custom_dimensions: None,
            video_payload_collections: None,
            bandwidth_settings: None,
        }
    }

    #[must_use]
    fn without_screen_settings(mut self) -> Self {
        self.with_screen_settings = false;
        self
    }

    #[must_use]
    fn without_video_payload_collection(mut self) -> Self {
        self.video_payload_collections = Some(Vec::new());
        self
    }

    #[must_use]
    fn with_tiles_per_frame(mut self, tiles_per_frame: Option<u32>) -> Self {
        self.tiles_per_frame = Some(tiles_per_frame);
        self
    }

    #[must_use]
    fn with_hdr_modes_supported(mut self, val: u32) -> Self {
        self.hdr_modes_supported = Some(val);
        self
    }

    #[must_use]
    fn with_custom_dimensions(mut self, width: u32, height: u32) -> Self {
        self.custom_dimensions = Some((width, height));
        self
    }

    #[must_use]
    fn with_video_payload_collection(mut self, video_payload_collection: VideoPayloadSettings) -> Self {
        if let Some(video_payload_collections) = &mut self.video_payload_collections {
            video_payload_collections.push(video_payload_collection);
        } else {
            self.video_payload_collections = Some(vec![video_payload_collection]);
        }
        self
    }

    #[must_use]
    fn with_bandwidth_setting(mut self, bandwidth_setting: BandwidthSetting) -> Self {
        if let Some(bandwidth_settings) = &mut self.bandwidth_settings {
            bandwidth_settings.push(bandwidth_setting);
        } else {
            self.bandwidth_settings = Some(vec![bandwidth_setting]);
        }
        self
    }

    fn build_video_blob(self) -> MediaBlob {
        let mut media_blob = MediaBlob::predefined_video(self.remote_ssrc);

        if let Some(bandwidth_settings) = self.bandwidth_settings {
            media_blob.bandwidth_settings = bandwidth_settings;
        }

        if !self.with_screen_settings {
            media_blob.screen_settings = None;
        } else if let Some(screen_settings) = media_blob.screen_settings.as_mut() {
            if let Some(tiles_per_frame) = self.tiles_per_frame {
                screen_settings.tiles_per_frame = tiles_per_frame;
            }

            if let Some(hdr_modes_supported) = self.hdr_modes_supported {
                screen_settings.hdr_modes_supported = hdr_modes_supported;
            }

            if let Some((width, height)) = self.custom_dimensions {
                screen_settings.custom_video_width = Some(width);
                screen_settings.custom_video_height = Some(height);
            }

            if let Some(video_payload_collections) = self.video_payload_collections {
                screen_settings.video_payload_collections = video_payload_collections;
            }
        }

        media_blob
    }
}

fn make_valid_video_payload_collection(payload: u32, formats: u32, parameter_set: u32) -> VideoPayloadSettings {
    VideoPayloadSettings {
        payload,
        video_rules_collections: vec![VideoRuleCollection {
            transport: 1,
            operation: 1,
            formats,
            preferred_format: 0,
            formats_ext1: None,
            preferred_formats_ext1: None,
        }],
        feature_string: "".to_owned(),
        parameter_set,
    }
}

#[test]
fn default_video_blob_parsed() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        // `video_blob` returns a blob with many bandwidth settings. We simplify it a little bit for testing purposes.
        .with_bandwidth_setting(BandwidthSetting {
            configuration: 0xFEA,
            max_bandwidth: 40000000,
            configuration_extension: Some(0x4000),
        })
        .with_bandwidth_setting(BandwidthSetting {
            configuration: 0,
            max_bandwidth: 10000,
            configuration_extension: Some(0x1000),
        })
        .build_video_blob();

    let media_stream_configuration = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc)
        .expect("failed to create media stream configuration");

    let expected_media_stream_configuration = MediaStreamConfiguration {
        local_ssrc,
        remote_ssrc,
        rtp_timeout_interval: None,
        rtcp_enabled: true,
        rtcp_timeout_interval: Some(3.0),
        rtcp_send_interval: 1.0,
        tx_payload_type: 100,
        rx_payload_type: 100,
        jitter_buffer_mode: Some(0),
        rate_adaptation_enabled: true,
        remote_bandwidth_configurations: vec![
            BandwidthConfiguration {
                arbiter_mode: 0,
                connection_type: 2,
                max_bandwidth: 40000000,
                is_default_mode: true,
            },
            BandwidthConfiguration {
                arbiter_mode: 1,
                connection_type: 2,
                max_bandwidth: 40000000,
                is_default_mode: false,
            },
            BandwidthConfiguration {
                arbiter_mode: 3,
                connection_type: 2,
                max_bandwidth: 40000000,
                is_default_mode: false,
            },
            BandwidthConfiguration {
                arbiter_mode: 1,
                connection_type: 1,
                max_bandwidth: 40000000,
                is_default_mode: false,
            },
            BandwidthConfiguration {
                arbiter_mode: 3,
                connection_type: 1,
                max_bandwidth: 40000000,
                is_default_mode: false,
            },
            BandwidthConfiguration {
                arbiter_mode: 0,
                connection_type: 1,
                max_bandwidth: 40000000,
                is_default_mode: true,
            },
            BandwidthConfiguration {
                arbiter_mode: 1,
                connection_type: 0,
                max_bandwidth: 40000000,
                is_default_mode: false,
            },
            BandwidthConfiguration {
                arbiter_mode: 3,
                connection_type: 0,
                max_bandwidth: 40000000,
                is_default_mode: false,
            },
            BandwidthConfiguration {
                arbiter_mode: 0,
                connection_type: 0,
                max_bandwidth: 40000000,
                is_default_mode: true,
            },
            BandwidthConfiguration {
                arbiter_mode: 1,
                connection_type: 6,
                max_bandwidth: 40000000,
                is_default_mode: false,
            },
            BandwidthConfiguration {
                arbiter_mode: 4,
                connection_type: 4,
                max_bandwidth: 10000,
                is_default_mode: false,
            },
            BandwidthConfiguration {
                arbiter_mode: 5,
                connection_type: 4,
                max_bandwidth: 10000,
                is_default_mode: false,
            },
        ],
        stream_configuration: StreamConfiguration::Video(VideoStreamConfiguration {
            video_hdr_mode: HdrModes::MODE_1,
            frame_rate: 60,
            custom_width: 1024,
            custom_height: 768,
            pixel_format: VideoStreamConfiguration::DEFAULT_PIXEL_FORMAT,
            tiles_per_frame: TilesPerFrame::new(4).expect("4 is valid"),
            ltrp_enabled: true,
            fec_enabled: false,
            rtx_enabled: false,
            tx_codec_type: 1,
            rx_codec_type: 1,
            tx_codec_feature_list_string: "FLS;LF:-1;POS:5;EOD:1;HTS:2;RR:3;AR:8/5,5/8;XR:8/5,5/8;".to_owned(),
            rx_codec_feature_list_string: "FLS;LF:-1;POS:5;EOD:1;HTS:2;RR:3;AR:8/5,5/8;XR:8/5,5/8;".to_owned(),
            tx_max_bitrate: VideoStreamConfiguration::MAX_BANDWIDTH,
            tx_min_bitrate: VideoStreamConfiguration::MIN_BANDWIDTH,
            rx_max_bitrate: VideoStreamConfiguration::MAX_BANDWIDTH,
            rx_min_bitrate: VideoStreamConfiguration::MIN_BANDWIDTH,
            enable_cvo: false,
            cvo_extension_id: 0,
            key_frame_interval: 0,
            is_video_protected: false,
            video_resolution: 12,
            remote_video_initial_orientation: 3,
            should_send_black_frames_on_clear_screen: true,
        }),
    };

    pretty_assertions::assert_eq!(media_stream_configuration, expected_media_stream_configuration);
}

#[test]
fn video_blob_parsing_fails_without_screen_settings() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .without_screen_settings()
        .build_video_blob();

    let result = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc);
    assert!(result.is_err());
}

#[rstest]
#[case::remote_ssrc(0xFFFFFFFF, 0x1234)]
#[case::local_ssrc(0x1234, 0xFFFFFFFF)]
fn video_blob_parsing_fails_when_ssrc_plus_tiles_overflow(#[case] remote_ssrc: u32, #[case] local_ssrc: u32) {
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_tiles_per_frame(Some(4))
        .build_video_blob();

    let result = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc);
    assert!(result.is_err());
}

#[test]
fn video_blob_parsed_when_tiles_per_frame_missing() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_tiles_per_frame(None)
        .build_video_blob();
    let media_stream_configuration = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc)
        .expect("failed to create media stream configuration");

    let StreamConfiguration::Video(video_stream_configuration) = media_stream_configuration.stream_configuration;
    pretty_assertions::assert_eq!(
        video_stream_configuration.tiles_per_frame,
        LocalConfiguration::default().tiles_per_frame
    );
}

#[rstest]
#[case::below_range(0)]
#[case::above_range(9)]
fn video_blob_parsing_fails_when_tiles_per_frame_is_out_of_valid_range(#[case] tiles_per_frame: u32) {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_tiles_per_frame(Some(tiles_per_frame))
        .build_video_blob();

    let result = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc);
    assert!(result.is_err());
}

#[test]
fn video_blob_parsing_fails_without_supported_hdr_modes() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_hdr_modes_supported(0x02)
        .build_video_blob();

    // Only modes 1 and 4 are supported. A blob advertising none of them (e.g., only mode 2) must be rejected.
    let result = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc);
    assert!(result.is_err());
}

#[rstest]
#[case::below_range(95)]
#[case::above_range(128)]
fn video_blob_parsing_fails_when_payload_is_out_of_valid_range(#[case] payload: u32) {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_video_payload_collection(make_valid_video_payload_collection(payload, 1, 14))
        .build_video_blob();

    let result = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc);
    assert!(result.is_err());
}

#[test]
fn video_blob_parsing_fails_when_parameter_set_is_zero() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_video_payload_collection(make_valid_video_payload_collection(100, 1, 0))
        .build_video_blob();

    let result = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc);
    assert!(result.is_err());
}

#[test]
fn video_stream_configuration_chooses_non_preferred_payload_when_no_collection_with_preferred_payload_is_present() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };
    let payload = 123;

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_video_payload_collection(make_valid_video_payload_collection(payload, 1, 14))
        .build_video_blob();
    let media_stream_configuration = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc)
        .expect("failed to create media stream configuration");

    assert_eq!(media_stream_configuration.rx_payload_type, payload);
}

#[test]
fn video_media_stream_configuration_chooses_video_payload_collection_with_preferred_payload() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let preferred_payload = 100;
    let preferred_video_rule_feature_string = "Preferred".to_owned();

    let mut preferred_video_payload_collection = make_valid_video_payload_collection(preferred_payload, 1, 14);
    preferred_video_payload_collection.feature_string = preferred_video_rule_feature_string.clone();

    let video_payload_collection = make_valid_video_payload_collection(123, 1, 14);

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_video_payload_collection(video_payload_collection)
        .with_video_payload_collection(preferred_video_payload_collection)
        .build_video_blob();

    let media_stream_configuration = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc)
        .expect("failed to create media stream configuration");

    let StreamConfiguration::Video(video_stream_configuration) = media_stream_configuration.stream_configuration;

    assert_eq!(media_stream_configuration.rx_payload_type, preferred_payload);
    assert_eq!(
        video_stream_configuration.rx_codec_feature_list_string,
        preferred_video_rule_feature_string
    );
}

#[test]
fn video_blob_parsing_fails_without_video_payload_collections() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .without_video_payload_collection()
        .build_video_blob();

    let result = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc);
    assert!(result.is_err());
}

#[test]
fn video_blob_parsing_fails_without_valid_video_payload_collection() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let mut video_payload_collection = make_valid_video_payload_collection(100, 1, 14);
    // Set operation value that is not valid.
    video_payload_collection
        .video_rules_collections
        .first_mut()
        .unwrap()
        .operation = 2;

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_video_payload_collection(video_payload_collection)
        .build_video_blob();

    let result = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc);
    assert!(result.is_err());
}

#[test]
fn video_blob_parsing_fails_when_no_video_rule_collection_formats_bit_is_set() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_video_payload_collection(make_valid_video_payload_collection(
            100, 0, // empty formats
            14,
        ))
        .build_video_blob();

    let result = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc);
    assert!(result.is_err());
}

#[test]
fn video_stream_configuration_chooses_the_best_video_rule() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_video_payload_collection(make_valid_video_payload_collection(
            100,
            // Corresponds to 2 video rules with different resolution.
            // 0x1 is 1024x768, 0b100000000 is 1920x1080. The best one should be the first one.
            0b100000001,
            14,
        ))
        .build_video_blob();

    let media_stream_configuration = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc)
        .expect("failed to create media stream configuration");

    let StreamConfiguration::Video(video_stream_configuration) = media_stream_configuration.stream_configuration;

    assert_eq!(video_stream_configuration.custom_width, 1024);
    assert_eq!(video_stream_configuration.custom_height, 768);
}

#[test]
fn video_stream_configuration_chooses_custom_width_and_height_from_config_if_set() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_custom_dimensions(1920, 1080)
        .with_video_payload_collection(make_valid_video_payload_collection(
            100, 1, // Corresponds to 1024x768
            14,
        ))
        .build_video_blob();

    let media_stream_configuration = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc)
        .expect("failed to create media stream configuration");

    let StreamConfiguration::Video(video_stream_configuration) = media_stream_configuration.stream_configuration;

    assert_eq!(video_stream_configuration.custom_width, 1920);
    assert_eq!(video_stream_configuration.custom_height, 1080);
}

#[test]
fn video_stream_configuration_chooses_custom_width_and_height_from_video_rules_if_it_is_zeroes_in_config() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_custom_dimensions(0, 0)
        .with_video_payload_collection(make_valid_video_payload_collection(
            100, 1, // Corresponds to 1024x768
            14,
        ))
        .build_video_blob();

    let media_stream_configuration = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc)
        .expect("failed to create media stream configuration");

    let StreamConfiguration::Video(video_stream_configuration) = media_stream_configuration.stream_configuration;

    assert_eq!(video_stream_configuration.custom_width, 1024);
    assert_eq!(video_stream_configuration.custom_height, 768);
}

#[test]
fn video_stream_configuration_with_all_bandwidth_variants() {
    let remote_ssrc = 0x12345678;
    let local_ssrc = 0x1234;
    let stream_type = StreamType::Video { support_60_fps: true };

    let media_blob = MediaBlobBuilder::new(remote_ssrc)
        .with_bandwidth_setting(BandwidthSetting {
            configuration: 0xFFFFFFFF,
            max_bandwidth: 12345678,
            configuration_extension: Some(0xFFFFFFFF),
        })
        .build_video_blob();

    let media_stream_configuration = MediaStreamConfiguration::new(media_blob, stream_type, local_ssrc)
        .expect("failed to create media stream configuration");

    let expected_bandwidth_configuration = vec![
        BandwidthConfiguration {
            arbiter_mode: 0,
            connection_type: 3,
            max_bandwidth: 12345678,
            is_default_mode: true,
        },
        BandwidthConfiguration {
            arbiter_mode: 0,
            connection_type: 2,
            max_bandwidth: 12345678,
            is_default_mode: true,
        },
        BandwidthConfiguration {
            arbiter_mode: 1,
            connection_type: 3,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 1,
            connection_type: 2,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 3,
            connection_type: 3,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 3,
            connection_type: 2,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 1,
            connection_type: 1,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 3,
            connection_type: 1,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 0,
            connection_type: 1,
            max_bandwidth: 12345678,
            is_default_mode: true,
        },
        BandwidthConfiguration {
            arbiter_mode: 1,
            connection_type: 0,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 3,
            connection_type: 0,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 0,
            connection_type: 0,
            max_bandwidth: 12345678,
            is_default_mode: true,
        },
        BandwidthConfiguration {
            arbiter_mode: 4,
            connection_type: 4,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 5,
            connection_type: 4,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 4,
            connection_type: 5,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 5,
            connection_type: 5,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 1,
            connection_type: 6,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 6,
            connection_type: 4,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 6,
            connection_type: 5,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 7,
            connection_type: 3,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
        BandwidthConfiguration {
            arbiter_mode: 5,
            connection_type: 7,
            max_bandwidth: 12345678,
            is_default_mode: false,
        },
    ];

    pretty_assertions::assert_eq!(
        media_stream_configuration.remote_bandwidth_configurations,
        expected_bandwidth_configuration
    );
}
