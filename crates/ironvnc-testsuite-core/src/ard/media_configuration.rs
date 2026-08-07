use ironard_avc_pdu::{
    BandwidthSetting, HdrModes, LocalConfiguration, MediaBlob, VideoPayloadSettings, VideoRuleCollection, VideoSettings,
};
use proptest::arbitrary::any;
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, prop};
use proptest::prop_oneof;

fn parameter_set() -> impl Strategy<Value = u32> {
    // The upper 28 bits are fully random, and the lower 4 bits are in the range `1..16`.
    (1u32..=0xF).prop_flat_map(|low_bits| (0..=(u32::MAX >> 4)).prop_map(move |high_bits| (high_bits << 4) | low_bits))
}

fn hdr_modes_supported() -> impl Strategy<Value = u32> {
    let hdr_mask = u32::from((HdrModes::MODE_1 | HdrModes::MODE_4).bits());

    (
        any::<u32>(),
        prop_oneof![
            Just(u32::from(HdrModes::MODE_1.bits())),
            Just(u32::from(HdrModes::MODE_4.bits())),
            Just(u32::from((HdrModes::MODE_1 | HdrModes::MODE_4).bits())),
        ],
    )
        .prop_map(move |(val, mask)| {
            // Clear the HDR mode bits from the random value, then set the chosen HDR modes.
            (val & !hdr_mask) | mask
        })
}

fn video_rule_collection() -> impl Strategy<Value = VideoRuleCollection> {
    (
        any::<i32>(),         // transport
        any::<i32>(),         // operation
        any::<u32>(),         // formats
        any::<u32>(),         // preferred_format
        any::<Option<u32>>(), // formats_ext1
        any::<Option<u32>>(), // preferred_formats_ext1
    )
        .prop_map(
            |(transport, operation, formats, preferred_format, formats_ext1, preferred_formats_ext1)| {
                VideoRuleCollection {
                    transport,
                    operation,
                    formats,
                    preferred_format,
                    formats_ext1,
                    preferred_formats_ext1,
                }
            },
        )
}

fn valid_video_rule_collection() -> impl Strategy<Value = VideoRuleCollection> {
    // Bits that indicate the video rules: 0-18 and 20-22.
    // This strategy ensures that at least one of those bits is set
    // by forcing 0 bit to always by present as a safe baseline.
    let formats_strategy = any::<u32>().prop_map(|val| val | 0x01);

    (
        formats_strategy,     // formats: at least one of the bits that indicate the video rule is set
        any::<u32>(),         // preferred_format
        any::<Option<u32>>(), // formats_ext1
        any::<Option<u32>>(), // preferred_formats_ext1
    )
        .prop_map(
            |(formats, preferred_format, formats_ext1, preferred_formats_ext1)| VideoRuleCollection {
                transport: 1,
                operation: 1,
                formats,
                preferred_format,
                formats_ext1,
                preferred_formats_ext1,
            },
        )
}

fn video_payload_settings() -> impl Strategy<Value = VideoPayloadSettings> {
    (
        96u32..=127,                         // payload
        vec(video_rule_collection(), 1..=5), // video_rules_collections
        valid_video_rule_collection(),       // at least one valid rule collection
        any::<String>(),                     // feature_string
        parameter_set(),                     // parameter_set
    )
        .prop_map(
            |(payload, mut video_rules_collections, valid_video_rule_collection, feature_string, parameter_set)| {
                VideoPayloadSettings {
                    payload,
                    video_rules_collections: {
                        // Avoid vector re-allocation by replacing the element instead of pushing it.
                        *video_rules_collections
                            .first_mut()
                            .expect("first element is always present") = valid_video_rule_collection;
                        video_rules_collections
                    },
                    feature_string,
                    parameter_set,
                }
            },
        )
}

