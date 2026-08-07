use bytes::Bytes;
use ironard_avc_impl::{AvcRtpPacket, VideoPacketBuffer};
use ironvnc_testsuite_extra::mock::MockClock;
use time::{Duration, OffsetDateTime};

use crate::ard::avc::video::{RTP_AND_UDP_IPV4_HEADER_SIZE, make_control_info};

fn make_packet(
    ssrc: u32,
    sequence_id: u16,
    packet_timestamp: u32,
    packet_arrival_time: OffsetDateTime,
    is_first_packet: bool,
    end_of_frame: bool,
    payload: &'static [u8],
) -> AvcRtpPacket {
    AvcRtpPacket {
        end_of_frame,
        ssrc,
        payload_type: 2,
        sequence_id,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet,
        network_packet_size: RTP_AND_UDP_IPV4_HEADER_SIZE + payload.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload),
        extension: Bytes::new(),
    }
}

#[test]
fn complete_target_frame() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let packet_timestamp = 0x0102_0304;
    let decoding_order = 20;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH;

    let packet = make_packet(
        0x1122_3344,
        0xAABB,
        packet_timestamp,
        packet_arrival_time,
        true,
        true,
        &[0xAA, 0xBB, 0xCC, 0xDD],
    );

    buffer
        .add_packet(packet, decoding_order, None, make_control_info(1, 1))
        .unwrap();

    let scheduled = buffer.schedule_future_frame(packet_timestamp, packet_timestamp, false, 0, packet_arrival_time);

    assert_eq!(scheduled, Some(packet_timestamp));

    let frame = buffer.frame_list().get_first().unwrap();
    assert!(frame.is_frame_scheduled);
    assert!(!frame.is_evicted);
    assert_eq!(frame.packet_timestamp, packet_timestamp);
}

#[test]
fn complete_target_frame_with_decoding_order() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let packet_timestamp = 0x0102_0304;
    let decoding_order = 20;
    let expected_decoding_order = decoding_order + 1;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH;

    let packet = make_packet(
        0x1122_3344,
        0xAABB,
        packet_timestamp,
        packet_arrival_time,
        true,
        true,
        &[0xAA, 0xBB, 0xCC, 0xDD],
    );

    buffer
        .add_packet(packet, decoding_order, None, make_control_info(1, 1))
        .unwrap();

    let scheduled = buffer.schedule_future_frame(
        packet_timestamp,
        packet_timestamp,
        true,
        expected_decoding_order,
        packet_arrival_time,
    );

    assert_eq!(scheduled, Some(packet_timestamp));

    let frame = buffer.frame_list().get_first().unwrap();
    assert!(frame.is_frame_scheduled);
    assert!(!frame.is_evicted);
    assert_eq!(frame.packet_timestamp, packet_timestamp);
    assert_eq!(frame.decoding_order, decoding_order);
    assert!(frame.is_decoding_order_valid);
}

#[test]
fn recent_incomplete_frame() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let packet_timestamp = 0x0203_0405;
    let lookup_timestamp = packet_timestamp + 1;
    let playout_rtp_timestamp = packet_timestamp + 10_000;
    let decoding_order = 30;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::milliseconds(10);

    let packet = make_packet(
        0x1122_3344,
        0xAABC,
        packet_timestamp,
        packet_arrival_time,
        true,
        false,
        &[0x11, 0x22, 0x33, 0x44],
    );

    buffer
        .add_packet(packet, decoding_order, None, make_control_info(1, 2))
        .unwrap();

    let scheduled = buffer.schedule_future_frame(
        lookup_timestamp,
        playout_rtp_timestamp,
        true,
        decoding_order + 1,
        packet_arrival_time,
    );

    assert_eq!(scheduled, Some(packet_timestamp));

    let frames = buffer.frame_list();
    assert_eq!(frames.len(), 1);

    let frame = frames.get_first().unwrap();
    assert!(frame.is_frame_scheduled);
    assert_eq!(frame.packet_timestamp, packet_timestamp);
    assert_eq!(buffer.evicted_frames_tracked_count(), 1);
    assert!(frame.start_of_tracking_evicted_frames.is_some());
}

