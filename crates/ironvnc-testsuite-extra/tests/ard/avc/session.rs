use bytes::{Bytes, BytesMut};
use ironard_avc_impl::{
    ArdAvcEvent, ArdAvcMessage, ArdAvcNewVideoPacketAction, ArdAvcPreset, ArdAvcVideoSession, Clock, HevcVideoDecoder,
    media_stream,
};
use ironard_avc_pdu::{
    ArdAvc, ArdAvcMediaStreamAnswer, ArdAvcMediaStreamAnswerFlags, ArdAvcServerSettings, ArdAvcSettingsVideoFlags,
    HevcHeader, HevcNalUnitType, MediaBlob,
};
use ironvnc_core::{Encode as _, EncodingId, PixelFormat, RectangleHeader, VncSlice, WriteBuf, define_encoding_set};
use ironvnc_graphics::PixelLayout;
use ironvnc_rfc6143_pdu::initialisation::Rfc6143OwnedServerInit;
use ironvnc_session::{ReadyToProcess, Session, SessionEvent, SessionResult};
use ironvnc_testsuite_extra::make_rand;
use ironvnc_testsuite_extra::mock::MockClock;
use rtc_rtcp::source_description::SdesType;
use time::{Duration, OffsetDateTime};

use crate::ard::DummyVideoDecoder;
use crate::ard::avc::media_session::get_receiver_report_and_source_description_from_session_events;
use crate::common::{session_digest_framebuffer_update, session_perform_action};

const UDP_IPV4_HEADER_SIZE: usize = 28;
const AES_256_CM_HMAC_SHA1_80_AUTH_KEY_LEN: usize = 20;

// TODO: Add out-of-order packet handling tests.

fn build_rtp_packet(remote_ssrc: u32, sequence_number: u16, decoding_order: u16) -> (Bytes, usize) {
    let mut packet = BytesMut::from([0x80, 0x64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].as_slice());

    packet[2..4].copy_from_slice(&sequence_number.to_be_bytes());
    packet[8..12].copy_from_slice(&remote_ssrc.to_be_bytes());
    packet[14..16].copy_from_slice(&decoding_order.to_be_bytes());

    packet[12..14].copy_from_slice(
        &HevcHeader {
            nal_unit_type: HevcNalUnitType::VPS,
            temporal_id: 0,
        }
        .encode_vec()
        .unwrap(),
    );

    let network_packet_size = packet.len() + UDP_IPV4_HEADER_SIZE + AES_256_CM_HMAC_SHA1_80_AUTH_KEY_LEN;

    (packet.freeze(), network_packet_size)
}

fn build_rtcp_sender_report_packet(sender_ssrc: u32, source_ssrc: u32, ntp_time: u64) -> (Bytes, usize) {
    #[rustfmt::skip]
    let mut packet = BytesMut::from(
        [
            0x81, 0xC8, 0x00, 0x0C, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0x00, 0x00, 0x5C, 0x4B, 0x00, 0x00, 0x00, 0x6D, 0x00, 0x01,
            0xCA, 0xB2, 0, 0, 0, 0, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // SR packet
            0x81, 0xCA, 0x00, 0x02, 0, 0, 0, 0, 0x01, 0x00, 0x00, 0x00, // SDES packet
        ]
        .as_slice(),
    );

    // Set SSRCs and NTP time for SR packet
    packet[4..8].copy_from_slice(&sender_ssrc.to_be_bytes());
    packet[8..16].copy_from_slice(&ntp_time.to_be_bytes());
    packet[28..32].copy_from_slice(&source_ssrc.to_be_bytes());

    // Set SSRC for SDES packet
    packet[56..60].copy_from_slice(&sender_ssrc.to_be_bytes());

    let network_packet_size = packet.len() + UDP_IPV4_HEADER_SIZE + AES_256_CM_HMAC_SHA1_80_AUTH_KEY_LEN;

    (packet.freeze(), network_packet_size)
}

