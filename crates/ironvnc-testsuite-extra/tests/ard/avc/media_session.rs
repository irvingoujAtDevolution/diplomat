use bytes::{Bytes, BytesMut};
use ironard_avc_impl::{ArdAvcEvent, AvcMediaSession, FullIntraRequestType, MediaType, RtcpSendControlParameters};
use ironard_avc_pdu::NTP_UNIX_EPOCH_OFFSET;
use ironvnc_core::float_eq;
use ironvnc_session::SessionEvent;
use rtc_shared::marshal::Unmarshal as _;
use time::{Duration, OffsetDateTime};

use crate::ard::ArdSessionBuilder;

const NTP_UNIX_EPOCH: u64 = NTP_UNIX_EPOCH_OFFSET << 32;

pub(crate) fn get_rtcp_packet_bytes_from_session_events(session_events: Vec<&SessionEvent>) -> &[u8] {
    let session_event = session_events.first().expect("expected an RTCP receiver report event");

    let SessionEvent::Custom(extension) = session_event else {
        panic!("expected a custom event");
    };

    let ArdAvcEvent::ArdAvcVideoRtcpResponse(bytes) = extension
        .downcast_ref::<ArdAvcEvent>()
        .expect("expected an ArdAvcEvent")
    else {
        panic!("expected an ArdAvcVideoRtcpResponse event");
    };

    bytes
}

pub(crate) fn get_receiver_report_and_source_description_from_session_events(
    session_events: Vec<&SessionEvent>,
) -> (
    rtc_rtcp::receiver_report::ReceiverReport,
    rtc_rtcp::source_description::SourceDescription,
) {
    let bytes = get_rtcp_packet_bytes_from_session_events(session_events);

    let compound_packet = rtc_rtcp::compound_packet::CompoundPacket::unmarshal(&mut BytesMut::from(bytes))
        .expect("failed to unmarshal the RTCP compound packet");

    let receiver_report = compound_packet.0[0]
        .as_any()
        .downcast_ref::<rtc_rtcp::receiver_report::ReceiverReport>()
        .expect("expected a ReceiverReport packet")
        .clone();
    let source_description = compound_packet.0[1]
        .as_any()
        .downcast_ref::<rtc_rtcp::source_description::SourceDescription>()
        .expect("expected a SourceDescription packet")
        .clone();

    (receiver_report, source_description)
}