#[test]
fn schedule_dont_happen_for_incomplete_frame() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let packet_timestamp = 0x0304_0506;
    let playout_rtp_timestamp = packet_timestamp + 20_000;
    let decoding_order = 40;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::milliseconds(20);

    let packet = make_packet(
        0x1122_3344,
        0xAABD,
        packet_timestamp,
        packet_arrival_time,
        true,
        false,
        &[0x44, 0x33, 0x22, 0x11],
    );

    buffer
        .add_packet(packet, decoding_order, None, make_control_info(1, 3))
        .unwrap();

    let status = buffer.schedule_future_frame(packet_timestamp, playout_rtp_timestamp, false, 0, packet_arrival_time);
    assert!(status.is_none());

    let frame = buffer.frame_list().get_first().unwrap();
    assert!(!frame.is_frame_scheduled);
}

#[test]
fn reject_target_frame_when_decoding_order_is_behind_expected() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let packet_timestamp = 0x0405_0607;
    let decoding_order = 10;
    let expected_decoding_order = decoding_order - 1;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::milliseconds(30);

    let packet = make_packet(
        0x1122_3344,
        0xAABE,
        packet_timestamp,
        packet_arrival_time,
        true,
        true,
        &[0x55, 0x66, 0x77, 0x88],
    );

    buffer
        .add_packet(packet, decoding_order, None, make_control_info(1, 4))
        .unwrap();

    let scheduled = buffer.schedule_future_frame(
        packet_timestamp,
        packet_timestamp,
        true,
        expected_decoding_order,
        packet_arrival_time,
    );

    assert_eq!(scheduled, None);

    let frame = buffer.frame_list().get_first().unwrap();
    assert!(!frame.is_frame_scheduled);
    assert_eq!(frame.packet_timestamp, packet_timestamp);
}

#[test]
fn reject_non_target_frame_when_decoding_order_is_behind_expected() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let packet_timestamp = 0x0405_0607;
    let lookup_timestamp = packet_timestamp + 1;
    let decoding_order = 10;
    let expected_decoding_order = decoding_order - 1;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::milliseconds(30);

    let packet = make_packet(
        0x1122_3344,
        0xAABE,
        packet_timestamp,
        packet_arrival_time,
        true,
        true,
        &[0x55, 0x66, 0x77, 0x88],
    );

    buffer
        .add_packet(packet, decoding_order, None, make_control_info(1, 4))
        .unwrap();

    let scheduled = buffer.schedule_future_frame(
        lookup_timestamp,
        packet_timestamp,
        true,
        expected_decoding_order,
        packet_arrival_time,
    );

    assert_eq!(scheduled, None);

    let frame = buffer.frame_list().get_first().unwrap();
    assert!(!frame.is_frame_scheduled);
    assert_eq!(frame.packet_timestamp, packet_timestamp);
}

#[test]
fn rejects_late_frame_with_decoding_order_behind_expected_after_scheduled_frame() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let complete_packet_timestamp = 0x0500_0000;
    let late_frame_timestamp = complete_packet_timestamp - 1;
    let decoding_order = 50;
    let expected_decoding_order = decoding_order + 1;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::milliseconds(40);

    let complete_packet = make_packet(
        0x1122_3344,
        0xAA11,
        complete_packet_timestamp,
        packet_arrival_time + Duration::milliseconds(1),
        true,
        true,
        &[0x05, 0x06, 0x07, 0x08],
    );

    let late_packet = make_packet(
        0x1122_3344,
        0xAA10,
        late_frame_timestamp,
        packet_arrival_time + Duration::milliseconds(2),
        true,
        false,
        &[0x01, 0x02, 0x03, 0x04],
    );

    buffer
        .add_packet(complete_packet, decoding_order, None, make_control_info(1, 5))
        .unwrap();

    let playout_rtp_timestamp = complete_packet_timestamp + 20_000;
    let scheduled = buffer.schedule_future_frame(
        complete_packet_timestamp,
        playout_rtp_timestamp,
        true,
        expected_decoding_order,
        packet_arrival_time + Duration::milliseconds(1),
    );

    assert_eq!(scheduled, Some(complete_packet_timestamp));

    // NOTE: Set explicitly big decoding order, so the frame is not scheduled.
    buffer
        .add_packet(late_packet, 0x7FFF, None, make_control_info(1, 6))
        .unwrap();
    let scheduled = buffer.schedule_future_frame(
        complete_packet_timestamp,
        playout_rtp_timestamp,
        true,
        expected_decoding_order,
        packet_arrival_time + Duration::milliseconds(2),
    );

    assert_eq!(scheduled, None);

    let frames = buffer.frame_list();
    assert_eq!(frames.len(), 2);

    let first_frame = frames.get_first().unwrap();
    assert_eq!(first_frame.packet_timestamp, late_frame_timestamp);
    assert!(!first_frame.is_frame_scheduled);

    let last_frame = frames.get_last().unwrap();
    assert_eq!(last_frame.packet_timestamp, complete_packet_timestamp);
    assert!(last_frame.is_frame_scheduled);
}

