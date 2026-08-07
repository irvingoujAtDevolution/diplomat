use ironard_avc_pdu::{
    AVCC_LENGTH_PREFIX_SIZE, AggregationPacket, HdrModes, HevcHeader, LocalConfiguration, MediaStreamConfiguration,
    NTP_UNIX_EPOCH_OFFSET, StreamConfiguration, StreamType, TilesPerFrame, VideoStreamConfiguration,
    ntp_time_from_unix, unix_time_from_ntp,
};
use ironvnc_core::{Decode as _, ReadCursor, WriteCursor};
use ironvnc_testsuite_core::ard::media_configuration::video_media_blob_and_local_ssrc_and_supports_60_fps;
use ironvnc_testsuite_core::ard::{
    aggregation_packet, fragmentation_nalu_with_temporal_id_and_payload, hevc_header_with_payload,
    ntp_timestamp_after_unix_epoch, offset_date_time_after_unix_epoch_and_before_ntp_max_possible,
};
use proptest::proptest;
use time::{Duration, OffsetDateTime};

const NTP_UNIX_EPOCH: u64 = NTP_UNIX_EPOCH_OFFSET << 32;

#[test]
fn ntp_unix_epoch_converts_to_unix_epoch() {
    let ntp_timestamp = NTP_UNIX_EPOCH;
    let unix_timestamp = unix_time_from_ntp(ntp_timestamp).unwrap();
    assert_eq!(unix_timestamp, OffsetDateTime::UNIX_EPOCH);
}

#[test]
fn ntp_timestamp_below_unix_epoch_fails() {
    let ntp_timestamp = NTP_UNIX_EPOCH - 0x00000001_00000000;
    let result = unix_time_from_ntp(ntp_timestamp);
    assert!(result.is_none());
}

#[test]
fn unix_timestamp_above_ntp_max_fails() {
    #[expect(
        clippy::as_conversions,
        reason = "the value is `u32::MAX - NTP_UNIX_EPOCH_OFFSET = 0x7C55817F`, which fits into i64"
    )]
    let max_unix_seconds = (u64::from(u32::MAX) - NTP_UNIX_EPOCH_OFFSET) as i64;
    let unix_timestamp = OffsetDateTime::UNIX_EPOCH + Duration::seconds(max_unix_seconds + 1);
    let result = ntp_time_from_unix(unix_timestamp);
    assert!(result.is_none());
}

#[test]
fn ntp_to_unix_round_trip() {
    proptest!(|(ntp_timestamp in ntp_timestamp_after_unix_epoch())| {
        let unix_timestamp = unix_time_from_ntp(ntp_timestamp).unwrap();
        let round_tripped_ntp_timestamp = ntp_time_from_unix(unix_timestamp).unwrap();

        let diff = ntp_timestamp.abs_diff(round_tripped_ntp_timestamp);

        // Allow a small difference due to precision loss in fractional part.
        // One Unix nanosecond approx equal to 4.29 NTP fractional units.
        // So a difference of 5 NTP units is within rounding error tolerance.
        assert!(diff <= 5);
    })
}

#[test]
fn unix_to_ntp_round_trip() {
    proptest!(|(unix_timestamp in offset_date_time_after_unix_epoch_and_before_ntp_max_possible())| {
        let ntp_timestamp = ntp_time_from_unix(unix_timestamp).unwrap();
        let round_tripped_unix_timestamp = unix_time_from_ntp(ntp_timestamp).unwrap();

        let diff = (unix_timestamp - round_tripped_unix_timestamp).abs();

        // Allow 1 nanosecond rounding error.
        assert!(diff <= Duration::nanoseconds(1));
    })
}