fn screen_settings() -> impl Strategy<Value = VideoSettings> {
    prop::option::of(1u32..=8u32).prop_flat_map(move |tiles_per_frame| {
        let effective_tiles = tiles_per_frame.unwrap_or(4);
        let max_ssrc = u32::MAX - effective_tiles + 1;

        (
            1u32..=max_ssrc,                     // rtp_ssrc
            any::<bool>(),                       // allow_rtcpfb
            Just(tiles_per_frame),               // tiles_per_frame
            any::<bool>(),                       // ltrp_enabled
            any::<u32>(),                        // pixel_formats
            hdr_modes_supported(),               // hdr_modes_supported
            any::<Option<u32>>(),                // custom_video_width
            any::<Option<u32>>(),                // custom_video_height
            any::<Option<bool>>(),               // fec_enabled
            any::<Option<bool>>(),               // rtx_enabled
            any::<Option<bool>>(),               // black_frame_on_clear_screen_enabled
            vec(video_payload_settings(), 1..5), // video_payload_settings
        )
            .prop_map(
                |(
                    rtp_ssrc,
                    allow_rtcpfb,
                    tiles_per_frame,
                    ltrp_enabled,
                    pixel_formats,
                    hdr_modes_supported,
                    custom_video_width,
                    custom_video_height,
                    fec_enabled,
                    rtx_enabled,
                    black_frame_on_clear_screen_enabled,
                    video_payload_settings,
                )| VideoSettings {
                    rtp_ssrc,
                    allow_rtcpfb,
                    video_payload_collections: video_payload_settings,
                    custom_video_width,
                    custom_video_height,
                    tiles_per_frame,
                    ltrp_enabled,
                    pixel_formats,
                    hdr_modes_supported,
                    fec_enabled,
                    rtx_enabled,
                    black_frame_on_clear_screen_enabled,
                },
            )
    })
}

fn bandwidth_settings() -> impl Strategy<Value = Vec<BandwidthSetting>> {
    vec(
        (any::<u32>(), any::<u32>(), any::<Option<u32>>()).prop_map(
            |(configuration, max_bandwidth, configuration_extension)| BandwidthSetting {
                configuration,
                max_bandwidth,
                configuration_extension,
            },
        ),
        0..5,
    )
}

fn video_media_blob() -> impl Strategy<Value = MediaBlob> {
    (
        any::<Option<bool>>(), // allow_dynamic_bitrate
        any::<Option<bool>>(), // allow_contents
        screen_settings(),
        any::<Option<String>>(), // user_agent
        any::<Option<String>>(), // baseband_codec
        any::<Option<u32>>(),    // baseband_codec_sample_rate
        bandwidth_settings(),
        any::<Option<u64>>(), // ntp_time
        any::<u32>(),         // blob_version
        any::<u32>(),         // media_control_info_version
        any::<Option<u32>>(), // access_network_type
    )
        .prop_map(
            |(
                allow_dynamic_bitrate,
                allow_contents,
                screen_settings,
                user_agent,
                baseband_codec,
                baseband_codec_sample_rate,
                bandwidth_settings,
                ntp_time,
                blob_version,
                media_control_info_version,
                access_network_type,
            )| MediaBlob {
                allow_dynamic_bitrate,
                allow_contents,
                audio_settings: None,
                video_settings: None,
                screen_settings: Some(screen_settings),
                user_agent,
                baseband_codec,
                baseband_codec_sample_rate,
                bandwidth_settings,
                caption_settings: None,
                multiway_audio_streams: Vec::new(),
                moments_settings: None,
                ntp_time,
                blob_version,
                multiway_video_streams: Vec::new(),
                media_control_info_version,
                face_time_settings: None,
                access_network_type,
            },
        )
}

fn media_blob_and_local_ssrc() -> impl Strategy<Value = (MediaBlob, u32)> {
    video_media_blob().prop_flat_map(|media_blob| {
        let effective_tiles = media_blob
            .screen_settings
            .as_ref()
            .and_then(|settings| settings.tiles_per_frame)
            .unwrap_or_else(|| u32::from(LocalConfiguration::default().tiles_per_frame));
        let max_local_ssrc = u32::MAX - effective_tiles + 1;
        (Just(media_blob), 1u32..=max_local_ssrc)
    })
}

pub fn video_media_blob_and_local_ssrc_and_supports_60_fps() -> impl Strategy<Value = (MediaBlob, u32, bool)> {
    (media_blob_and_local_ssrc(), any::<bool>())
        .prop_map(|((blob, local_ssrc), supports_60_fps)| (blob, local_ssrc, supports_60_fps))
}