#[test]
fn ignore_already_scheduled_frame() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let packet_timestamp1 = 0x0102_0304;
    let decoding_order1 = 20;
    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH;
    let sequence_id1 = 0xAABB;

    let packet_timestamp2 = packet_timestamp1 + 1;
    let decoding_order2 = decoding_order1 + 1;
    let packet_arrival_time2 = packet_arrival_time1 + Duration::milliseconds(10);
    let sequence_id2 = sequence_id1 + 1;

    let packet1 = make_packet(
        0x1122_3344,
        sequence_id1,
        packet_timestamp1,
        packet_arrival_time1,
        true,
        true,
        &[0xAA, 0xBB, 0xCC, 0xDD],
    );

    let packet2 = make_packet(
        0x1122_3344,
        sequence_id2,
        packet_timestamp2,
        packet_arrival_time2,
        true,
        true,
        &[0xAA, 0xBB, 0xCC, 0xDD],
    );

    buffer
        .add_packet(packet1, decoding_order1, None, make_control_info(1, 1))
        .unwrap();

    let scheduled1 = buffer.schedule_future_frame(packet_timestamp1, packet_timestamp1, false, 0, packet_arrival_time1);
    assert_eq!(scheduled1, Some(packet_timestamp1));

    buffer
        .add_packet(packet2, decoding_order2, None, make_control_info(1, 1))
        .unwrap();

    let scheduled2 = buffer.schedule_future_frame(packet_timestamp2, packet_timestamp1, false, 0, packet_arrival_time1);
    assert_eq!(scheduled2, Some(packet_timestamp2));

    let frame = buffer.frame_list().get_first().unwrap();
    assert!(frame.is_frame_scheduled);
    assert!(!frame.is_evicted);
    assert_eq!(frame.packet_timestamp, packet_timestamp1);

    let frame = buffer.frame_list().get_last().unwrap();
    assert!(frame.is_frame_scheduled);
    assert!(!frame.is_evicted);
    assert_eq!(frame.packet_timestamp, packet_timestamp2);
}

#[test]
fn schedule_first_complete_and_dont_schedule_next_incomplete_frame() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let first_timestamp = 0x0450_0000;
    let second_timestamp = first_timestamp + 1;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::milliseconds(35);

    let first_complete_packet = make_packet(
        0x1122_3344,
        0xAA01,
        first_timestamp,
        packet_arrival_time,
        true,
        true,
        &[0xD1, 0xD2, 0xD3, 0xD4],
    );

    let second_incomplete_packet = make_packet(
        0x1122_3344,
        0xAA02,
        second_timestamp,
        packet_arrival_time + Duration::milliseconds(1),
        true,
        false,
        &[0xE1, 0xE2, 0xE3, 0xE4],
    );

    buffer
        .add_packet(first_complete_packet, 45, None, make_control_info(1, 17))
        .unwrap();
    buffer
        .add_packet(second_incomplete_packet, 46, None, make_control_info(1, 18))
        .unwrap();

    let scheduled = buffer.schedule_future_frame(
        first_timestamp,
        first_timestamp,
        false,
        0,
        packet_arrival_time + Duration::milliseconds(2),
    );

    assert_eq!(scheduled, Some(first_timestamp));

    let frames = buffer.frame_list();
    assert_eq!(frames.len(), 2);

    let first_frame = frames.get_first().unwrap();
    assert_eq!(first_frame.packet_timestamp, first_timestamp);
    assert!(first_frame.is_frame_scheduled);

    let second_frame = frames.get_last().unwrap();
    assert_eq!(second_frame.packet_timestamp, second_timestamp);
    assert!(!second_frame.is_frame_scheduled);
}