fn bootstrap_avc_session<T: HevcVideoDecoder + 'static>(
    video_remote_ssrc: u32,
    audio_remote_ssrc: u32,
    clock: Option<Box<dyn Clock>>,
    decoder: Box<T>,
) -> SessionResult<(Session, ReadyToProcess)> {
    define_encoding_set! {
        pub struct ArdAvcSessionEncodingSet => enum ArdAvcSessionEncoding {
            ArdAvc,
        }
    }

    let mut ard_avc_preset = ArdAvcPreset::new_with_custom_hevc_decoder(make_rand(), |_| Ok(decoder));

    if let Some(clock) = clock {
        ard_avc_preset = ard_avc_preset.with_clock(clock);
    }

    let (mut session, must_poll) = Session::builder(
        Box::new(Rfc6143OwnedServerInit {
            framebuffer_width: 1,
            framebuffer_height: 1,
            pixel_format: PixelFormat::RGB888LE,
            name: "".into(),
        }),
        PixelLayout::Rgba,
    )
    .with_encoding_set(ArdAvcSessionEncodingSet)
    .with_preset(ard_avc_preset)
    .build()
    .expect("SessionBuilder::build shouldn't fail with valid parameters");

    let ready_to_process = session.poll_end(must_poll);
    let mut out = WriteBuf::new();

    let avc_rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: EncodingId::ARD_AVC,
    };

    let avc_server_settings = ArdAvc::Settings(ArdAvcServerSettings {
        version: 1,
        flags: 0,
        audio_port: 5900,
        audio_flags: 1,
        video_port: 5901,
        video_flags: ArdAvcSettingsVideoFlags::VIDEO_SUPPORTED,
        video2_port: 0,
        video2_flags: ArdAvcSettingsVideoFlags::empty(),
        unknown: Default::default(),
    });

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        avc_rectangle_header,
        avc_server_settings,
        ready_to_process,
        &mut out,
    )?;

    let avc_media_stream_answer = ArdAvc::AnswerMessage(ArdAvcMediaStreamAnswer {
        version: 2,
        message_flags: ArdAvcMediaStreamAnswerFlags::VIDEO_SUPPORTS_60FPS,
        audio_stream: media_stream(MediaBlob::predefined_audio(audio_remote_ssrc).encode_proto())?.into(),
        video_stream: media_stream(MediaBlob::predefined_video(video_remote_ssrc).encode_proto())?.into(),
        video2_stream: VncSlice::default(),
    });

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        avc_rectangle_header,
        avc_media_stream_answer,
        ready_to_process,
        &mut out,
    )?;

    Ok((session, ready_to_process))
}

/// Asserts that RTP packets were processed by the correct media sessions.
///
/// After the packet is processed, its sequence number is stored in the media session state.
/// The session selection is therefore validated by comparing the `last_rtp_sequence_number`
/// saved in each media session with the expected sequence number.
fn assert_media_sessions_processed_rtp_packets<T: HevcVideoDecoder + 'static>(
    session: &mut Session,
    remote_ssrc: u32,
    expected_rtp_sequence_numbers: &[Option<u32>; 4],
) {
    let video_session = session
        .ctx_mut()
        .extensions
        .get_mut::<ArdAvcVideoSession<T>>()
        .expect("failed to get `ArdAvcVideoSession` from extensions");
    let video_handler = &mut video_session.video_handler;

    for (rtp_sequence_number, ssrc) in expected_rtp_sequence_numbers.iter().zip(remote_ssrc..) {
        let media_session = video_handler
            .media_session(ssrc)
            .expect("failed to get specific media session");

        if let Some(rtp_sequence_number) = rtp_sequence_number {
            assert!(media_session.is_recv_started());
            assert_eq!(media_session.last_rtp_sequence_number(), *rtp_sequence_number);
        } else {
            assert!(!media_session.is_recv_started());
        }
    }
}

/// Asserts that RTCP Sender Reports were processed by the correct media sessions.
///
/// After the RTCP Sender Report is processed, the sender report ntp time is stored in the media session state.
/// The session selection is therefore validated by comparing the `last_sender_report_ntp_time`
/// saved in each media session with the expected ntp time.
fn assert_media_sessions_processed_rtcp_sender_reports<T: HevcVideoDecoder + 'static>(
    session: &mut Session,
    remote_ssrc: u32,
    expected_sender_report_ntp_times: &[u64; 4],
) {
    let video_session = session
        .ctx_mut()
        .extensions
        .get_mut::<ArdAvcVideoSession<T>>()
        .expect("failed to get `ArdAvcVideoSession` from extensions");
    let video_handler = &mut video_session.video_handler;

    for (sender_report_ntp_time, ssrc) in expected_sender_report_ntp_times.iter().zip(remote_ssrc..) {
        let media_session = video_handler
            .media_session(ssrc)
            .expect("failed to get specific media session");

        assert_eq!(media_session.last_sender_report_ntp_time(), *sender_report_ntp_time);
    }
}

#[test]
fn avc_session_bootstrap_fails_when_tile_ssrcs_overflow() {
    let video_remote_ssrc = 0xFFFFFFFF;
    let result = bootstrap_avc_session(video_remote_ssrc, 0, None, Box::new(DummyVideoDecoder));

    // Expect session bootstrap to fail: computing per-tile SSRCs (base SSRC + tile index)
    // would overflow u32 for `base SSRC = 0xFFFFFFFF` with 4 tiles per frame.
    assert!(result.is_err());
}