#[test]
fn video_media_blob_parsing() {
    proptest!(|((media_blob, local_ssrc, supports_60_fps) in video_media_blob_and_local_ssrc_and_supports_60_fps())| {
        let screen_settings = media_blob.screen_settings.clone().unwrap();
        let local_cfg = LocalConfiguration::default();

        let media_stream_cfg = MediaStreamConfiguration::new(
            media_blob,
            StreamType::Video { support_60_fps: supports_60_fps },
            local_ssrc,
        )
        .expect("failed to parse video media blob");

        // Fields derived from non-trivial formulas are not asserted here.
        // They are covered by dedicated unit tests. These fields are:
        // - `MediaStreamConfiguration.tx/rx_payload_type`: negotiated from the video rule collections
        // - `MediaStreamConfiguration.remote_bandwidth_configuration`: negotiated from bandwidth settings
        // - `VideoStreamConfiguration.tx/rx_feature_list_string`: negotiated from the video rule collections
        // - `VideoStreamConfiguration.custom_video_width/height`: negotiated from video rule collections if not provided in media blob

        assert_eq!(media_stream_cfg.local_ssrc, local_ssrc);
        assert_eq!(media_stream_cfg.remote_ssrc, screen_settings.rtp_ssrc);
        assert_eq!(media_stream_cfg.rtp_timeout_interval, None);
        assert!(media_stream_cfg.rtcp_enabled);
        assert_eq!(media_stream_cfg.rtcp_timeout_interval, Some(3.0));
        assert!((media_stream_cfg.rtcp_send_interval - 1.0).abs() < f32::EPSILON);
        assert_eq!(media_stream_cfg.jitter_buffer_mode, Some(0));
        assert!(media_stream_cfg.rate_adaptation_enabled);
        // tx and rx always carry the same payload type
        assert_eq!(media_stream_cfg.tx_payload_type, media_stream_cfg.rx_payload_type);

        let StreamConfiguration::Video(video_cfg) = media_stream_cfg.stream_configuration;

        let expected_video_hdr_mode = if screen_settings.hdr_modes_supported & 0x08 != 0 {
            HdrModes::MODE_4
        } else if screen_settings.hdr_modes_supported & 0x01 != 0 {
            HdrModes::MODE_1
        } else {
            panic!("provided HDR modes is not supported: {:#010x}", screen_settings.hdr_modes_supported);
        };
        assert_eq!(video_cfg.video_hdr_mode, expected_video_hdr_mode);
        assert_eq!(video_cfg.frame_rate, if supports_60_fps { 60 } else { 30 });
        // If the custom video width/height is `None` or `Some(0)`, it is negotiated from the video rule collections.
        // That case is covered by dedicated unit test.
        if let Some(custom_video_width) = screen_settings.custom_video_width && custom_video_width != 0 {
            assert_eq!(video_cfg.custom_width, custom_video_width);
        }
        if let Some(custom_video_height) = screen_settings.custom_video_height && custom_video_height != 0 {
            assert_eq!(video_cfg.custom_height, custom_video_height);
        }

        assert_eq!(video_cfg.pixel_format, VideoStreamConfiguration::DEFAULT_PIXEL_FORMAT);
        let expected_tiles = screen_settings
            .tiles_per_frame
            .map(TilesPerFrame::new)
            .transpose()
            .unwrap()
            .unwrap_or(local_cfg.tiles_per_frame);

        assert_eq!(video_cfg.tiles_per_frame, expected_tiles);
        assert_eq!(video_cfg.ltrp_enabled, screen_settings.ltrp_enabled);
        assert_eq!(video_cfg.fec_enabled, screen_settings.fec_enabled.unwrap_or(local_cfg.fec_enabled));
        assert_eq!(video_cfg.rtx_enabled, screen_settings.rtx_enabled.unwrap_or(local_cfg.rtx_enabled));

        assert_eq!(video_cfg.tx_codec_type, video_cfg.rx_codec_type);
        assert_eq!(video_cfg.tx_codec_type, u32::from(media_stream_cfg.tx_payload_type == 0x64));
        assert_eq!(video_cfg.tx_codec_feature_list_string, video_cfg.rx_codec_feature_list_string);

        assert_eq!(video_cfg.tx_min_bitrate, VideoStreamConfiguration::MIN_BANDWIDTH);
        assert_eq!(video_cfg.rx_min_bitrate, VideoStreamConfiguration::MIN_BANDWIDTH);
        assert_eq!(video_cfg.tx_max_bitrate, VideoStreamConfiguration::MAX_BANDWIDTH);
        assert_eq!(video_cfg.rx_max_bitrate, VideoStreamConfiguration::MAX_BANDWIDTH);
        assert!(!video_cfg.enable_cvo);
        assert_eq!(video_cfg.cvo_extension_id, 0);
        assert_eq!(video_cfg.key_frame_interval, 0);
        assert!(!video_cfg.is_video_protected);
        assert_eq!(video_cfg.video_resolution, 12);
        assert_eq!(video_cfg.remote_video_initial_orientation, 3);
        assert_eq!(
            video_cfg.should_send_black_frames_on_clear_screen,
            screen_settings.black_frame_on_clear_screen_enabled.unwrap_or(local_cfg.black_frame_on_clear_screen_enabled),
        );
    })
}