#[test]
fn delete_old_stale_frame_while_scheduling_newer_frame() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let old_timestamp = 0x0500_0000;
    let new_timestamp = old_timestamp + 1;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::milliseconds(40);

    let old_incomplete_packet = make_packet(
        0x1122_3344,
        0xAA10,
        old_timestamp,
        packet_arrival_time,
        true,
        false,
        &[0x01, 0x02, 0x03, 0x04],
    );

    let new_complete_packet = make_packet(
        0x1122_3344,
        0xAA11,
        new_timestamp,
        packet_arrival_time + Duration::milliseconds(1),
        true,
        true,
        &[0x05, 0x06, 0x07, 0x08],
    );

    buffer
        .add_packet(old_incomplete_packet, 50, None, make_control_info(1, 5))
        .unwrap();
    buffer
        .add_packet(new_complete_packet, 51, None, make_control_info(1, 6))
        .unwrap();

    let playout_rtp_timestamp = old_timestamp + 20_000;
    let scheduled = buffer.schedule_future_frame(
        new_timestamp,
        playout_rtp_timestamp,
        false,
        0,
        packet_arrival_time + Duration::milliseconds(2),
    );

    assert_eq!(scheduled, Some(new_timestamp));

    let frames = buffer.frame_list();
    assert_eq!(frames.len(), 1);

    let frame = frames.get_first().unwrap();
    assert_eq!(frame.packet_timestamp, new_timestamp);
    assert!(frame.is_frame_scheduled);
}

#[test]
fn delete_single_too_old_incomplete_frame() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let packet_timestamp = 0x0550_0000;
    let lookup_timestamp = packet_timestamp + 1;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::milliseconds(45);

    let packet = make_packet(
        0x1122_3344,
        0xAA20,
        packet_timestamp,
        packet_arrival_time,
        true,
        false,
        &[0xA1, 0xA2, 0xA3, 0xA4],
    );

    buffer.add_packet(packet, 52, None, make_control_info(1, 8)).unwrap();

    let playout_rtp_timestamp = packet_timestamp + 20_000;
    let status = buffer.schedule_future_frame(
        lookup_timestamp,
        playout_rtp_timestamp,
        false,
        0,
        packet_arrival_time + Duration::milliseconds(1),
    );

    assert_eq!(status, None);
    assert_eq!(buffer.frame_list().len(), 0);
}