#[test]
fn ignore_fist_rtp_packet_with_sequence_id_zero() {
    let mut media_session = AvcMediaSession::new(0, 0, MediaType::Video);
    let first_rtp = &[0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let result = media_session
        .process_rtp(
            Bytes::from_static(first_rtp),
            first_rtp.len(),
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect("no failure is expected");
    // result is none because first packet with seq 0 is ignored.
    assert!(result.is_none());

    let second_rtp = &[0x80, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0];
    let result = media_session
        .process_rtp(
            Bytes::from_static(second_rtp),
            second_rtp.len(),
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect("no failure is expected");
    // result is "Some" because it's not the first packet with seq 0.
    assert!(result.is_some());
}

#[test]
fn handle_rtp_message() {
    let mut media_session = AvcMediaSession::new(0x3A34925A, 123, MediaType::Video);
    let rtp = &[
        0x90, 0xE4, 0xe3, 0x8f, 0x00, 0x00, 0x00, 0x00, 0x3a, 0x34, 0x92, 0x5a, 0x93, 0x11, 0x00, 0x01, 0x00, 0x0b,
        0xcc, 0x98, 0x60, 0x01, 0x55, 0xca, 0x00, 0x17, 0x40, 0x01, 0x0c, 0x01, 0xff, 0xff, 0x04, 0x08, 0x00, 0x00,
        0x03, 0x00, 0xbe, 0x08, 0x00, 0x00, 0x03, 0x00, 0x00, 0x99, 0x04, 0x30, 0x24, 0x00, 0x52, 0x42, 0x01, 0x01,
        0x04, 0x08, 0x00, 0x00, 0x03, 0x00, 0xbe, 0x08, 0x00, 0x00, 0x03, 0x00, 0x00, 0x99, 0x90, 0x00, 0x3c, 0x04,
        0x01, 0x10, 0xb1, 0x00, 0x87, 0x72, 0x29, 0x04, 0x57, 0x3f, 0x09, 0xe8, 0x5f, 0x50, 0xba, 0xb1, 0xb5, 0x70,
        0xfa, 0xba, 0x08, 0xd5, 0xd4, 0x13, 0xab, 0xaa, 0x0a, 0xd5, 0xd5, 0x41, 0x7a, 0xba, 0xaa, 0x0c, 0xd5, 0xd5,
        0x54, 0x1b, 0xab, 0xaa, 0xaa, 0x0e, 0xd5, 0xd5, 0x55, 0x41, 0xfa, 0xba, 0xaa, 0xaa, 0x04, 0x35, 0x75, 0x55,
        0x55, 0x29, 0xb8, 0x60, 0x68, 0x08, 0x04, 0x00, 0x07, 0x44, 0x01, 0xc0, 0x72, 0xf0, 0x5b, 0x24,
    ];

    let expected_payload = [
        0x60, 0x01, 0x55, 0xca, 0x00, 0x17, 0x40, 0x01, 0x0c, 0x01, 0xff, 0xff, 0x04, 0x08, 0x00, 0x00, 0x03, 0x00,
        0xbe, 0x08, 0x00, 0x00, 0x03, 0x00, 0x00, 0x99, 0x04, 0x30, 0x24, 0x00, 0x52, 0x42, 0x01, 0x01, 0x04, 0x08,
        0x00, 0x00, 0x03, 0x00, 0xbe, 0x08, 0x00, 0x00, 0x03, 0x00, 0x00, 0x99, 0x90, 0x00, 0x3c, 0x04, 0x01, 0x10,
        0xb1, 0x00, 0x87, 0x72, 0x29, 0x04, 0x57, 0x3f, 0x09, 0xe8, 0x5f, 0x50, 0xba, 0xb1, 0xb5, 0x70, 0xfa, 0xba,
        0x08, 0xd5, 0xd4, 0x13, 0xab, 0xaa, 0x0a, 0xd5, 0xd5, 0x41, 0x7a, 0xba, 0xaa, 0x0c, 0xd5, 0xd5, 0x54, 0x1b,
        0xab, 0xaa, 0xaa, 0x0e, 0xd5, 0xd5, 0x55, 0x41, 0xfa, 0xba, 0xaa, 0xaa, 0x04, 0x35, 0x75, 0x55, 0x55, 0x29,
        0xb8, 0x60, 0x68, 0x08, 0x04, 0x00, 0x07, 0x44, 0x01, 0xc0, 0x72, 0xf0, 0x5b, 0x24,
    ];

    let rtp_packet = media_session
        .process_rtp(Bytes::from_static(rtp), 180, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected")
        .expect("expected a processed RTP packet");

    assert!(rtp_packet.end_of_frame);
    assert_eq!(rtp_packet.payload_type, 0x64);
    assert_eq!(rtp_packet.sequence_id, 0xE38F);
    assert_eq!(rtp_packet.packet_timestamp, 0);
    assert_eq!(rtp_packet.packet_arrival_time, OffsetDateTime::UNIX_EPOCH);
    assert_eq!(rtp_packet.network_packet_size, 0xB4);
    assert_eq!(
        &*rtp_packet.extension,
        &[0x93, 0x11, 0x00, 0x01, 0x00, 0x0b, 0xcc, 0x98]
    );
    assert!(!rtp_packet.is_audio_duplicate);
    assert!(rtp_packet.is_first_packet);
    assert_eq!(&*rtp_packet.payload, &expected_payload);
}

#[test]
fn dont_account_duplicate() {
    let mut media_session = AvcMediaSession::new(0, 0, MediaType::Video);
    let mut rtp = vec![0x80, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0];
    let rtp_len = rtp.len();

    let result = media_session
        .process_rtp(Bytes::from(rtp.clone()), rtp_len, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected");
    assert!(result.is_some());

    let kbits_received = media_session.kbits_received();
    rtp[7] += 1; // simulate a duplicate by increasing the timestamp
    let result = media_session
        .process_rtp(
            Bytes::from(rtp),
            rtp_len,
            OffsetDateTime::UNIX_EPOCH.saturating_add(Duration::new(1, 0)),
        )
        .expect("no failure is expected")
        .expect("duplicate RTP packet should be detected");
    let kbits_received_after_duplicate = media_session.kbits_received();

    assert!(result.payload.is_empty());
    assert!(result.extension.is_empty());
    assert_eq!(kbits_received, kbits_received_after_duplicate);
    assert_eq!(media_session.unique_packets_count(), 1);
}

#[test]
fn detect_packet_loss() {
    let mut media_session = AvcMediaSession::new(0, 0, MediaType::Video);
    let mut rtp = vec![0x80, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0];
    let rtp_len = rtp.len();

    let result = media_session
        .process_rtp(Bytes::from(rtp.clone()), rtp_len, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected");
    assert!(result.is_some());

    rtp[3] += 200; // simulate a packet loss by increasing sequence number by 200.
    _ = media_session
        .process_rtp(
            Bytes::from(rtp),
            rtp_len,
            OffsetDateTime::UNIX_EPOCH.saturating_add(Duration::new(1, 0)),
        )
        .expect("no failure is expected")
        .expect("expected a processed RTP packet");

    assert_eq!(media_session.max_bursty_loss(), 199);
}

#[test]
fn packet_is_not_detected_lost_if_small_jump_in_sequence_id() {
    let mut media_session = AvcMediaSession::new(0, 0, MediaType::Video);
    let mut rtp = vec![0x80, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0];
    let rtp_len = rtp.len();

    let result = media_session
        .process_rtp(Bytes::from(rtp.clone()), rtp_len, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected");
    assert!(result.is_some());

    rtp[3] += 2; // Small jump in sequence number, should not be detected as lost packets.
    _ = media_session
        .process_rtp(
            Bytes::from(rtp),
            rtp_len,
            OffsetDateTime::UNIX_EPOCH.saturating_add(Duration::new(1, 0)),
        )
        .expect("no failure is expected")
        .expect("expected a processed RTP packet");

    assert_eq!(media_session.max_bursty_loss(), 0);
}

#[test]
fn unordered_packets_is_not_packets_loss() {
    let mut media_session = AvcMediaSession::new(0, 0, MediaType::Video);
    let mut rtp = vec![0x80, 0, 0, 5, 0, 0, 0, 1, 0, 0, 0, 0];
    let rtp_len = rtp.len();

    let result = media_session
        .process_rtp(Bytes::from(rtp.clone()), rtp_len, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected");
    assert!(result.is_some());

    rtp[3] -= 2; // Small jump in sequence number backward, should not be detected as lost packets.
    _ = media_session
        .process_rtp(
            Bytes::from(rtp),
            rtp_len,
            OffsetDateTime::UNIX_EPOCH.saturating_add(Duration::new(1, 0)),
        )
        .expect("no failure is expected")
        .expect("expected a processed RTP packet");

    assert_eq!(media_session.max_bursty_loss(), 0);
}

#[test]
fn sequence_id_overflow_is_not_packets_loss() {
    let mut media_session = AvcMediaSession::new(0, 0, MediaType::Video);
    let mut rtp = vec![0x80, 0, 0xFF, 0xFF, 0, 0, 0, 1, 0, 0, 0, 0];
    let rtp_len = rtp.len();

    let result = media_session
        .process_rtp(Bytes::from(rtp.clone()), rtp_len, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected");
    assert!(result.is_some());

    // Simulate sequence id overflow.
    rtp[2] = 0;
    rtp[3] = 1;
    _ = media_session
        .process_rtp(
            Bytes::from(rtp),
            rtp_len,
            OffsetDateTime::UNIX_EPOCH.saturating_add(Duration::new(1, 0)),
        )
        .expect("no failure is expected")
        .expect("expected a processed RTP packet");

    assert_eq!(media_session.max_bursty_loss(), 0);
}

#[test]
fn sequence_id_overflow_with_packet_loss_is_detect_as_packets_loss() {
    let mut media_session = AvcMediaSession::new(0, 0, MediaType::Video);
    let mut rtp = vec![0x80, 0, 0xFF, 0xFF, 0, 0, 0, 1, 0, 0, 0, 0];
    let rtp_len = rtp.len();

    let result = media_session
        .process_rtp(Bytes::from(rtp.clone()), rtp_len, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected");
    assert!(result.is_some());

    // Simulate sequence id overflow.
    rtp[2] = 0;
    rtp[3] = 200;
    _ = media_session
        .process_rtp(
            Bytes::from(rtp),
            rtp_len,
            OffsetDateTime::UNIX_EPOCH.saturating_add(Duration::new(1, 0)),
        )
        .expect("no failure is expected")
        .expect("expected a processed RTP packet");

    assert_eq!(media_session.max_bursty_loss(), 200);
}

#[test]
fn max_bursty_loss_report_the_biggest_patects_loss() {
    let mut media_session = AvcMediaSession::new(0, 0, MediaType::Video);
    let mut rtp = vec![0x80, 0, 0x00, 0x01, 0, 0, 0, 1, 0, 0, 0, 0];
    let rtp_len = rtp.len();

    let result = media_session
        .process_rtp(Bytes::from(rtp.clone()), rtp_len, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected");
    assert!(result.is_some());

    // Simulate sequence id overflow.
    rtp[2] = 0;
    rtp[3] = 101; // The first loss of 99 packets.
    _ = media_session
        .process_rtp(
            Bytes::from(rtp.clone()),
            rtp_len,
            OffsetDateTime::UNIX_EPOCH.saturating_add(Duration::new(1, 0)),
        )
        .expect("no failure is expected")
        .expect("expected a processed RTP packet");

    assert_eq!(media_session.max_bursty_loss(), 99);

    // Simulate sequence id overflow.
    rtp[2] = 0;
    rtp[3] = 150; // The next loss of 49 packets
    _ = media_session
        .process_rtp(
            Bytes::from(rtp),
            rtp_len,
            OffsetDateTime::UNIX_EPOCH.saturating_add(Duration::new(1, 0)),
        )
        .expect("no failure is expected")
        .expect("expected a processed RTP packet");

    assert_eq!(media_session.max_bursty_loss(), 99);
}

#[test]
fn reject_too_big_rtp() {
    let mut media_session = AvcMediaSession::new(0, 0, MediaType::Video);
    let mut rtp = vec![0x80, 0, 0x00, 0x01, 0, 0, 0, 1, 0, 0, 0, 0];
    rtp.extend_from_slice(&[0u8; 2000]);

    let result = media_session
        .process_rtp(Bytes::from(rtp), 2012, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected");
    assert!(result.is_none());
}

#[test]
fn calculate_jitter() {
    let mut media_session = AvcMediaSession::new(0, 0, MediaType::Video);
    let mut rtp = vec![0x80, 0, 0x00, 0x01, 0, 0, 0, 1, 0, 0, 0, 0];
    let rtp_len = rtp.len();

    let result = media_session
        .process_rtp(Bytes::from(rtp.clone()), rtp_len, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected");
    assert!(result.is_some());

    // Set the last RTCP Sender Report NTP timestamp after the first RTP packet,
    // as it is reset upon receiving the first RTP packet.
    media_session.set_last_sender_report_ntp_time(NTP_UNIX_EPOCH);

    rtp[3] += 1;
    rtp[7] += 1; // increase timestamp by 1
    _ = media_session
        .process_rtp(
            Bytes::from(rtp),
            rtp_len,
            OffsetDateTime::UNIX_EPOCH.saturating_add(Duration::new(0, 1)),
        )
        .expect("no failure is expected")
        .expect("expected a processed RTP packet");

    assert_eq!(media_session.max_jitter(), 1);
    assert!(float_eq!(media_session.average_jitter(), 0.5));
}

#[test]
fn send_rtcp_receiver_report_with_packet_lost() {
    // This test simulates receiving RTP packets with sequence numbers 1, 5, and 10 and sending
    // two RTCP reports to verify that both the fraction lost and total lost are calculated correctly.

    let (mut session, _) = ArdSessionBuilder::new().build();
    let remote_ssrc = 0x123;
    let local_ssrc = 0x456;
    let mut media_session = AvcMediaSession::new(remote_ssrc, local_ssrc, MediaType::Video);
    let rtp_first = vec![0x80, 0, 0x00, 0x01, 0, 0, 0, 1, 0, 0, 0x1, 0x23];
    let rtp_second = vec![0x80, 0, 0x00, 0x05, 0, 0, 0, 1, 0, 0, 0x1, 0x23];
    let rtp_third = vec![0x80, 0, 0x00, 0x0A, 0, 0, 0, 1, 0, 0, 0x1, 0x23];
    let rtp_first_len = rtp_first.len();
    let rtp_second_len = rtp_second.len();
    let rtp_third_len = rtp_third.len();

    let expected_receiver_report_first = rtc_rtcp::receiver_report::ReceiverReport {
        ssrc: local_ssrc,
        reports: vec![rtc_rtcp::reception_report::ReceptionReport {
            ssrc: remote_ssrc,
            fraction_lost: 0,
            total_lost: 0,
            last_sequence_number: 1,
            jitter: 0,
            last_sender_report: 0,
            delay: 0,
        }],
        profile_extensions: Bytes::new(),
    };
    let expected_receiver_report_second = rtc_rtcp::receiver_report::ReceiverReport {
        ssrc: local_ssrc,
        reports: vec![rtc_rtcp::reception_report::ReceptionReport {
            ssrc: remote_ssrc,
            // packets_lost_interval = 3, total_packets_interval = 4,
            // fraction_lost = (packets_lost_interval << 8) / total_packets_interval = (3 << 8) / 4 = 192
            fraction_lost: 192,
            total_lost: 3,
            last_sequence_number: 5,
            jitter: 0,
            last_sender_report: 0,
            delay: 0,
        }],
        profile_extensions: Bytes::new(),
    };
    let expected_receiver_report_third = rtc_rtcp::receiver_report::ReceiverReport {
        ssrc: local_ssrc,
        reports: vec![rtc_rtcp::reception_report::ReceptionReport {
            ssrc: remote_ssrc,
            // packets_lost_interval = 4, total_packets_interval = 5,
            // fraction_lost = (packets_lost_interval << 8) / total_packets_interval = (4 << 8) / 5 = 204
            fraction_lost: 204,
            total_lost: 7,
            last_sequence_number: 10,
            jitter: 0,
            last_sender_report: 0,
            delay: 0,
        }],
        profile_extensions: Bytes::new(),
    };
    let expected_source_description = rtc_rtcp::source_description::SourceDescription {
        chunks: vec![rtc_rtcp::source_description::SourceDescriptionChunk {
            source: local_ssrc,
            items: vec![rtc_rtcp::source_description::SourceDescriptionItem {
                sdes_type: rtc_rtcp::source_description::SdesType::SdesCname,
                text: Bytes::new(),
            }],
        }],
    };

    let result = media_session
        .process_rtp(Bytes::from(rtp_first), rtp_first_len, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected");
    assert!(result.is_some());

    media_session
        .send_rtcp(
            &mut session.ctx_mut().event_queue,
            RtcpSendControlParameters::ReceiverReport,
        )
        .expect("failed to send RTCP receiver report");

    let (receiver_report, source_description) =
        get_receiver_report_and_source_description_from_session_events(session.ctx().event_queue.inspect().collect());
    pretty_assertions::assert_eq!(receiver_report, expected_receiver_report_first);
    pretty_assertions::assert_eq!(source_description, expected_source_description);

    // Simulate the loss of 3 packets.
    let result = media_session
        .process_rtp(Bytes::from(rtp_second), rtp_second_len, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected");
    assert!(result.is_some());

    media_session
        .send_rtcp(
            &mut session.ctx_mut().event_queue,
            RtcpSendControlParameters::ReceiverReport,
        )
        .expect("failed to send RTCP receiver report");

    let (receiver_report, source_description) =
        get_receiver_report_and_source_description_from_session_events(session.ctx().event_queue.inspect().collect());
    pretty_assertions::assert_eq!(receiver_report, expected_receiver_report_second);
    pretty_assertions::assert_eq!(source_description, expected_source_description);

    // Simulate the loss of 4 more packets.
    let result = media_session
        .process_rtp(Bytes::from(rtp_third), rtp_third_len, OffsetDateTime::UNIX_EPOCH)
        .expect("no failure is expected");
    assert!(result.is_some());

    media_session
        .send_rtcp(
            &mut session.ctx_mut().event_queue,
            RtcpSendControlParameters::ReceiverReport,
        )
        .expect("failed to send RTCP receiver report");

    let (receiver_report, source_description) =
        get_receiver_report_and_source_description_from_session_events(session.ctx().event_queue.inspect().collect());
    pretty_assertions::assert_eq!(receiver_report, expected_receiver_report_third);
    pretty_assertions::assert_eq!(source_description, expected_source_description);
}

#[test]
fn send_full_idr_fir() {
    let (mut session, _) = ArdSessionBuilder::new().build();
    let remote_ssrc = 0x123;
    let local_ssrc = 0x456;
    let mut media_session = AvcMediaSession::new(remote_ssrc, local_ssrc, MediaType::Video);

    let mut expected_rtcp_packet = vec![0; 8];
    expected_rtcp_packet[0..4].copy_from_slice(&[0x80, 0xC0, 0x00, 0x01]);
    expected_rtcp_packet[4..8].copy_from_slice(&local_ssrc.to_be_bytes());

    media_session
        .send_rtcp(
            &mut session.ctx_mut().event_queue,
            RtcpSendControlParameters::FullIntraRequest(FullIntraRequestType::FullFrame),
        )
        .expect("failed to send FIR");

    let bytes_sent = get_rtcp_packet_bytes_from_session_events(session.ctx().event_queue.inspect().collect());

    pretty_assertions::assert_eq!(bytes_sent, expected_rtcp_packet);
}

#[test]
fn send_partial_frame_fir() {
    let (mut session, _) = ArdSessionBuilder::new().build();
    let remote_ssrc = 0x123;
    let local_ssrc = 0x456;
    let mut media_session = AvcMediaSession::new(remote_ssrc, local_ssrc, MediaType::Video);
    let width: u16 = 1920;
    let height: u16 = 270;

    let mut expected_rtcp_packet = vec![0; 12];
    expected_rtcp_packet[0..4].copy_from_slice(&[0x80, 0xC0, 0x00, 0x02]);
    expected_rtcp_packet[4..8].copy_from_slice(&local_ssrc.to_be_bytes());
    expected_rtcp_packet[8..10].copy_from_slice(&width.to_be_bytes());
    expected_rtcp_packet[10..12].copy_from_slice(&height.to_be_bytes());

    media_session
        .send_rtcp(
            &mut session.ctx_mut().event_queue,
            RtcpSendControlParameters::FullIntraRequest(FullIntraRequestType::PartialFrame { width, height }),
        )
        .expect("failed to send FIR");

    let bytes_sent = get_rtcp_packet_bytes_from_session_events(session.ctx().event_queue.inspect().collect());

    pretty_assertions::assert_eq!(bytes_sent, expected_rtcp_packet);
}