#[test]
fn rtp_packets_routed_to_correct_media_session() {
    let video_remote_ssrc = 0x1234;

    let mock_clock = MockClock::new(OffsetDateTime::UNIX_EPOCH);
    let (mut session, ready_to_process) = bootstrap_avc_session(
        video_remote_ssrc,
        0,
        Some(Box::new(mock_clock.clone())),
        Box::new(DummyVideoDecoder),
    )
    .unwrap();
    let mut out = WriteBuf::new();

    let (video_rtp_tile_0, video_rtp_tile_0_network_packet_size) = build_rtp_packet(video_remote_ssrc, 5, 1);
    let (video_rtp_tile_1, video_rtp_tile_1_network_packet_size) = build_rtp_packet(video_remote_ssrc + 1, 2, 2);

    let (ready_to_process, session_events) = session_perform_action(
        &mut session,
        ArdAvcNewVideoPacketAction(ArdAvcMessage {
            bytes: video_rtp_tile_0,
            network_packet_size: video_rtp_tile_0_network_packet_size,
            is_rtp: true,
            arrival_time: OffsetDateTime::UNIX_EPOCH,
        }),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_eq!(session_events.len(), 1);
    assert!(matches!(
        &session_events[0],
        SessionEvent::Custom(ext) if matches!(ext.downcast_ref(), Some(&ArdAvcEvent::ArdAvcVideoRtcpResponse(_)))
    ));

    // The second packet is handled 6 seconds after the first, so the receiver report is sent.
    mock_clock.update_time(OffsetDateTime::UNIX_EPOCH + Duration::seconds(6));

    let (_, session_events) = session_perform_action(
        &mut session,
        ArdAvcNewVideoPacketAction(ArdAvcMessage {
            bytes: video_rtp_tile_1,
            network_packet_size: video_rtp_tile_1_network_packet_size,
            is_rtp: true,
            arrival_time: OffsetDateTime::UNIX_EPOCH,
        }),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_eq!(session_events.len(), 1);
    assert!(matches!(
        &session_events[0],
        SessionEvent::Custom(ext) if matches!(ext.downcast_ref(), Some(&ArdAvcEvent::ArdAvcVideoRtcpResponse(_)))
    ));

    assert_media_sessions_processed_rtp_packets::<DummyVideoDecoder>(
        &mut session,
        video_remote_ssrc,
        &[Some(5), Some(2), None, None],
    );
}

#[test]
fn rtcp_packet_routed_to_correct_media_session() {
    let video_remote_ssrc = 0x1234;

    let (mut session, ready_to_process) =
        bootstrap_avc_session(video_remote_ssrc, 0, None, Box::new(DummyVideoDecoder)).unwrap();
    let mut out = WriteBuf::new();

    let sender_report_ntp_time_tile_1 = 17103847414651664384;
    let sender_report_ntp_time_tile_2 = 17103847414651664391;

    let (video_rtcp_tile_1, video_rtcp_tile_1_network_packet_size) =
        build_rtcp_sender_report_packet(video_remote_ssrc + 1, 0, sender_report_ntp_time_tile_1);
    let (video_rtcp_tile_2, video_rtcp_tile_2_network_packet_size) =
        build_rtcp_sender_report_packet(video_remote_ssrc + 2, 0, sender_report_ntp_time_tile_2);

    let (ready_to_process, session_events) = session_perform_action(
        &mut session,
        ArdAvcNewVideoPacketAction(ArdAvcMessage {
            bytes: video_rtcp_tile_1,
            network_packet_size: video_rtcp_tile_1_network_packet_size,
            is_rtp: false,
            arrival_time: OffsetDateTime::UNIX_EPOCH,
        }),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    // RTCP packet processing does not generate session events.
    assert!(session_events.is_empty());

    let (_, session_events) = session_perform_action(
        &mut session,
        ArdAvcNewVideoPacketAction(ArdAvcMessage {
            bytes: video_rtcp_tile_2,
            network_packet_size: video_rtcp_tile_2_network_packet_size,
            is_rtp: false,
            arrival_time: OffsetDateTime::UNIX_EPOCH,
        }),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    // RTCP packet processing does not generate session events.
    assert!(session_events.is_empty());

    assert_media_sessions_processed_rtcp_sender_reports::<DummyVideoDecoder>(
        &mut session,
        video_remote_ssrc,
        &[0, sender_report_ntp_time_tile_1, sender_report_ntp_time_tile_2, 0],
    );
}

#[test]
fn rtp_packet_with_unknown_ssrc_is_skipped() {
    let video_remote_ssrc = 0x1234;

    let (mut session, ready_to_process) =
        bootstrap_avc_session(video_remote_ssrc, 0, None, Box::new(DummyVideoDecoder)).unwrap();
    let mut out = WriteBuf::new();

    // The video RTP packet with an SSRC just below the first valid SSRC.
    let (video_rtp_1, video_rtp_1_network_packet_size) = build_rtp_packet(video_remote_ssrc - 1, 5, 1);

    // The video RTP packet with an SSRC just above the last valid SSRC.
    let (video_rtp_2, video_rtp_2_network_packet_size) = build_rtp_packet(
        video_remote_ssrc + u32::from(MediaBlob::VIDEO_BLOB_TILES_PER_FRAME),
        5,
        1,
    );

    let (ready_to_process, session_events) = session_perform_action(
        &mut session,
        ArdAvcNewVideoPacketAction(ArdAvcMessage {
            bytes: video_rtp_1,
            network_packet_size: video_rtp_1_network_packet_size,
            is_rtp: true,
            arrival_time: OffsetDateTime::UNIX_EPOCH,
        }),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    // RTP packet processing is skipped, so it does not generate session events.
    assert!(session_events.is_empty());

    let (_, session_events) = session_perform_action(
        &mut session,
        ArdAvcNewVideoPacketAction(ArdAvcMessage {
            bytes: video_rtp_2,
            network_packet_size: video_rtp_2_network_packet_size,
            is_rtp: true,
            arrival_time: OffsetDateTime::UNIX_EPOCH,
        }),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    // RTP packet processing is skipped, so it does not generate session events.
    assert!(session_events.is_empty());

    assert_media_sessions_processed_rtp_packets::<DummyVideoDecoder>(
        &mut session,
        video_remote_ssrc,
        &[None, None, None, None],
    );
}

#[test]
fn rtcp_packet_with_unknown_ssrc_is_skipped() {
    let video_remote_ssrc = 0x1234;

    let (mut session, ready_to_process) =
        bootstrap_avc_session(video_remote_ssrc, 0, None, Box::new(DummyVideoDecoder)).unwrap();
    let mut out = WriteBuf::new();

    // The video RTCP packet with unknown SSRC.
    let (video_rtcp, video_rtcp_network_packet_size) = build_rtcp_sender_report_packet(
        video_remote_ssrc + u32::from(MediaBlob::VIDEO_BLOB_TILES_PER_FRAME),
        0,
        0,
    );

    let (_, session_events) = session_perform_action(
        &mut session,
        ArdAvcNewVideoPacketAction(ArdAvcMessage {
            bytes: video_rtcp,
            network_packet_size: video_rtcp_network_packet_size,
            is_rtp: false,
            arrival_time: OffsetDateTime::UNIX_EPOCH,
        }),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    // RTCP packet processing is skipped, so it does not generate session events.
    assert!(session_events.is_empty());

    assert_media_sessions_processed_rtcp_sender_reports::<DummyVideoDecoder>(
        &mut session,
        video_remote_ssrc,
        &[0, 0, 0, 0],
    );
}

#[test]
fn rtcp_receiver_report_sent_only_after_interval_elapses() {
    let video_remote_ssrc = 0x1234;

    let mock_clock = MockClock::new(OffsetDateTime::UNIX_EPOCH);
    let (mut session, ready_to_process) = bootstrap_avc_session(
        video_remote_ssrc,
        0,
        Some(Box::new(mock_clock.clone())),
        Box::new(DummyVideoDecoder),
    )
    .unwrap();
    let mut out = WriteBuf::new();

    let (video_rtp, video_rtp_network_packet_size) = build_rtp_packet(video_remote_ssrc, 1, 1);

    // The RTCP report is always sent after processing the first RTP packet.
    let (ready_to_process, session_events) = session_perform_action(
        &mut session,
        ArdAvcNewVideoPacketAction(ArdAvcMessage {
            bytes: video_rtp.clone(),
            network_packet_size: video_rtp_network_packet_size,
            is_rtp: true,
            arrival_time: OffsetDateTime::UNIX_EPOCH,
        }),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_eq!(session_events.len(), 1);
    assert!(matches!(
        &session_events[0],
        SessionEvent::Custom(ext) if matches!(ext.downcast_ref(), Some(&ArdAvcEvent::ArdAvcVideoRtcpResponse(_)))
    ));

    // The RTCP report is not sent, because second RTP packet is handled 3 seconds after the first (interval is 5).
    mock_clock.update_time(OffsetDateTime::UNIX_EPOCH + Duration::seconds(3));

    let (ready_to_process, session_events) = session_perform_action(
        &mut session,
        ArdAvcNewVideoPacketAction(ArdAvcMessage {
            bytes: video_rtp.clone(),
            network_packet_size: video_rtp_network_packet_size,
            is_rtp: true,
            arrival_time: OffsetDateTime::UNIX_EPOCH,
        }),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_eq!(session_events.len(), 0);

    // The RTCP report is sent, because third RTP packet is handled 3 + 3 = 6 seconds after the first (interval is 5).
    mock_clock.update_time(OffsetDateTime::UNIX_EPOCH + Duration::seconds(6));

    let (_, session_events) = session_perform_action(
        &mut session,
        ArdAvcNewVideoPacketAction(ArdAvcMessage {
            bytes: video_rtp,
            network_packet_size: video_rtp_network_packet_size,
            is_rtp: true,
            arrival_time: OffsetDateTime::UNIX_EPOCH,
        }),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_eq!(session_events.len(), 1);
    assert!(matches!(
        &session_events[0],
        SessionEvent::Custom(ext) if matches!(ext.downcast_ref(), Some(&ArdAvcEvent::ArdAvcVideoRtcpResponse(_)))
    ));
}

#[test]
fn rtcp_receiver_report_correct_packets_lost() {
    let video_remote_ssrc = 0x1234;

    let mock_clock = MockClock::new(OffsetDateTime::UNIX_EPOCH);
    let (mut session, ready_to_process) = bootstrap_avc_session(
        video_remote_ssrc,
        0,
        Some(Box::new(mock_clock.clone())),
        Box::new(DummyVideoDecoder),
    )
    .unwrap();
    let mut out = WriteBuf::new();

    let (video_rtp_1, video_rtp_1_network_packet_size) = build_rtp_packet(video_remote_ssrc, 1, 1);
    let (video_rtp_2, video_rtp_2_network_packet_size) = build_rtp_packet(video_remote_ssrc, 5, 1);

    let (ready_to_process, session_events) = session_perform_action(
        &mut session,
        ArdAvcNewVideoPacketAction(ArdAvcMessage {
            bytes: video_rtp_1,
            network_packet_size: video_rtp_1_network_packet_size,
            is_rtp: true,
            arrival_time: OffsetDateTime::UNIX_EPOCH,
        }),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (receiver_report, source_description) =
        get_receiver_report_and_source_description_from_session_events(session_events.iter().collect());

    assert_eq!(receiver_report.reports.len(), 1);
    assert_eq!(receiver_report.reports[0].ssrc, video_remote_ssrc);
    assert_eq!(receiver_report.reports[0].fraction_lost, 0);
    assert_eq!(receiver_report.reports[0].total_lost, 0);
    assert_eq!(receiver_report.reports[0].last_sequence_number, 1);

    assert_eq!(source_description.chunks.len(), 1);
    assert_eq!(source_description.chunks[0].items.len(), 1);
    assert_eq!(source_description.chunks[0].items[0].sdes_type, SdesType::SdesCname);
    assert_eq!(source_description.chunks[0].items[0].text, Bytes::new());

    // The second packet is handled 6 seconds after the first, so the receiver report is sent.
    mock_clock.update_time(OffsetDateTime::UNIX_EPOCH + Duration::seconds(6));

    let (_, session_events) = session_perform_action(
        &mut session,
        ArdAvcNewVideoPacketAction(ArdAvcMessage {
            bytes: video_rtp_2,
            network_packet_size: video_rtp_2_network_packet_size,
            is_rtp: true,
            arrival_time: OffsetDateTime::UNIX_EPOCH,
        }),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (receiver_report, source_description) =
        get_receiver_report_and_source_description_from_session_events(session_events.iter().collect());

    assert_eq!(receiver_report.reports.len(), 1);
    assert_eq!(receiver_report.reports[0].ssrc, video_remote_ssrc);
    assert_eq!(receiver_report.reports[0].fraction_lost, 192);
    assert_eq!(receiver_report.reports[0].total_lost, 3);
    assert_eq!(receiver_report.reports[0].last_sequence_number, 5);

    assert_eq!(source_description.chunks.len(), 1);
    assert_eq!(source_description.chunks[0].items.len(), 1);
    assert_eq!(source_description.chunks[0].items[0].sdes_type, SdesType::SdesCname);
    assert_eq!(source_description.chunks[0].items[0].text, Bytes::new());
}