#[test]
fn waits_for_last_end_of_frame_parity_packet() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let packet_timestamp = 0x0600_0000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::milliseconds(50);

    let packet_1 = make_packet(
        0x1122_3344,
        0xAB10,
        packet_timestamp,
        packet_arrival_time,
        true,
        false,
        &[0x10, 0x11, 0x12, 0x13],
    );
    let packet_2 = make_packet(
        0x1122_3344,
        0xAB12,
        packet_timestamp,
        packet_arrival_time + Duration::milliseconds(1),
        false,
        false,
        &[0x20, 0x21, 0x22, 0x23],
    );
    let packet_3 = make_packet(
        0x1122_3344,
        0xAB14,
        packet_timestamp,
        packet_arrival_time + Duration::milliseconds(2),
        false,
        true,
        &[0x30, 0x31, 0x32, 0x33],
    );
    let control_info = make_control_info(3, 7);
    let decoding_order = 60;

    buffer
        .add_packet(packet_1, decoding_order, None, control_info.clone())
        .unwrap();
    buffer
        .add_packet(packet_2, decoding_order, None, control_info.clone())
        .unwrap();

    let status_before_last_packet =
        buffer.schedule_future_frame(packet_timestamp, packet_timestamp, false, 0, packet_arrival_time);
    assert_eq!(status_before_last_packet, None);

    let frame_before_last_packet = buffer.frame_list().get_first().unwrap();
    assert_eq!(frame_before_last_packet.packet_timestamp, packet_timestamp);
    assert!(!frame_before_last_packet.is_frame_scheduled);
    assert_eq!(frame_before_last_packet.parity_list.len(), 2);

    buffer.add_packet(packet_3, decoding_order, None, control_info).unwrap();

    let status_after_last_packet =
        buffer.schedule_future_frame(packet_timestamp, packet_timestamp, false, 0, packet_arrival_time);
    assert_eq!(status_after_last_packet, Some(packet_timestamp));

    let frame_after_last_packet = buffer.frame_list().get_first().unwrap();
    assert!(frame_after_last_packet.is_frame_scheduled);
    assert_eq!(frame_after_last_packet.parity_list.len(), 3);
    let last_parity = frame_after_last_packet.parity_list.get_last().unwrap();
    assert!(last_parity.end_of_frame);
}

#[test]
fn remove_two_too_old_frames_between_valid_frames() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let first_valid_timestamp = 0x0700_0000;
    let old_one_ts = first_valid_timestamp + 12000;
    let old_two_ts = old_one_ts + 12000;
    // Making `second_valid_timestamp` slightly more than 0.5s ahead of `old_two`
    // and more than 1s ahead of `old_one`.
    // When scheduling the second valid frame, both intermediate frames are detected as too old
    // (missed_playout_delta > 0.5) and are removed from the buffer.
    let second_valid_timestamp = old_two_ts + 12001;
    let base_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::milliseconds(60);

    let first_valid_packet = make_packet(
        0x1122_3344,
        0xAC10,
        first_valid_timestamp,
        base_arrival_time,
        true,
        true,
        &[0x41, 0x42, 0x43, 0x44],
    );
    let old_one = make_packet(
        0x1122_3344,
        0xAC11,
        old_one_ts,
        base_arrival_time + Duration::milliseconds(1),
        true,
        false,
        &[0x51, 0x52, 0x53, 0x54],
    );
    let old_two = make_packet(
        0x1122_3344,
        0xAC12,
        old_two_ts,
        base_arrival_time + Duration::milliseconds(2),
        true,
        false,
        &[0x61, 0x62, 0x63, 0x64],
    );
    let second_valid_packet = make_packet(
        0x1122_3344,
        0xAC13,
        second_valid_timestamp,
        base_arrival_time + Duration::milliseconds(3),
        true,
        true,
        &[0x71, 0x72, 0x73, 0x74],
    );

    buffer
        .add_packet(first_valid_packet, 70, None, make_control_info(1, 9))
        .unwrap();
    buffer.add_packet(old_one, 71, None, make_control_info(1, 10)).unwrap();
    buffer.add_packet(old_two, 72, None, make_control_info(1, 11)).unwrap();
    buffer
        .add_packet(second_valid_packet, 73, None, make_control_info(1, 12))
        .unwrap();

    let first_status = buffer.schedule_future_frame(
        first_valid_timestamp,
        first_valid_timestamp,
        false,
        0,
        base_arrival_time + Duration::milliseconds(4),
    );
    assert_eq!(first_status, Some(first_valid_timestamp));

    // Make the two too old middle frames gets deleted while scanning to the next valid frame.
    let second_status = buffer.schedule_future_frame(
        second_valid_timestamp,
        second_valid_timestamp,
        false,
        0,
        base_arrival_time + Duration::milliseconds(5),
    );
    assert_eq!(second_status, Some(second_valid_timestamp));

    let frames = buffer.frame_list();
    assert_eq!(frames.len(), 2);

    let first_frame = frames.get_first().unwrap();
    assert_eq!(first_frame.packet_timestamp, first_valid_timestamp);
    assert!(first_frame.is_frame_scheduled);

    let last_frame = frames.get_last().unwrap();
    assert_eq!(last_frame.packet_timestamp, second_valid_timestamp);
    assert!(last_frame.is_frame_scheduled);
}