#[test]
fn aggregation_packet_avcc_framed_round_trip() {
    proptest!(|(aggregation_packet in aggregation_packet())| {
        let expected_length = aggregation_packet.avcc_framed_length();
        let mut dst = vec![0; expected_length];
        let mut cursor = WriteCursor::new(&mut dst);
        aggregation_packet.encode_avcc_framed(&mut cursor).expect("aggregation packet");
        assert!(cursor.eof());
        assert_eq!(cursor.pos(), expected_length);

        let mut cursor = ReadCursor::new(&dst);
        let decoded = AggregationPacket::decode_avcc_framed(&mut cursor).unwrap();

        assert_eq!(aggregation_packet, decoded);
        assert!(cursor.is_empty());
    })
}

#[test]
fn fragmentation_nalu_avcc_framed_encode() {
    proptest!(|((fragmentation_nalu, temporal_id, payload) in fragmentation_nalu_with_temporal_id_and_payload())| {
        let expected_length = fragmentation_nalu.avcc_framed_length(payload.len());
        let mut dst = vec![0; expected_length];
        let mut cursor = WriteCursor::new(&mut dst);
        fragmentation_nalu.encode_avcc_framed(temporal_id, payload.as_bytes(), &mut cursor).expect("fragmentation nalu");
        assert!(cursor.eof());
        assert_eq!(cursor.pos(), expected_length);

        let mut read_cursor = ReadCursor::new(&dst);
        if fragmentation_nalu.is_start {
            let encoded_length = usize::try_from(read_cursor.read_u32()).unwrap();
            assert_eq!(encoded_length, expected_length - AVCC_LENGTH_PREFIX_SIZE);

            let decoded_header = HevcHeader::decode_cursor(&mut read_cursor).unwrap();
            assert_eq!(decoded_header.temporal_id, temporal_id);
            assert_eq!(decoded_header.nal_unit_type, fragmentation_nalu.fragment_nalu);
        }

        let remaining_payload = read_cursor.read_remaining();
        assert_eq!(payload.as_bytes(), remaining_payload);
    })
}

#[test]
fn hevc_header_avcc_framed_round_trip() {
    proptest!(|((hevc_header, payload) in hevc_header_with_payload())| {
        let expected_length = HevcHeader::avcc_framed_length(payload.len());
        let mut dst = vec![0u8; expected_length];
        let mut cursor = WriteCursor::new(&mut dst);
        hevc_header.encode_avcc_framed(&payload, &mut cursor).expect("encode");
        assert!(cursor.eof());
        assert_eq!(cursor.pos(), expected_length);

        let mut cursor = ReadCursor::new(&dst);
        let (decoded_header, decoded_payload) = HevcHeader::decode_avcc_framed(&mut cursor).unwrap();
        assert_eq!(hevc_header, decoded_header);
        assert_eq!(payload, decoded_payload);
        assert!(cursor.is_empty());
    })
}