#[test]
fn schedule_late_frame_with_decoding_order_behind_expected() {
    let mock_clock = MockClock::new(OffsetDateTime::UNIX_EPOCH);
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_clock(Box::new(mock_clock));

    let packet_timestamp = 0x0500_0000;
    let decoding_order = 50;
    let expected_decoding_order = decoding_order + 1;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(1);
    let playout_rtp_timestamp = packet_timestamp + 20_000;

    let packet = make_packet(
        0x1122_3344,
        0xAABB,
        packet_timestamp,
        packet_arrival_time,
        true,
        true,
        &[0x01, 0x02, 0x03, 0x04],
    );

    buffer = buffer
        .with_should_schedule_past_incomplete_frame(true)
        .with_last_playout_rtp_timestamp(playout_rtp_timestamp)
        .with_last_assembled_timestamp(packet_timestamp + 5)
        .with_last_assembled_sequence_number(0xAABA);

    buffer
        .add_packet(packet, decoding_order, None, make_control_info(1, 1))
        .unwrap();

    let scheduled =
        buffer.schedule_past_incomplete_frame(packet_timestamp, playout_rtp_timestamp, true, expected_decoding_order);

    assert_eq!(scheduled, Some(packet_timestamp));

    let frames = buffer.incompleted_frames_list();
    assert_eq!(frames.len(), 1);

    let first_frame = frames.get_first().unwrap();
    assert_eq!(first_frame.packet_timestamp, packet_timestamp);
    assert!(first_frame.is_frame_scheduled);
}

#[test]
fn schedule_late_frame_returns_none_when_past_incomplete_scheduling_disabled() {
    let mock_clock = MockClock::new(OffsetDateTime::UNIX_EPOCH);
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_clock(Box::new(mock_clock));

    let packet_timestamp = 0x0500_0000;
    let decoding_order = 50;
    let expected_decoding_order = decoding_order + 1;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(1);
    let playout_rtp_timestamp = packet_timestamp + 20_000;

    let packet = make_packet(
        0x1122_3344,
        0xAABB,
        packet_timestamp,
        packet_arrival_time,
        true,
        true,
        &[0x01, 0x02, 0x03, 0x04],
    );

    buffer = buffer
        .with_should_schedule_past_incomplete_frame(false)
        .with_last_playout_rtp_timestamp(playout_rtp_timestamp)
        .with_last_assembled_timestamp(packet_timestamp + 5)
        .with_last_assembled_sequence_number(0xAABA);

    buffer
        .add_packet(packet, decoding_order, None, make_control_info(1, 1))
        .unwrap();

    assert_eq!(buffer.incompleted_frames_list().len(), 0);

    let scheduled =
        buffer.schedule_past_incomplete_frame(packet_timestamp, playout_rtp_timestamp, true, expected_decoding_order);

    assert_eq!(scheduled, None);
}

#[test]
fn schedule_late_frame_flushes_incompleted_frames_when_time_thresholds_exceeded() {
    let mock_clock = MockClock::new(OffsetDateTime::UNIX_EPOCH + Duration::seconds(10));
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_clock(Box::new(mock_clock));

    let packet_timestamp = 0x0500_0000;
    let decoding_order = 50;
    let expected_decoding_order = decoding_order + 1;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(1);
    let playout_rtp_timestamp = packet_timestamp + 20_000;

    let packet = make_packet(
        0x1122_3344,
        0xAABB,
        packet_timestamp,
        packet_arrival_time,
        true,
        true,
        &[0x01, 0x02, 0x03, 0x04],
    );

    buffer = buffer
        .with_should_schedule_past_incomplete_frame(true)
        .with_last_playout_rtp_timestamp(playout_rtp_timestamp)
        .with_last_assembled_timestamp(packet_timestamp + 5)
        .with_last_assembled_sequence_number(0xAABA);

    buffer
        .add_packet(packet, decoding_order, None, make_control_info(1, 1))
        .unwrap();

    assert_eq!(buffer.incompleted_frames_list().len(), 1);

    let scheduled =
        buffer.schedule_past_incomplete_frame(packet_timestamp, playout_rtp_timestamp, true, expected_decoding_order);

    assert_eq!(scheduled, None);
    assert_eq!(buffer.incompleted_frames_list().len(), 0);
}

#[test]
fn schedule_late_frame_skips_stale_frame_and_schedules_eligible_frame() {
    let mock_clock = MockClock::new(OffsetDateTime::UNIX_EPOCH);
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_clock(Box::new(mock_clock));

    let packet_timestamp = 0x0500_0000;
    let decoding_order = 50;
    let expected_decoding_order = decoding_order + 2;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(1);
    let playout_rtp_timestamp = packet_timestamp + 20_000;

    let packet1 = make_packet(
        0x1122_3344,
        0xAABB,
        packet_timestamp,
        packet_arrival_time,
        true,
        true,
        &[0x01, 0x02, 0x03, 0x04],
    );

    let packet2 = make_packet(
        0x1122_3344,
        0xAABD,
        packet_timestamp + 1,
        packet_arrival_time,
        true,
        true,
        &[0x01, 0x02, 0x03, 0x04],
    );

    buffer = buffer
        .with_should_schedule_past_incomplete_frame(true)
        .with_last_playout_rtp_timestamp(playout_rtp_timestamp)
        .with_last_assembled_timestamp(packet_timestamp + 5)
        .with_last_assembled_sequence_number(0xAABC);

    buffer
        .add_packet(packet1, decoding_order, None, make_control_info(1, 1))
        .unwrap();
    buffer
        .add_packet(packet2, decoding_order + 1, None, make_control_info(1, 3))
        .unwrap();

    assert_eq!(buffer.incompleted_frames_list().len(), 2);

    // First packet becomes stale.
    buffer = buffer.with_last_assembled_frame_sequence_number(2);

    let scheduled =
        buffer.schedule_past_incomplete_frame(packet_timestamp, playout_rtp_timestamp, true, expected_decoding_order);

    assert_eq!(scheduled, Some(packet_timestamp + 1));

    let frames = buffer.incompleted_frames_list();
    assert_eq!(frames.len(), 1);

    let first_frame = frames.get_first().unwrap();
    assert_eq!(first_frame.packet_timestamp, packet_timestamp + 1);
    assert!(first_frame.is_frame_scheduled);
}

#[test]
fn schedule_late_frame_dont_schedule_if_sequence_number_is_not_next_expected() {
    let mock_clock = MockClock::new(OffsetDateTime::UNIX_EPOCH);
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_clock(Box::new(mock_clock));

    let packet_timestamp = 0x0500_0000;
    let decoding_order = 50;
    let expected_decoding_order = decoding_order + 1;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(1);
    let playout_rtp_timestamp = packet_timestamp + 20_000;

    let packet = make_packet(
        0x1122_3344,
        0xAAC0,
        packet_timestamp,
        packet_arrival_time,
        true,
        true,
        &[0x01, 0x02, 0x03, 0x04],
    );

    buffer = buffer
        .with_should_schedule_past_incomplete_frame(true)
        .with_last_playout_rtp_timestamp(playout_rtp_timestamp)
        .with_last_assembled_timestamp(packet_timestamp + 5)
        .with_last_assembled_sequence_number(0xAABC);

    buffer
        .add_packet(packet, decoding_order, None, make_control_info(1, 3))
        .unwrap();

    assert_eq!(buffer.incompleted_frames_list().len(), 1);

    let scheduled =
        buffer.schedule_past_incomplete_frame(packet_timestamp, playout_rtp_timestamp, true, expected_decoding_order);

    assert_eq!(scheduled, None);

    let frames = buffer.incompleted_frames_list();
    assert_eq!(frames.len(), 1);

    let first_frame = frames.get_first().unwrap();
    assert_eq!(first_frame.packet_timestamp, packet_timestamp);
    assert!(!first_frame.is_frame_scheduled);
}
