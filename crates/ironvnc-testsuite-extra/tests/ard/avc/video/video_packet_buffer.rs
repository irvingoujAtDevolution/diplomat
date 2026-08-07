use core::ops::Add as _;
use std::assert_matches;

use bytes::Bytes;
use index_list::IndexList;
use ironard_avc_impl::{
    AvcRtpPacket, BURSTY_STATISTICS_MASK, BurstyLossStatisticHistoryEntry, BurstyLossStatistics, Frame,
    GetNextFrameResult, HasReceivedIntraFrame, IMG_DESC_MAGIC_START, KeyFrameRequestReason, ParityPacket,
    RTP_CLOCK_RATE, ReferenceFrameForLtrp, VideoPacketBuffer, add_frame_to_buffer_in_order,
};
use ironard_avc_pdu::{FragmentationNalu, FrameInfo, HevcNalUnitType, VcMediaControlInfoFaceTimeVideo};
use ironvnc_core::assert_float_eq;
use ironvnc_testsuite_extra::mock::MockClock;
use rstest::rstest;
use time::OffsetDateTime;

// SPS (Sequence Parameter Set) frame dimensions from assemble_intra_frame test data
const SPS_FRAME_WIDTH: u32 = 0xf00; // 3840
const SPS_FRAME_HEIGHT: u32 = 0x220; // 544

#[test]
fn standalone_frame() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;
    let payload = &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    let sequence_id = 0xAABB;
    let packet_timestamp = 0x01020304;
    let is_first_packet = true;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH;
    let decoding_order = 1;

    let camera_status = 0x01;
    let ltr_bits = 0x01;
    let frame_sequence_number = 1;
    let total_packets_per_frame = 1;

    let control_info = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status,
        ltr_bits,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame,
            frame_sequence_number,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload),
        extension: Bytes::new(),
    };
    buffer.add_packet(packet, decoding_order, None, control_info).unwrap();

    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 1);
    let frame = frames_list.get_first().unwrap();

    assert_eq!(frame.payload_type, payload_type);
    assert_eq!(frame.ssrc, ssrc);
    assert_eq!(frame.camera_status, u32::from(camera_status));
    assert_eq!(frame.ltr_bits, u32::from(ltr_bits));
    assert!(frame.is_frame_sequence_number_valid);
    assert_eq!(frame.frame_sequence_number, frame_sequence_number);
    assert_eq!(frame.packet_timestamp, packet_timestamp);
    assert!(!frame.is_frame_scheduled);
    assert!(!frame.is_ltrp_frame);
    assert!(!frame.is_intra_frame);
    assert!(!frame.is_out_of_order);
    assert_eq!(frame.prev_frame_sequence_number, 0);
    assert!(!frame.is_prev_frame_sequence_number_valid);
    assert!(!frame.is_evicted);
    assert_eq!(frame.frame_last_arrival_time, packet_arrival_time);
    assert!(frame.is_first_frame);

    assert!(!frame.is_complete);
    assert!(frame.start_of_tracking_evicted_frames.is_none());
    assert!(!frame.is_recovered);
    assert_eq!(frame.decoding_order, decoding_order);
    assert!(frame.is_decoding_order_valid);
    assert_eq!(frame.video_packets_expected, total_packets_per_frame);

    let parity_frames = &frame.parity_list;
    assert_eq!(parity_frames.len(), 1);

    let parity_frame = parity_frames.get_first().unwrap();
    assert_eq!(parity_frame.sequence_number, sequence_id);
    assert!(!parity_frame.end_of_frame);
    assert_eq!(parity_frame.packet_timestamp, packet_timestamp);
    assert_eq!(parity_frame.rtp_payload.as_ref(), payload);
    assert_eq!(parity_frame.num_times_received, 1);
    assert!(parity_frame.is_start);
    assert!(parity_frame.is_end);
    assert_eq!(parity_frame.packet_arrival_time, packet_arrival_time);

    assert_eq!(frame.media_count, 1);
}

#[test]
fn standalone_frame_decoding_order_not_valid_when_disabled() {
    let mut buffer = VideoPacketBuffer::default();
    let payload_type = 2;
    let ssrc = 0x11223344;
    let payload = &[0xAA, 0xAA, 0xAA, 0xAA];
    let sequence_id = 0xAABB;
    let packet_timestamp = 0x01020304;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH;
    let decoding_order = 77;

    let control_info = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: 0x01,
        ltr_bits: 0x01,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: 1,
            frame_sequence_number: 1,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet: true,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload),
        extension: Bytes::new(),
    };

    buffer.add_packet(packet, decoding_order, None, control_info).unwrap();

    let frame = buffer.frame_list().get_first().unwrap();
    assert!(!frame.is_decoding_order_valid);
    assert_eq!(frame.decoding_order, 0);
}

#[test]
fn two_standalone_frames() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;
    let payload1 = &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    let sequence_id1 = 0xAABB;
    let packet_timestamp1 = 0x01020304;
    let is_first_packet = true;
    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH;
    let decoding_order = 1;

    let camera_status1 = 0x01;
    let ltr_bits1 = 0x01;
    let frame_sequence_number1 = 1;
    let total_packets_per_frame1 = 1;

    let control_info1 = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: camera_status1,
        ltr_bits: ltr_bits1,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: total_packets_per_frame1,
            frame_sequence_number: frame_sequence_number1,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp: packet_timestamp1,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload1.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload1),
        extension: Bytes::new(),
    };
    buffer.add_packet(packet1, decoding_order, None, control_info1).unwrap();

    let sequence_id2 = sequence_id1 + 1;
    let packet_timestamp2 = packet_timestamp1 + 10;
    let packet_arrival_time2 = packet_arrival_time1 + time::Duration::milliseconds(10);
    let payload2 = &[0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F];

    let camera_status2 = 0x02;
    let ltr_bits2 = 0x02;
    let frame_sequence_number2 = frame_sequence_number1 + 1;
    let total_packets_per_frame2 = total_packets_per_frame1;

    let control_info2 = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: camera_status2,
        ltr_bits: ltr_bits2,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: total_packets_per_frame2,
            frame_sequence_number: frame_sequence_number2,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet2 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id2,
        packet_timestamp: packet_timestamp2,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload2.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload2),
        extension: Bytes::new(),
    };
    buffer.add_packet(packet2, decoding_order, None, control_info2).unwrap();

    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 2);
    let frame1 = frames_list.get_first().unwrap();
    let frame2 = frames_list.get_last().unwrap();

    // Ensure frame ordering follows packet timestamp ordering.
    assert!(frame2.packet_timestamp > frame1.packet_timestamp);

    assert_eq!(frame1.payload_type, payload_type);
    assert_eq!(frame1.ssrc, ssrc);
    assert_eq!(frame1.camera_status, u32::from(camera_status1));
    assert_eq!(frame1.ltr_bits, u32::from(ltr_bits1));
    assert_eq!(frame1.frame_sequence_number, frame_sequence_number1);
    assert!(frame1.is_frame_sequence_number_valid);
    assert_eq!(frame1.packet_timestamp, packet_timestamp1);
    assert!(!frame1.is_frame_scheduled);
    assert!(!frame1.is_ltrp_frame);
    assert!(!frame1.is_intra_frame);
    assert!(!frame1.is_out_of_order);
    assert_eq!(frame1.prev_frame_sequence_number, 0);
    assert!(!frame1.is_prev_frame_sequence_number_valid);
    assert!(!frame1.is_evicted);
    assert_eq!(frame1.frame_last_arrival_time, packet_arrival_time1);
    assert!(frame1.is_first_frame);
    assert!(!frame1.is_complete);
    assert!(frame1.start_of_tracking_evicted_frames.is_none());
    assert!(!frame1.is_recovered);
    assert_eq!(frame1.decoding_order, decoding_order);
    assert!(frame1.is_decoding_order_valid);
    assert_eq!(frame1.video_packets_expected, total_packets_per_frame1);
    assert_eq!(frame1.media_count, 1);

    let parity_frames1 = &frame1.parity_list;
    assert_eq!(parity_frames1.len(), 1);

    let parity_frame = parity_frames1.get_first().unwrap();
    assert_eq!(parity_frame.sequence_number, sequence_id1);
    assert!(!parity_frame.end_of_frame);
    assert_eq!(parity_frame.packet_timestamp, packet_timestamp1);
    assert_eq!(parity_frame.rtp_payload.as_ref(), payload1);
    assert_eq!(parity_frame.num_times_received, 1);
    assert!(parity_frame.is_start);
    assert!(parity_frame.is_end);
    assert_eq!(parity_frame.packet_arrival_time, packet_arrival_time1);

    assert_eq!(frame2.payload_type, payload_type);
    assert_eq!(frame2.ssrc, ssrc);
    assert_eq!(frame2.camera_status, u32::from(camera_status2));
    assert_eq!(frame2.ltr_bits, u32::from(ltr_bits2));
    assert_eq!(frame2.frame_sequence_number, frame_sequence_number2);
    assert!(frame2.is_frame_sequence_number_valid);
    assert_eq!(frame2.packet_timestamp, packet_timestamp2);
    assert!(!frame2.is_frame_scheduled);
    assert!(!frame2.is_ltrp_frame);
    assert!(!frame2.is_intra_frame);
    assert!(!frame2.is_out_of_order);
    assert_eq!(frame2.prev_frame_sequence_number, frame_sequence_number1);
    assert!(frame2.is_prev_frame_sequence_number_valid);
    assert!(!frame2.is_evicted);
    assert_eq!(frame2.frame_last_arrival_time, packet_arrival_time2);
    assert!(!frame2.is_first_frame);
    assert!(!frame2.is_complete);
    assert!(frame2.start_of_tracking_evicted_frames.is_none());
    assert!(!frame2.is_recovered);
    assert_eq!(frame2.decoding_order, decoding_order);
    assert!(frame2.is_decoding_order_valid);
    assert_eq!(frame2.video_packets_expected, total_packets_per_frame2);
    assert_eq!(frame2.media_count, 1);

    let parity_frames2 = &frame2.parity_list;
    assert_eq!(parity_frames2.len(), 1);

    let parity_frame = parity_frames2.get_first().unwrap();
    assert_eq!(parity_frame.sequence_number, sequence_id2);
    assert!(!parity_frame.end_of_frame);
    assert_eq!(parity_frame.packet_timestamp, packet_timestamp2);
    assert_eq!(parity_frame.rtp_payload.as_ref(), payload2);
    assert_eq!(parity_frame.num_times_received, 1);
    assert!(parity_frame.is_start);
    assert!(parity_frame.is_end);
    assert_eq!(parity_frame.packet_arrival_time, packet_arrival_time2);
}

#[test]
fn three_standalone_frames() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;
    let payload1 = &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    let sequence_id1 = 0xAABB;
    let packet_timestamp1 = 0x01020304;
    let is_first_packet = true;
    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH;
    let decoding_order = 1;

    let camera_status1 = 0x01;
    let ltr_bits1 = 0x01;
    let frame_sequence_number1 = 1;
    let total_packets_per_frame1 = 1;

    let control_info1 = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: camera_status1,
        ltr_bits: ltr_bits1,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: total_packets_per_frame1,
            frame_sequence_number: frame_sequence_number1,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp: packet_timestamp1,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload1.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload1),
        extension: Bytes::new(),
    };
    buffer.add_packet(packet1, decoding_order, None, control_info1).unwrap();

    let sequence_id2 = sequence_id1 + 1;
    let packet_timestamp2 = packet_timestamp1 + 10;
    let packet_arrival_time2 = packet_arrival_time1 + time::Duration::milliseconds(10);
    let payload2 = &[0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F];

    let camera_status2 = 0x02;
    let ltr_bits2 = 0x02;
    let frame_sequence_number2 = 2;
    let total_packets_per_frame2 = 1;

    let control_info2 = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: camera_status2,
        ltr_bits: ltr_bits2,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: total_packets_per_frame2,
            frame_sequence_number: frame_sequence_number2,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet2 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id2,
        packet_timestamp: packet_timestamp2,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload2.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload2),
        extension: Bytes::new(),
    };
    buffer.add_packet(packet2, decoding_order, None, control_info2).unwrap();

    let sequence_id3 = sequence_id2 + 1;
    let packet_timestamp3 = packet_timestamp2 + 10;
    let packet_arrival_time3 = packet_arrival_time2 + time::Duration::milliseconds(10);
    let payload3 = &[0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A, 0x0A];

    let camera_status3 = 0x03;
    let ltr_bits3 = 0x03;
    let frame_sequence_number3 = frame_sequence_number2 + 1;
    let total_packets_per_frame3 = total_packets_per_frame1;

    let control_info3 = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: camera_status3,
        ltr_bits: ltr_bits3,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: total_packets_per_frame3,
            frame_sequence_number: frame_sequence_number3,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet3 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id3,
        packet_timestamp: packet_timestamp3,
        packet_arrival_time: packet_arrival_time3,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload3.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload3),
        extension: Bytes::new(),
    };

    buffer.add_packet(packet3, decoding_order, None, control_info3).unwrap();

    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 3);
    let head_index = frames_list.first_index();

    let frame1 = frames_list.get(head_index).unwrap();
    let frame2 = frames_list.get(frames_list.next_index(head_index)).unwrap();
    let frame3 = frames_list.get_last().unwrap();

    assert!(frame2.packet_timestamp > frame1.packet_timestamp);
    assert!(frame3.packet_timestamp > frame2.packet_timestamp);

    assert_eq!(frame1.payload_type, payload_type);
    assert_eq!(frame1.ssrc, ssrc);
    assert_eq!(frame1.camera_status, u32::from(camera_status1));
    assert_eq!(frame1.ltr_bits, u32::from(ltr_bits1));
    assert_eq!(frame1.frame_sequence_number, frame_sequence_number1);
    assert!(frame1.is_frame_sequence_number_valid);
    assert_eq!(frame1.packet_timestamp, packet_timestamp1);
    assert!(!frame1.is_frame_scheduled);
    assert!(!frame1.is_ltrp_frame);
    assert!(!frame1.is_intra_frame);
    assert!(!frame1.is_out_of_order);
    assert_eq!(frame1.prev_frame_sequence_number, 0);
    assert!(!frame1.is_prev_frame_sequence_number_valid);
    assert!(!frame1.is_evicted);
    assert_eq!(frame1.frame_last_arrival_time, packet_arrival_time1);
    assert!(frame1.is_first_frame);
    assert!(!frame1.is_complete);
    assert!(frame1.start_of_tracking_evicted_frames.is_none());
    assert!(!frame1.is_recovered);
    assert_eq!(frame1.decoding_order, decoding_order);
    assert!(frame1.is_decoding_order_valid);
    assert_eq!(frame1.video_packets_expected, total_packets_per_frame1);
    assert_eq!(frame1.media_count, 1);

    let parity_frames1 = &frame1.parity_list;
    assert_eq!(parity_frames1.len(), 1);

    let parity_frame = parity_frames1.get_first().unwrap();
    assert_eq!(parity_frame.sequence_number, sequence_id1);
    assert!(!parity_frame.end_of_frame);
    assert_eq!(parity_frame.packet_timestamp, packet_timestamp1);
    assert_eq!(parity_frame.rtp_payload.as_ref(), payload1);
    assert_eq!(parity_frame.num_times_received, 1);
    assert!(parity_frame.is_start);
    assert!(parity_frame.is_end);
    assert_eq!(parity_frame.packet_arrival_time, packet_arrival_time1);

    assert_eq!(frame2.payload_type, payload_type);
    assert_eq!(frame2.ssrc, ssrc);
    assert_eq!(frame2.camera_status, u32::from(camera_status2));
    assert_eq!(frame2.ltr_bits, u32::from(ltr_bits2));
    assert_eq!(frame2.frame_sequence_number, frame_sequence_number2);
    assert!(frame2.is_frame_sequence_number_valid);
    assert_eq!(frame2.packet_timestamp, packet_timestamp2);
    assert!(!frame2.is_frame_scheduled);
    assert!(!frame2.is_ltrp_frame);
    assert!(!frame2.is_intra_frame);
    assert!(!frame2.is_out_of_order);
    assert_eq!(frame2.prev_frame_sequence_number, frame_sequence_number1);
    assert!(frame2.is_prev_frame_sequence_number_valid);
    assert!(!frame2.is_evicted);
    assert_eq!(frame2.frame_last_arrival_time, packet_arrival_time2);
    assert!(!frame2.is_first_frame);
    assert!(!frame2.is_complete);
    assert!(frame2.start_of_tracking_evicted_frames.is_none());
    assert!(!frame2.is_recovered);
    assert_eq!(frame2.decoding_order, decoding_order);
    assert!(frame2.is_decoding_order_valid);
    assert_eq!(frame2.video_packets_expected, total_packets_per_frame2);
    assert_eq!(frame2.media_count, 1);

    let parity_frames2 = &frame2.parity_list;
    assert_eq!(parity_frames2.len(), 1);

    let parity_frame = parity_frames2.get_first().unwrap();
    assert_eq!(parity_frame.sequence_number, sequence_id2);
    assert!(!parity_frame.end_of_frame);
    assert_eq!(parity_frame.packet_timestamp, packet_timestamp2);
    assert_eq!(parity_frame.rtp_payload.as_ref(), payload2);
    assert_eq!(parity_frame.num_times_received, 1);
    assert!(parity_frame.is_start);
    assert!(parity_frame.is_end);
    assert_eq!(parity_frame.packet_arrival_time, packet_arrival_time2);

    assert_eq!(frame3.payload_type, payload_type);
    assert_eq!(frame3.ssrc, ssrc);
    assert_eq!(frame3.camera_status, u32::from(camera_status3));
    assert_eq!(frame3.ltr_bits, u32::from(ltr_bits3));
    assert_eq!(frame3.frame_sequence_number, frame_sequence_number3);
    assert!(frame3.is_frame_sequence_number_valid);
    assert_eq!(frame3.packet_timestamp, packet_timestamp3);
    assert!(!frame3.is_frame_scheduled);
    assert!(!frame3.is_ltrp_frame);
    assert!(!frame3.is_intra_frame);
    assert!(!frame3.is_out_of_order);
    assert_eq!(frame3.prev_frame_sequence_number, frame_sequence_number2);
    assert!(frame3.is_prev_frame_sequence_number_valid);
    assert!(!frame3.is_evicted);
    assert_eq!(frame3.frame_last_arrival_time, packet_arrival_time3);
    assert!(!frame3.is_first_frame);
    assert!(!frame3.is_complete);
    assert!(frame3.start_of_tracking_evicted_frames.is_none());
    assert!(!frame3.is_recovered);
    assert_eq!(frame3.decoding_order, decoding_order);
    assert!(frame3.is_decoding_order_valid);
    assert_eq!(frame3.video_packets_expected, total_packets_per_frame3);
    assert_eq!(frame3.media_count, 1);

    let parity_frames3 = &frame3.parity_list;
    assert_eq!(parity_frames3.len(), 1);

    let parity_frame = parity_frames3.get_first().unwrap();
    assert_eq!(parity_frame.sequence_number, sequence_id3);
    assert!(!parity_frame.end_of_frame);
    assert_eq!(parity_frame.packet_timestamp, packet_timestamp3);
    assert_eq!(parity_frame.rtp_payload.as_ref(), payload3);
    assert_eq!(parity_frame.num_times_received, 1);
    assert!(parity_frame.is_start);
    assert!(parity_frame.is_end);
    assert_eq!(parity_frame.packet_arrival_time, packet_arrival_time3);
}

#[test]
fn duplicate_frame() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;
    let payload = &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    let sequence_id = 0xAABB;
    let packet_timestamp = 0x01020304;
    let is_first_packet = true;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(10);
    let decoding_order = 1;

    let camera_status = 0x01;
    let ltr_bits = 0x01;
    let frame_sequence_number = 1;
    let total_packets_per_frame = 1;

    let control_info = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status,
        ltr_bits,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame,
            frame_sequence_number,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload),
        extension: Bytes::new(),
    };
    buffer
        .add_packet(packet.clone(), decoding_order, None, control_info.clone())
        .unwrap();
    buffer.add_packet(packet, decoding_order, None, control_info).unwrap();

    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 1);
    let frame = frames_list.get_first().unwrap();

    assert_eq!(frame.payload_type, payload_type);
    assert_eq!(frame.ssrc, ssrc);
    assert_eq!(frame.frame_sequence_number, frame_sequence_number);
    assert!(frame.is_frame_sequence_number_valid);
    assert_eq!(frame.packet_timestamp, packet_timestamp);
    assert!(!frame.is_frame_scheduled);
    assert!(!frame.is_ltrp_frame);
    assert!(!frame.is_intra_frame);
    assert!(!frame.is_out_of_order);
    assert_eq!(frame.prev_frame_sequence_number, 0);
    assert!(!frame.is_prev_frame_sequence_number_valid);
    assert!(!frame.is_evicted);
    assert_eq!(frame.frame_last_arrival_time, packet_arrival_time);
    assert!(frame.is_first_frame);
    assert!(!frame.is_complete);
    assert!(frame.start_of_tracking_evicted_frames.is_none());
    assert!(!frame.is_recovered);
    assert_eq!(frame.decoding_order, decoding_order);
    assert!(frame.is_decoding_order_valid);
    assert_eq!(frame.video_packets_expected, total_packets_per_frame);
    assert_eq!(frame.media_count, 2);

    let parity_frames = &frame.parity_list;
    assert_eq!(parity_frames.len(), 1);

    let parity_frame = parity_frames.get_first().unwrap();
    assert_eq!(parity_frame.sequence_number, sequence_id);
    assert!(!parity_frame.end_of_frame);
    assert_eq!(parity_frame.packet_timestamp, packet_timestamp);
    assert_eq!(parity_frame.rtp_payload.as_ref(), payload);
    assert_eq!(parity_frame.num_times_received, 2);
    assert!(parity_frame.is_start);
    assert!(parity_frame.is_end);
    assert_eq!(parity_frame.packet_arrival_time, packet_arrival_time);
}

#[test]
fn duplicate_middle_of_frame() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;
    let payload1 = &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    let sequence_id1 = 0xAABB;
    let packet_timestamp = 0x01020304;
    let is_first_packet = true;
    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(10);
    let decoding_order = 1;

    let camera_status = 0x01;
    let ltr_bits = 0x01;
    let frame_sequence_number = 1;
    let total_packets_per_frame = 3;

    let control_info = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status,
        ltr_bits,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame,
            frame_sequence_number,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload1.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload1),
        extension: Bytes::new(),
    };

    let fragmented_nalu1 = FragmentationNalu {
        is_start: true,
        is_end: false,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(packet1, decoding_order, Some(fragmented_nalu1), control_info.clone())
        .unwrap();

    let sequence_id2 = sequence_id1 + 1;
    let packet_arrival_time2 = packet_arrival_time1 + time::Duration::milliseconds(10);
    let payload2 = &[0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F];

    let packet2 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id2,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload2.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload2),
        extension: Bytes::new(),
    };

    let fragmented_nalu2 = FragmentationNalu {
        is_start: false,
        is_end: false,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(
            packet2.clone(),
            decoding_order,
            Some(fragmented_nalu2),
            control_info.clone(),
        )
        .unwrap();

    let sequence_id3 = sequence_id2 + 1;
    let packet_arrival_time3 = packet_arrival_time2 + time::Duration::milliseconds(10);
    let payload3 = &[0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C];

    let packet3 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id3,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time3,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload3.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload3),
        extension: Bytes::new(),
    };

    let fragmented_nalu3 = FragmentationNalu {
        is_start: false,
        is_end: true,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(packet3, decoding_order, Some(fragmented_nalu3), control_info.clone())
        .unwrap();

    // Duplicated packet
    buffer
        .add_packet(packet2, decoding_order, Some(fragmented_nalu2), control_info)
        .unwrap();

    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 1);
    let frame = frames_list.get_first().unwrap();

    assert_eq!(frame.payload_type, payload_type);
    assert_eq!(frame.ssrc, ssrc);
    assert_eq!(frame.frame_sequence_number, frame_sequence_number);
    assert!(frame.is_frame_sequence_number_valid);
    assert_eq!(frame.packet_timestamp, packet_timestamp);
    assert!(!frame.is_frame_scheduled);
    assert!(!frame.is_ltrp_frame);
    assert!(!frame.is_intra_frame);
    assert!(!frame.is_out_of_order);
    assert_eq!(frame.prev_frame_sequence_number, 0);
    assert!(!frame.is_prev_frame_sequence_number_valid);
    assert!(!frame.is_evicted);
    assert_eq!(frame.frame_last_arrival_time, packet_arrival_time3);
    assert!(frame.is_first_frame);
    assert!(!frame.is_complete);
    assert!(frame.start_of_tracking_evicted_frames.is_none());
    assert!(!frame.is_recovered);
    assert_eq!(frame.decoding_order, decoding_order);
    assert!(frame.is_decoding_order_valid);
    assert_eq!(frame.video_packets_expected, total_packets_per_frame);
    assert_eq!(frame.media_count, 4);

    let parity_frames = &frame.parity_list;
    assert_eq!(parity_frames.len(), 3);

    let parity_frame1_index = parity_frames.first_index();
    let parity_frame1 = parity_frames.get(parity_frame1_index).unwrap();

    let parity_frame2_index = parity_frames.next_index(parity_frame1_index);
    let parity_frame2 = parity_frames.get(parity_frame2_index).unwrap();

    let parity_frame3_index = parity_frames.next_index(parity_frame2_index);
    let parity_frame3 = parity_frames.get(parity_frame3_index).unwrap();

    assert!(parity_frame2.sequence_number > parity_frame1.sequence_number);
    assert!(parity_frame3.sequence_number > parity_frame2.sequence_number);

    assert_eq!(parity_frame1.sequence_number, sequence_id1);
    assert!(!parity_frame1.end_of_frame);
    assert_eq!(parity_frame1.packet_timestamp, packet_timestamp);
    assert_eq!(parity_frame1.rtp_payload.as_ref(), payload1);
    assert_eq!(parity_frame1.num_times_received, 1);
    assert!(parity_frame1.is_start);
    assert!(!parity_frame1.is_end);
    assert_eq!(parity_frame1.packet_arrival_time, packet_arrival_time1);

    assert_eq!(parity_frame2.sequence_number, sequence_id2);
    assert!(!parity_frame2.end_of_frame);
    assert_eq!(parity_frame2.packet_timestamp, packet_timestamp);
    assert_eq!(parity_frame2.rtp_payload.as_ref(), payload2);
    assert_eq!(parity_frame2.num_times_received, 2);
    assert!(!parity_frame2.is_start);
    assert!(!parity_frame2.is_end);
    assert_eq!(parity_frame2.packet_arrival_time, packet_arrival_time2);

    assert_eq!(parity_frame3.sequence_number, sequence_id3);
    assert!(!parity_frame3.end_of_frame);
    assert_eq!(parity_frame3.packet_timestamp, packet_timestamp);
    assert_eq!(parity_frame3.rtp_payload.as_ref(), payload3);
    assert_eq!(parity_frame3.num_times_received, 1);
    assert!(!parity_frame3.is_start);
    assert!(parity_frame3.is_end);
    assert_eq!(parity_frame3.packet_arrival_time, packet_arrival_time3);
}

#[test]
fn frame_with_two_parity_frames() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;
    let payload1 = &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    let sequence_id1 = 0xAABB;
    let packet_timestamp = 0x01020304;
    let is_first_packet = true;
    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(10);
    let decoding_order = 1;

    let camera_status = 0x01;
    let ltr_bits = 0x01;
    let frame_sequence_number = 1;
    let total_packets_per_frame = 2;

    let control_info = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status,
        ltr_bits,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame,
            frame_sequence_number,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload1.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload1),
        extension: Bytes::new(),
    };

    let fragmented_nalu1 = FragmentationNalu {
        is_start: true,
        is_end: false,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(packet1, decoding_order, Some(fragmented_nalu1), control_info.clone())
        .unwrap();

    let sequence_id2 = sequence_id1 + 1;
    let packet_arrival_time2 = packet_arrival_time1 + time::Duration::milliseconds(10);
    let payload2 = &[0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F];

    let packet2 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id2,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload2.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload2),
        extension: Bytes::new(),
    };

    let fragmented_nalu2 = FragmentationNalu {
        is_start: false,
        is_end: true,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(packet2, decoding_order, Some(fragmented_nalu2), control_info)
        .unwrap();

    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 1);
    let frame = frames_list.get_first().unwrap();

    assert_eq!(frame.payload_type, payload_type);
    assert_eq!(frame.ssrc, ssrc);
    assert_eq!(frame.frame_sequence_number, frame_sequence_number);
    assert!(frame.is_frame_sequence_number_valid);
    assert_eq!(frame.packet_timestamp, packet_timestamp);
    assert!(!frame.is_frame_scheduled);
    assert!(!frame.is_ltrp_frame);
    assert!(!frame.is_intra_frame);
    assert!(!frame.is_out_of_order);
    assert_eq!(frame.prev_frame_sequence_number, 0);
    assert!(!frame.is_prev_frame_sequence_number_valid);
    assert!(!frame.is_evicted);
    assert_eq!(frame.frame_last_arrival_time, packet_arrival_time2);
    assert!(frame.is_first_frame);
    assert!(!frame.is_complete);
    assert!(frame.start_of_tracking_evicted_frames.is_none());
    assert!(!frame.is_recovered);
    assert_eq!(frame.decoding_order, decoding_order);
    assert!(frame.is_decoding_order_valid);
    assert_eq!(frame.video_packets_expected, total_packets_per_frame);
    assert_eq!(frame.media_count, total_packets_per_frame);

    let parity_frames = &frame.parity_list;
    assert_eq!(parity_frames.len(), 2);

    let parity_frame1 = parity_frames.get_first().unwrap();
    let parity_frame2 = parity_frames.get_last().unwrap();
    assert!(parity_frame2.sequence_number > parity_frame1.sequence_number);

    assert_eq!(parity_frame1.sequence_number, sequence_id1);
    assert!(!parity_frame1.end_of_frame);
    assert_eq!(parity_frame1.packet_timestamp, packet_timestamp);
    assert_eq!(parity_frame1.rtp_payload.as_ref(), payload1);
    assert_eq!(parity_frame1.num_times_received, 1);
    assert!(parity_frame1.is_start);
    assert!(!parity_frame1.is_end);
    assert_eq!(parity_frame1.packet_arrival_time, packet_arrival_time1);

    assert_eq!(parity_frame2.sequence_number, sequence_id2);
    assert!(!parity_frame2.end_of_frame);
    assert_eq!(parity_frame2.packet_timestamp, packet_timestamp);
    assert_eq!(parity_frame2.rtp_payload.as_ref(), payload2);
    assert_eq!(parity_frame2.num_times_received, 1);
    assert!(!parity_frame2.is_start);
    assert!(parity_frame2.is_end);
    assert_eq!(parity_frame2.packet_arrival_time, packet_arrival_time2);
}

#[test]
fn frame_with_three_parity_frames() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;
    let payload1 = &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    let sequence_id1 = 0xAABB;
    let packet_timestamp = 0x01020304;
    let is_first_packet = true;
    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(10);
    let decoding_order = 1;

    let camera_status = 0x01;
    let ltr_bits = 0x01;
    let frame_sequence_number = 1;
    let total_packets_per_frame = 3;

    let control_info = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status,
        ltr_bits,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame,
            frame_sequence_number,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload1.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload1),
        extension: Bytes::new(),
    };

    let fragmented_nalu1 = FragmentationNalu {
        is_start: true,
        is_end: false,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(packet1, decoding_order, Some(fragmented_nalu1), control_info.clone())
        .unwrap();

    let sequence_id2 = sequence_id1 + 1;
    let packet_arrival_time2 = packet_arrival_time1 + time::Duration::milliseconds(10);
    let payload2 = &[0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F];

    let packet2 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id2,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload2.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload2),
        extension: Bytes::new(),
    };

    let fragmented_nalu2 = FragmentationNalu {
        is_start: false,
        is_end: false,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(packet2, decoding_order, Some(fragmented_nalu2), control_info.clone())
        .unwrap();

    let sequence_id3 = sequence_id2 + 1;
    let packet_arrival_time3 = packet_arrival_time2 + time::Duration::milliseconds(10);
    let payload3 = &[0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C];

    let packet3 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id3,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time3,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload3.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload3),
        extension: Bytes::new(),
    };

    let fragmented_nalu3 = FragmentationNalu {
        is_start: false,
        is_end: true,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(packet3, decoding_order, Some(fragmented_nalu3), control_info)
        .unwrap();

    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 1);
    let frame = frames_list.get_first().unwrap();

    assert_eq!(frame.payload_type, payload_type);
    assert_eq!(frame.ssrc, ssrc);
    assert_eq!(frame.frame_sequence_number, frame_sequence_number);
    assert!(frame.is_frame_sequence_number_valid);
    assert_eq!(frame.packet_timestamp, packet_timestamp);
    assert!(!frame.is_frame_scheduled);
    assert!(!frame.is_ltrp_frame);
    assert!(!frame.is_intra_frame);
    assert!(!frame.is_out_of_order);
    assert_eq!(frame.prev_frame_sequence_number, 0);
    assert!(!frame.is_prev_frame_sequence_number_valid);
    assert!(!frame.is_evicted);
    assert_eq!(frame.frame_last_arrival_time, packet_arrival_time3);
    assert!(frame.is_first_frame);
    assert!(!frame.is_complete);
    assert!(frame.start_of_tracking_evicted_frames.is_none());
    assert!(!frame.is_recovered);
    assert_eq!(frame.decoding_order, decoding_order);
    assert!(frame.is_decoding_order_valid);
    assert_eq!(frame.video_packets_expected, total_packets_per_frame);
    assert_eq!(frame.media_count, total_packets_per_frame);

    let parity_frames = &frame.parity_list;
    assert_eq!(parity_frames.len(), 3);

    let parity_frame1_index = parity_frames.first_index();
    let parity_frame1 = parity_frames.get(parity_frame1_index).unwrap();

    let parity_frame2_index = parity_frames.next_index(parity_frame1_index);
    let parity_frame2 = parity_frames.get(parity_frame2_index).unwrap();

    let parity_frame3_index = parity_frames.next_index(parity_frame2_index);
    let parity_frame3 = parity_frames.get(parity_frame3_index).unwrap();

    assert!(parity_frame2.sequence_number > parity_frame1.sequence_number);
    assert!(parity_frame3.sequence_number > parity_frame2.sequence_number);

    assert_eq!(parity_frame1.sequence_number, sequence_id1);
    assert!(!parity_frame1.end_of_frame);
    assert_eq!(parity_frame1.packet_timestamp, packet_timestamp);
    assert_eq!(parity_frame1.rtp_payload.as_ref(), payload1);
    assert_eq!(parity_frame1.num_times_received, 1);
    assert!(parity_frame1.is_start);
    assert!(!parity_frame1.is_end);
    assert_eq!(parity_frame1.packet_arrival_time, packet_arrival_time1);

    assert_eq!(parity_frame2.sequence_number, sequence_id2);
    assert!(!parity_frame2.end_of_frame);
    assert_eq!(parity_frame2.packet_timestamp, packet_timestamp);
    assert_eq!(parity_frame2.rtp_payload.as_ref(), payload2);
    assert_eq!(parity_frame2.num_times_received, 1);
    assert!(!parity_frame2.is_start);
    assert!(!parity_frame2.is_end);
    assert_eq!(parity_frame2.packet_arrival_time, packet_arrival_time2);

    assert_eq!(parity_frame3.sequence_number, sequence_id3);
    assert!(!parity_frame3.end_of_frame);
    assert_eq!(parity_frame3.packet_timestamp, packet_timestamp);
    assert_eq!(parity_frame3.rtp_payload.as_ref(), payload3);
    assert_eq!(parity_frame3.num_times_received, 1);
    assert!(!parity_frame3.is_start);
    assert!(parity_frame3.is_end);
    assert_eq!(parity_frame3.packet_arrival_time, packet_arrival_time3);
}

#[test]
fn parity_packet_with_different_payload_type_is_not_processed() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let ssrc = 0x11223344;
    let payload_type = 2;
    let different_payload_type = 3;
    let packet_timestamp = 0x01020304;
    let sequence_id1 = 0xAABB;
    let sequence_id2 = sequence_id1 + 1;
    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH;
    let packet_arrival_time2 = packet_arrival_time1 + time::Duration::milliseconds(10);
    let decoding_order = 1;

    let payload1 = &[0xFF, 0xFF, 0xFF, 0xFF];
    let payload2 = &[0x0F, 0x0F, 0x0F, 0x0F];

    let control_info = VcMediaControlInfoFaceTimeVideo::default();

    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet: true,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload1.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload1),
        extension: Bytes::new(),
    };

    buffer
        .add_packet(packet1, decoding_order, None, control_info.clone())
        .unwrap();

    let frame = buffer.frame_list().get_first().unwrap();
    assert_eq!(frame.parity_list.len(), 1);
    assert_eq!(frame.decoding_order, decoding_order);
    assert!(frame.is_decoding_order_valid);
    assert_eq!(frame.media_count, 1);

    // Same frame timestamp/ssrc, but a different payload type should be ignored.
    let packet2 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type: different_payload_type,
        sequence_id: sequence_id2,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload2.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload2),
        extension: Bytes::new(),
    };

    buffer.add_packet(packet2, decoding_order, None, control_info).unwrap();

    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 1);
    let frame = frames_list.get_first().unwrap();
    assert_eq!(frame.payload_type, payload_type);
    assert_eq!(frame.parity_list.len(), 1);
    assert_eq!(frame.decoding_order, decoding_order);
    assert!(frame.is_decoding_order_valid);
    assert_eq!(frame.media_count, 2);

    let parity_frame = frame.parity_list.get_first().unwrap();
    assert_eq!(parity_frame.sequence_number, sequence_id1);
    assert_eq!(parity_frame.rtp_payload.as_ref(), payload1);
    assert_eq!(parity_frame.num_times_received, 1);
}

#[test]
fn unordered_packets() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;
    let decoding_order = 1;

    let packet_timestamp1 = 0x01020304;
    let packet_timestamp2 = packet_timestamp1 + 10;

    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH;
    let packet_arrival_time2 = packet_arrival_time1 + time::Duration::milliseconds(10);
    let packet_arrival_time3 = packet_arrival_time2 + time::Duration::milliseconds(10);
    let packet_arrival_time4 = packet_arrival_time3 + time::Duration::milliseconds(10);
    let packet_arrival_time5 = packet_arrival_time4 + time::Duration::milliseconds(10);

    // Packet 1
    let sequence_id1 = 0xAABB;
    let sequence_id4 = sequence_id1 + 1;

    // Packet 2
    let sequence_id3 = sequence_id4 + 1;
    let sequence_id2 = sequence_id3 + 1;
    let sequence_id5 = sequence_id2 + 1;

    let payload1 = &[0x11, 0x11, 0x11, 0x11];
    let payload2 = &[0x22, 0x22, 0x22, 0x22];
    let payload3 = &[0x23, 0x23, 0x23, 0x23];
    let payload4 = &[0x14, 0x14, 0x14, 0x14];
    let payload5 = &[0x25, 0x25, 0x25, 0x25];

    let camera_status1 = 0x01;
    let ltr_bits1 = 0x01;
    let frame_sequence_number1 = 1;
    let total_packets_per_frame1 = 2;

    let control_info1 = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: camera_status1,
        ltr_bits: ltr_bits1,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: total_packets_per_frame1,
            frame_sequence_number: frame_sequence_number1,
        }),
        fec_data: None,
        probe_size: None,
    };

    let camera_status2 = 0x02;
    let ltr_bits2 = 0x02;
    let frame_sequence_number2 = frame_sequence_number1 + 1;
    let total_packets_per_frame2 = 3;

    let control_info2 = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: camera_status2,
        ltr_bits: ltr_bits2,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: total_packets_per_frame2,
            frame_sequence_number: frame_sequence_number2,
        }),
        fec_data: None,
        probe_size: None,
    };

    // 1) Insert the first standalone packet.
    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp: packet_timestamp1,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet: true,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload1.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload1),
        extension: Bytes::new(),
    };
    let fragmented_nalu1 = FragmentationNalu {
        is_start: true,
        is_end: false,
        fragment_nalu: HevcNalUnitType::VPS,
    };
    buffer
        .add_packet(packet1, decoding_order, Some(fragmented_nalu1), control_info1.clone())
        .unwrap();

    // 2) Insert the second standalone packet.
    let packet2 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id2,
        packet_timestamp: packet_timestamp2,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload2.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload2),
        extension: Bytes::new(),
    };
    let fragmented_nalu2 = FragmentationNalu {
        is_start: false,
        is_end: false,
        fragment_nalu: HevcNalUnitType::VPS,
    };
    buffer
        .add_packet(packet2, decoding_order, Some(fragmented_nalu2), control_info2.clone())
        .unwrap();

    // 3) Insert a parity packet for the second standalone packet.
    let packet3 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id3,
        packet_timestamp: packet_timestamp2,
        packet_arrival_time: packet_arrival_time3,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload3.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload3),
        extension: Bytes::new(),
    };

    let fragmented_nalu3 = FragmentationNalu {
        is_start: true,
        is_end: false,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(packet3, decoding_order, Some(fragmented_nalu3), control_info2.clone())
        .unwrap();

    // 4) Insert a parity packet for the first standalone packet.
    let packet4 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id4,
        packet_timestamp: packet_timestamp1,
        packet_arrival_time: packet_arrival_time4,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload4.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload4),
        extension: Bytes::new(),
    };

    let fragmented_nalu4 = FragmentationNalu {
        is_start: false,
        is_end: true,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(packet4, decoding_order, Some(fragmented_nalu4), control_info1)
        .unwrap();

    // 5) Insert another parity packet for the second standalone packet.
    let packet5 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id5,
        packet_timestamp: packet_timestamp2,
        packet_arrival_time: packet_arrival_time5,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload5.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload5),
        extension: Bytes::new(),
    };

    let fragmented_nalu5 = FragmentationNalu {
        is_start: false,
        is_end: true,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(packet5, decoding_order, Some(fragmented_nalu5), control_info2)
        .unwrap();

    // 6) Extract frame list and check that it contains two frames.
    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 2);
    let frame1 = frames_list.get_first().unwrap();
    let frame2 = frames_list.get_last().unwrap();

    assert!(frame2.packet_timestamp > frame1.packet_timestamp);

    // 7) Check the first frame contains exactly two parity packets.
    assert_eq!(frame1.parity_list.len(), 2);

    // 8) Check the first frame and parity packets contain expected data.
    assert_eq!(frame1.payload_type, payload_type);
    assert_eq!(frame1.ssrc, ssrc);
    assert_eq!(frame1.camera_status, u32::from(camera_status1));
    assert_eq!(frame1.ltr_bits, u32::from(ltr_bits1));
    assert_eq!(frame1.frame_sequence_number, frame_sequence_number1);
    assert_eq!(frame1.packet_timestamp, packet_timestamp1);
    assert_eq!(frame1.frame_last_arrival_time, packet_arrival_time4);
    assert_eq!(frame1.video_packets_expected, total_packets_per_frame1);
    assert_eq!(frame1.decoding_order, decoding_order);
    assert!(frame1.is_decoding_order_valid);
    assert_eq!(frame1.media_count, 2);

    let frame1_parity1 = frame1.parity_list.get_first().unwrap();
    let frame1_parity2 = frame1.parity_list.get_last().unwrap();
    assert!(frame1_parity2.sequence_number > frame1_parity1.sequence_number);

    assert_eq!(frame1_parity1.sequence_number, sequence_id1);
    assert_eq!(frame1_parity1.rtp_payload.as_ref(), payload1);
    assert_eq!(frame1_parity1.packet_timestamp, packet_timestamp1);
    assert_eq!(frame1_parity1.packet_arrival_time, packet_arrival_time1);
    assert_eq!(frame1_parity1.num_times_received, 1);
    assert!(frame1_parity1.is_start);
    assert!(!frame1_parity1.is_end);

    assert_eq!(frame1_parity2.sequence_number, sequence_id4);
    assert_eq!(frame1_parity2.rtp_payload.as_ref(), payload4);
    assert_eq!(frame1_parity2.packet_timestamp, packet_timestamp1);
    assert_eq!(frame1_parity2.packet_arrival_time, packet_arrival_time4);
    assert_eq!(frame1_parity2.num_times_received, 1);
    assert!(!frame1_parity2.is_start);
    assert!(frame1_parity2.is_end);

    // 9) Check the second frame contains exactly three parity packets.
    assert_eq!(frame2.parity_list.len(), 3);

    // 10) Check the second frame and parity packets contain expected data.
    assert_eq!(frame2.payload_type, payload_type);
    assert_eq!(frame2.ssrc, ssrc);
    assert_eq!(frame2.camera_status, u32::from(camera_status2));
    assert_eq!(frame2.ltr_bits, u32::from(ltr_bits2));
    assert_eq!(frame2.frame_sequence_number, frame_sequence_number2);
    assert_eq!(frame2.packet_timestamp, packet_timestamp2);
    assert_eq!(frame2.frame_last_arrival_time, packet_arrival_time5);
    assert_eq!(frame2.video_packets_expected, total_packets_per_frame2);
    assert_eq!(frame2.decoding_order, decoding_order);
    assert!(frame2.is_decoding_order_valid);
    assert_eq!(frame2.media_count, 3);

    let frame2_parity1_index = frame2.parity_list.first_index();
    let frame2_parity1 = frame2.parity_list.get(frame2_parity1_index).unwrap();
    let frame2_parity2_index = frame2.parity_list.next_index(frame2_parity1_index);
    let frame2_parity2 = frame2.parity_list.get(frame2_parity2_index).unwrap();
    let frame2_parity3 = frame2.parity_list.get_last().unwrap();

    assert!(frame2_parity2.sequence_number > frame2_parity1.sequence_number);
    assert!(frame2_parity3.sequence_number > frame2_parity2.sequence_number);

    assert_eq!(frame2_parity1.sequence_number, sequence_id3);
    assert_eq!(frame2_parity1.rtp_payload.as_ref(), payload3);
    assert_eq!(frame2_parity1.packet_timestamp, packet_timestamp2);
    assert_eq!(frame2_parity1.packet_arrival_time, packet_arrival_time3);
    assert_eq!(frame2_parity1.num_times_received, 1);
    assert!(frame2_parity1.is_start);
    assert!(!frame2_parity1.is_end);

    assert_eq!(frame2_parity2.sequence_number, sequence_id2);
    assert_eq!(frame2_parity2.rtp_payload.as_ref(), payload2);
    assert_eq!(frame2_parity2.packet_timestamp, packet_timestamp2);
    assert_eq!(frame2_parity2.packet_arrival_time, packet_arrival_time2);
    assert_eq!(frame2_parity2.num_times_received, 1);
    assert!(!frame2_parity2.is_start);
    assert!(!frame2_parity2.is_end);

    assert_eq!(frame2_parity3.sequence_number, sequence_id5);
    assert_eq!(frame2_parity3.rtp_payload.as_ref(), payload5);
    assert_eq!(frame2_parity3.packet_timestamp, packet_timestamp2);
    assert_eq!(frame2_parity3.packet_arrival_time, packet_arrival_time5);
    assert_eq!(frame2_parity3.num_times_received, 1);
    assert!(!frame2_parity3.is_start);
    assert!(frame2_parity3.is_end);
}

#[test]
fn three_packets_second_arrives_after_third() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;
    let decoding_order = 1;

    let packet_timestamp = 0x01020304;
    let sequence_id1 = 0xAABB;
    let sequence_id2 = sequence_id1 + 1;
    let sequence_id3 = sequence_id2 + 1;

    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH;
    let packet_arrival_time3 = packet_arrival_time1 + time::Duration::milliseconds(10);
    let packet_arrival_time2 = packet_arrival_time3 + time::Duration::milliseconds(10);

    let payload1 = &[0x11, 0x11, 0x11, 0x11];
    let payload2 = &[0x22, 0x22, 0x22, 0x22];
    let payload3 = &[0x33, 0x33, 0x33, 0x33];

    let control_info = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: 0x01,
        ltr_bits: 0x01,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: 3,
            frame_sequence_number: 1,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet: true,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload1.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload1),
        extension: Bytes::new(),
    };
    let fragmented_nalu1 = FragmentationNalu {
        is_start: true,
        is_end: false,
        fragment_nalu: HevcNalUnitType::VPS,
    };
    buffer
        .add_packet(packet1, decoding_order, Some(fragmented_nalu1), control_info.clone())
        .unwrap();

    // Packet #3 arrives before packet #2.
    let packet3 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id3,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time3,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload3.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload3),
        extension: Bytes::new(),
    };
    let fragmented_nalu3 = FragmentationNalu {
        is_start: false,
        is_end: true,
        fragment_nalu: HevcNalUnitType::VPS,
    };
    buffer
        .add_packet(packet3, decoding_order, Some(fragmented_nalu3), control_info.clone())
        .unwrap();

    let packet2 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id2,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload2.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload2),
        extension: Bytes::new(),
    };
    let fragmented_nalu2 = FragmentationNalu {
        is_start: false,
        is_end: false,
        fragment_nalu: HevcNalUnitType::VPS,
    };
    buffer
        .add_packet(packet2, decoding_order, Some(fragmented_nalu2), control_info)
        .unwrap();

    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 1);
    let frame = frames_list.get_first().unwrap();

    assert_eq!(frame.packet_timestamp, packet_timestamp);
    assert_eq!(frame.frame_sequence_number, 1);
    assert_eq!(frame.video_packets_expected, 3);
    assert_eq!(frame.frame_last_arrival_time, packet_arrival_time2);
    assert_eq!(frame.decoding_order, decoding_order);
    assert!(frame.is_decoding_order_valid);
    assert_eq!(frame.media_count, 3);

    let parity_frames = &frame.parity_list;
    assert_eq!(parity_frames.len(), 3);

    let parity_frame1_index = parity_frames.first_index();
    let parity_frame1 = parity_frames.get(parity_frame1_index).unwrap();
    let parity_frame2_index = parity_frames.next_index(parity_frame1_index);
    let parity_frame2 = parity_frames.get(parity_frame2_index).unwrap();
    let parity_frame3 = parity_frames.get_last().unwrap();

    // Parity packets are kept in sequence-number order, even with out-of-order arrival.
    assert!(parity_frame2.sequence_number > parity_frame1.sequence_number);
    assert!(parity_frame3.sequence_number > parity_frame2.sequence_number);

    assert_eq!(parity_frame1.sequence_number, sequence_id1);
    assert_eq!(parity_frame1.rtp_payload.as_ref(), payload1);
    assert_eq!(parity_frame1.packet_arrival_time, packet_arrival_time1);
    assert!(parity_frame1.is_start);
    assert!(!parity_frame1.is_end);

    assert_eq!(parity_frame2.sequence_number, sequence_id2);
    assert_eq!(parity_frame2.rtp_payload.as_ref(), payload2);
    assert_eq!(parity_frame2.packet_arrival_time, packet_arrival_time2);
    assert!(!parity_frame2.is_start);
    assert!(!parity_frame2.is_end);

    assert_eq!(parity_frame3.sequence_number, sequence_id3);
    assert_eq!(parity_frame3.rtp_payload.as_ref(), payload3);
    assert_eq!(parity_frame3.packet_arrival_time, packet_arrival_time3);
    assert!(!parity_frame3.is_start);
    assert!(parity_frame3.is_end);
}

#[test]
fn three_standalone_frames_second_arrives_after_third() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;
    let decoding_order = 1;

    let sequence_id1 = 0xAABB;
    let sequence_id2 = sequence_id1 + 1;
    let sequence_id3 = sequence_id2 + 1;

    let packet_timestamp1 = 0x01020304;
    let packet_timestamp2 = packet_timestamp1 + 10;
    let packet_timestamp3 = packet_timestamp2 + 10;

    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH;
    let packet_arrival_time3 = packet_arrival_time1 + time::Duration::milliseconds(10);
    let packet_arrival_time2 = packet_arrival_time3 + time::Duration::milliseconds(10);

    let payload1 = &[0x11, 0x11, 0x11, 0x11];
    let payload2 = &[0x22, 0x22, 0x22, 0x22];
    let payload3 = &[0x33, 0x33, 0x33, 0x33];

    let frame_sequence_number1 = 1;
    let frame_sequence_number2 = 2;
    let frame_sequence_number3 = 3;
    let total_packets_per_frame = 1;

    let control_info1 = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: 0x01,
        ltr_bits: 0x01,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame,
            frame_sequence_number: frame_sequence_number1,
        }),
        fec_data: None,
        probe_size: None,
    };

    let control_info2 = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: 0x02,
        ltr_bits: 0x02,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame,
            frame_sequence_number: frame_sequence_number2,
        }),
        fec_data: None,
        probe_size: None,
    };

    let control_info3 = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: 0x03,
        ltr_bits: 0x03,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame,
            frame_sequence_number: frame_sequence_number3,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp: packet_timestamp1,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet: true,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload1.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload1),
        extension: Bytes::new(),
    };
    buffer.add_packet(packet1, decoding_order, None, control_info1).unwrap();

    // Frame #3 arrives before frame #2.
    let packet3 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id3,
        packet_timestamp: packet_timestamp3,
        packet_arrival_time: packet_arrival_time3,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload3.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload3),
        extension: Bytes::new(),
    };
    buffer.add_packet(packet3, decoding_order, None, control_info3).unwrap();

    let packet2 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id2,
        packet_timestamp: packet_timestamp2,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload2.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload2),
        extension: Bytes::new(),
    };
    buffer.add_packet(packet2, decoding_order, None, control_info2).unwrap();

    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 3);

    let frame1_index = frames_list.first_index();
    let frame1 = frames_list.get(frame1_index).unwrap();
    let frame2_index = frames_list.next_index(frame1_index);
    let frame2 = frames_list.get(frame2_index).unwrap();
    let frame3 = frames_list.get_last().unwrap();

    assert!(frame2.packet_timestamp > frame1.packet_timestamp);
    assert!(frame3.packet_timestamp > frame2.packet_timestamp);

    assert_eq!(frame1.frame_sequence_number, frame_sequence_number1);
    assert_eq!(frame1.frame_last_arrival_time, packet_arrival_time1);
    assert_eq!(frame1.video_packets_expected, total_packets_per_frame);
    assert_eq!(frame1.media_count, 1);
    assert_eq!(frame1.decoding_order, decoding_order);
    assert!(frame1.is_decoding_order_valid);
    assert!(frame1.is_first_frame);
    assert_eq!(frame1.parity_list.len(), 1);

    assert_eq!(frame2.frame_sequence_number, frame_sequence_number2);
    assert_eq!(frame2.prev_frame_sequence_number, frame_sequence_number1);
    assert!(frame2.is_prev_frame_sequence_number_valid);
    assert_eq!(frame2.frame_last_arrival_time, packet_arrival_time2);
    assert_eq!(frame2.video_packets_expected, total_packets_per_frame);
    assert_eq!(frame2.media_count, 1);
    assert_eq!(frame2.decoding_order, decoding_order);
    assert!(frame2.is_decoding_order_valid);
    assert!(!frame2.is_first_frame);
    assert_eq!(frame2.parity_list.len(), 1);

    assert_eq!(frame3.frame_sequence_number, frame_sequence_number3);
    assert_eq!(frame3.prev_frame_sequence_number, frame_sequence_number2);
    assert!(frame3.is_prev_frame_sequence_number_valid);
    assert_eq!(frame3.frame_last_arrival_time, packet_arrival_time3);
    assert_eq!(frame3.video_packets_expected, total_packets_per_frame);
    assert_eq!(frame3.media_count, 1);
    assert_eq!(frame3.decoding_order, decoding_order);
    assert!(frame3.is_decoding_order_valid);
    assert!(!frame3.is_first_frame);
    assert_eq!(frame3.parity_list.len(), 1);

    let parity1 = frame1.parity_list.get_first().unwrap();
    assert_eq!(parity1.sequence_number, sequence_id1);
    assert_eq!(parity1.rtp_payload.as_ref(), payload1);
    assert_eq!(parity1.packet_arrival_time, packet_arrival_time1);
    assert!(parity1.is_start);
    assert!(parity1.is_end);

    let parity2 = frame2.parity_list.get_first().unwrap();
    assert_eq!(parity2.sequence_number, sequence_id2);
    assert_eq!(parity2.rtp_payload.as_ref(), payload2);
    assert_eq!(parity2.packet_arrival_time, packet_arrival_time2);
    assert!(parity2.is_start);
    assert!(parity2.is_end);

    let parity3 = frame3.parity_list.get_first().unwrap();
    assert_eq!(parity3.sequence_number, sequence_id3);
    assert_eq!(parity3.rtp_payload.as_ref(), payload3);
    assert_eq!(parity3.packet_arrival_time, packet_arrival_time3);
    assert!(parity3.is_start);
    assert!(parity3.is_end);
}

#[test]
fn frames_are_ordered_from_smaller_to_higher_timestamp() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;

    let sequence_id1 = 0xAABB;
    let sequence_id2 = sequence_id1 + 1;
    let sequence_id3 = sequence_id2 + 1;

    let packet_timestamp1 = 0x01020304;
    let packet_timestamp2 = packet_timestamp1 + 10;
    let packet_timestamp3 = packet_timestamp2 + 16;

    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH;
    let packet_arrival_time2 = packet_arrival_time1 + time::Duration::milliseconds(10);
    let packet_arrival_time3 = packet_arrival_time2 + time::Duration::milliseconds(10);

    let packet1 = AvcRtpPacket {
        end_of_frame: true,
        ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp: packet_timestamp1,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet: true,
        network_packet_size: 12 /* RTP header size */ + 28, /* UDP IpV4 header size*/
        is_audio_duplicate: false,
        payload: Bytes::new(),
        extension: Bytes::new(),
    };
    let packet2 = AvcRtpPacket {
        end_of_frame: true,
        ssrc,
        payload_type,
        sequence_id: sequence_id2,
        packet_timestamp: packet_timestamp2,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28, /* UDP IpV4 header size*/
        is_audio_duplicate: false,
        payload: Bytes::new(),
        extension: Bytes::new(),
    };

    let packet3 = AvcRtpPacket {
        end_of_frame: true,
        ssrc,
        payload_type,
        sequence_id: sequence_id3,
        packet_timestamp: packet_timestamp3,
        packet_arrival_time: packet_arrival_time3,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28, /* UDP IpV4 header size*/
        is_audio_duplicate: false,
        payload: Bytes::new(),
        extension: Bytes::new(),
    };

    buffer
        .add_packet(packet3, 0, None, VcMediaControlInfoFaceTimeVideo::default())
        .unwrap();

    buffer
        .add_packet(packet2, 0, None, VcMediaControlInfoFaceTimeVideo::default())
        .unwrap();

    buffer
        .add_packet(packet1, 0, None, VcMediaControlInfoFaceTimeVideo::default())
        .unwrap();

    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 3);
    let head_index = frames_list.first_index();
    let frame1 = frames_list.get(head_index).unwrap();

    let next_frame_index = frames_list.next_index(head_index);
    let frame2 = frames_list.get(next_frame_index).unwrap();

    let frame3 = frames_list.get(frames_list.next_index(next_frame_index)).unwrap();
    assert!(frame2.packet_timestamp > frame1.packet_timestamp);
    assert!(frame3.packet_timestamp > frame2.packet_timestamp);

    assert_eq!(frame1.packet_timestamp, packet_timestamp1);
    assert_eq!(frame2.packet_timestamp, packet_timestamp2);
    assert_eq!(frame3.packet_timestamp, packet_timestamp3);
}

#[test]
fn frame_with_two_parity_packets_arrive_late() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);
    let payload_type = 2;
    let ssrc = 0x11223344;
    let payload1 = &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    let sequence_id1 = 0xAABB;
    let packet_timestamp = 0x01020304;
    let is_first_packet = true;
    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(10);
    let decoding_order = 1;

    let camera_status = 0x01;
    let ltr_bits = 0x01;
    let frame_sequence_number = 1;
    let total_packets_per_frame = 2;

    let should_schedule_past_incomplete_frame = true;
    let last_assembled_timestamp = packet_timestamp + 1;
    let last_playout_rtp_timestamp = packet_timestamp + 2;

    buffer = buffer
        .with_should_schedule_past_incomplete_frame(should_schedule_past_incomplete_frame)
        .with_last_assembled_timestamp(last_assembled_timestamp)
        .with_last_playout_rtp_timestamp(last_playout_rtp_timestamp);

    let control_info = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status,
        ltr_bits,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame,
            frame_sequence_number,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload1.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload1),
        extension: Bytes::new(),
    };

    let fragmented_nalu1 = FragmentationNalu {
        is_start: true,
        is_end: false,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(packet1, decoding_order, Some(fragmented_nalu1), control_info.clone())
        .unwrap();

    let packet1_processed_time = buffer.last_time_packet_processed();

    let sequence_id2 = sequence_id1 + 1;
    let packet_arrival_time2 = packet_arrival_time1 + time::Duration::milliseconds(10);
    let payload2 = &[0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F];

    let packet2 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id2,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload2.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload2),
        extension: Bytes::new(),
    };

    let fragmented_nalu2 = FragmentationNalu {
        is_start: false,
        is_end: true,
        fragment_nalu: HevcNalUnitType::VPS,
    };

    buffer
        .add_packet(packet2, decoding_order, Some(fragmented_nalu2), control_info)
        .unwrap();

    assert_eq!(buffer.frame_list().len(), 0);
    let incompleted_frames_list = buffer.incompleted_frames_list();
    assert_eq!(incompleted_frames_list.len(), 1);

    let frame = incompleted_frames_list.get_first().unwrap();

    assert_eq!(frame.payload_type, payload_type);
    assert_eq!(frame.ssrc, ssrc);
    assert_eq!(frame.frame_sequence_number, frame_sequence_number);
    assert!(frame.is_frame_sequence_number_valid);
    assert_eq!(frame.packet_timestamp, packet_timestamp);
    assert!(!frame.is_frame_scheduled);
    assert!(!frame.is_ltrp_frame);
    assert!(!frame.is_intra_frame);
    assert!(!frame.is_out_of_order);
    assert_eq!(frame.prev_frame_sequence_number, 0);
    assert!(!frame.is_prev_frame_sequence_number_valid);
    assert!(frame.is_evicted);
    assert_eq!(frame.frame_last_arrival_time, packet_arrival_time2);
    assert!(frame.is_first_frame);
    assert!(!frame.is_complete);
    assert!(!frame.is_recovered);
    assert_eq!(frame.decoding_order, decoding_order);
    assert!(frame.is_decoding_order_valid);
    assert_eq!(frame.video_packets_expected, total_packets_per_frame);
    assert_eq!(frame.media_count, total_packets_per_frame);

    let seconds_offset = (f64::from(last_playout_rtp_timestamp) - f64::from(packet_timestamp)) / RTP_CLOCK_RATE;
    let expected_tracking_start = packet1_processed_time - time::Duration::seconds_f64(seconds_offset);
    assert_eq!(frame.start_of_tracking_evicted_frames, Some(expected_tracking_start));

    let parity_frames = &frame.parity_list;
    assert_eq!(parity_frames.len(), 2);

    let parity_frame1 = parity_frames.get_first().unwrap();
    let parity_frame2 = parity_frames.get_last().unwrap();
    assert!(parity_frame2.sequence_number > parity_frame1.sequence_number);

    assert_eq!(parity_frame1.sequence_number, sequence_id1);
    assert!(!parity_frame1.end_of_frame);
    assert_eq!(parity_frame1.packet_timestamp, packet_timestamp);
    assert_eq!(parity_frame1.rtp_payload.as_ref(), payload1);
    assert_eq!(parity_frame1.num_times_received, 1);
    assert!(parity_frame1.is_start);
    assert!(!parity_frame1.is_end);
    assert_eq!(parity_frame1.packet_arrival_time, packet_arrival_time1);

    assert_eq!(parity_frame2.sequence_number, sequence_id2);
    assert!(!parity_frame2.end_of_frame);
    assert_eq!(parity_frame2.packet_timestamp, packet_timestamp);
    assert_eq!(parity_frame2.rtp_payload.as_ref(), payload2);
    assert_eq!(parity_frame2.num_times_received, 1);
    assert!(!parity_frame2.is_start);
    assert!(parity_frame2.is_end);
    assert_eq!(parity_frame2.packet_arrival_time, packet_arrival_time2);
}

#[test]
fn one_standalone_packet_arrives_in_time_and_other_standalone_packet_arrives_late() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;
    let payload1 = &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    let sequence_id1 = 0xAABB;
    let packet_timestamp1 = 0x01020304;
    let is_first_packet = true;
    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH;
    let decoding_order = 1;

    let camera_status1 = 0x01;
    let ltr_bits1 = 0x01;
    let frame_sequence_number1 = 2;
    let total_packets_per_frame1 = 1;

    let should_schedule_past_incomplete_frame = true;
    let last_assembled_timestamp = packet_timestamp1 - 2;
    let last_playout_rtp_timestamp = packet_timestamp1 - 1;

    buffer = buffer
        .with_should_schedule_past_incomplete_frame(should_schedule_past_incomplete_frame)
        .with_last_assembled_timestamp(last_assembled_timestamp)
        .with_last_playout_rtp_timestamp(last_playout_rtp_timestamp);

    let control_info1 = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: camera_status1,
        ltr_bits: ltr_bits1,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: total_packets_per_frame1,
            frame_sequence_number: frame_sequence_number1,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp: packet_timestamp1,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload1.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload1),
        extension: Bytes::new(),
    };
    buffer.add_packet(packet1, decoding_order, None, control_info1).unwrap();

    let sequence_id2 = sequence_id1 - 100;
    let packet_timestamp2 = last_assembled_timestamp - 10;
    let packet_arrival_time2 = packet_arrival_time1 + time::Duration::milliseconds(10);
    let payload2 = &[0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F, 0x0F];

    let camera_status2 = 0x02;
    let ltr_bits2 = 0x02;
    let frame_sequence_number2 = frame_sequence_number1 - 1;
    let total_packets_per_frame2 = total_packets_per_frame1;

    let control_info2 = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: camera_status2,
        ltr_bits: ltr_bits2,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: total_packets_per_frame2,
            frame_sequence_number: frame_sequence_number2,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet2 = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id: sequence_id2,
        packet_timestamp: packet_timestamp2,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload2.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload2),
        extension: Bytes::new(),
    };
    buffer.add_packet(packet2, decoding_order, None, control_info2).unwrap();

    let frames_list = buffer.frame_list();
    assert_eq!(frames_list.len(), 1);
    let incompleted_frames_list = buffer.incompleted_frames_list();
    assert_eq!(incompleted_frames_list.len(), 1);

    let frame1 = frames_list.get_first().unwrap();
    let frame2 = incompleted_frames_list.get_first().unwrap();

    assert!(frame2.packet_timestamp < frame1.packet_timestamp);

    assert_eq!(frame1.payload_type, payload_type);
    assert_eq!(frame1.ssrc, ssrc);
    assert_eq!(frame1.camera_status, u32::from(camera_status1));
    assert_eq!(frame1.ltr_bits, u32::from(ltr_bits1));
    assert_eq!(frame1.frame_sequence_number, frame_sequence_number1);
    assert!(frame1.is_frame_sequence_number_valid);
    assert_eq!(frame1.packet_timestamp, packet_timestamp1);
    assert!(!frame1.is_frame_scheduled);
    assert!(!frame1.is_ltrp_frame);
    assert!(!frame1.is_intra_frame);
    assert!(!frame1.is_out_of_order);
    assert_eq!(frame1.prev_frame_sequence_number, 0);
    assert!(!frame1.is_prev_frame_sequence_number_valid);
    assert!(!frame1.is_evicted);
    assert_eq!(frame1.frame_last_arrival_time, packet_arrival_time1);
    assert!(frame1.is_first_frame);
    assert!(!frame1.is_complete);
    assert!(frame1.start_of_tracking_evicted_frames.is_none());
    assert!(!frame1.is_recovered);
    assert_eq!(frame1.decoding_order, decoding_order);
    assert!(frame1.is_decoding_order_valid);
    assert_eq!(frame1.video_packets_expected, total_packets_per_frame1);
    assert_eq!(frame1.media_count, 1);

    let parity_frames1 = &frame1.parity_list;
    assert_eq!(parity_frames1.len(), 1);

    let parity_frame = parity_frames1.get_first().unwrap();
    assert_eq!(parity_frame.sequence_number, sequence_id1);
    assert!(!parity_frame.end_of_frame);
    assert_eq!(parity_frame.packet_timestamp, packet_timestamp1);
    assert_eq!(parity_frame.rtp_payload.as_ref(), payload1);
    assert_eq!(parity_frame.num_times_received, 1);
    assert!(parity_frame.is_start);
    assert!(parity_frame.is_end);
    assert_eq!(parity_frame.packet_arrival_time, packet_arrival_time1);

    assert_eq!(frame2.payload_type, payload_type);
    assert_eq!(frame2.ssrc, ssrc);
    assert_eq!(frame2.camera_status, u32::from(camera_status2));
    assert_eq!(frame2.ltr_bits, u32::from(ltr_bits2));
    assert_eq!(frame2.frame_sequence_number, frame_sequence_number2);
    assert!(frame2.is_frame_sequence_number_valid);
    assert_eq!(frame2.packet_timestamp, packet_timestamp2);
    assert!(!frame2.is_frame_scheduled);
    assert!(!frame2.is_ltrp_frame);
    assert!(!frame2.is_intra_frame);
    assert!(!frame2.is_out_of_order);
    assert_eq!(frame2.prev_frame_sequence_number, 0);
    assert!(!frame2.is_prev_frame_sequence_number_valid);
    assert!(frame2.is_evicted);
    assert_eq!(frame2.frame_last_arrival_time, packet_arrival_time2);
    assert!(!frame2.is_first_frame);
    assert!(!frame2.is_complete);

    let seconds_offset = (f64::from(last_playout_rtp_timestamp) - f64::from(packet_timestamp2)) / RTP_CLOCK_RATE;
    let packet2_processed_time = buffer.last_time_packet_processed();
    let expected_tracking_start = packet2_processed_time - time::Duration::seconds_f64(seconds_offset);
    assert_eq!(frame2.start_of_tracking_evicted_frames, Some(expected_tracking_start));

    assert!(!frame2.is_recovered);
    assert_eq!(frame2.decoding_order, decoding_order);
    assert!(frame2.is_decoding_order_valid);
    assert_eq!(frame2.video_packets_expected, total_packets_per_frame2);
    assert_eq!(frame2.media_count, 1);

    let parity_frames2 = &frame2.parity_list;
    assert_eq!(parity_frames2.len(), 1);

    let parity_frame = parity_frames2.get_first().unwrap();
    assert_eq!(parity_frame.sequence_number, sequence_id2);
    assert!(!parity_frame.end_of_frame);
    assert_eq!(parity_frame.packet_timestamp, packet_timestamp2);
    assert_eq!(parity_frame.rtp_payload.as_ref(), payload2);
    assert_eq!(parity_frame.num_times_received, 1);
    assert!(parity_frame.is_start);
    assert!(parity_frame.is_end);
    assert_eq!(parity_frame.packet_arrival_time, packet_arrival_time2);
}

#[test]
fn standalone_frame_arrives_late_and_past_incomplete_scheduling_is_disabled() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let payload_type = 2;
    let ssrc = 0x11223344;
    let payload = &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    let sequence_id = 0xAABB;
    let packet_timestamp = 0x01020304;
    let is_first_packet = true;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH;
    let decoding_order = 1;

    let camera_status = 0x01;
    let ltr_bits = 0x01;
    let frame_sequence_number = 1;
    let total_packets_per_frame = 1;

    let should_schedule_past_incomplete_frame = false;
    let last_assembled_timestamp = packet_timestamp + 1;
    let last_playout_rtp_timestamp = packet_timestamp + 2;

    buffer = buffer
        .with_should_schedule_past_incomplete_frame(should_schedule_past_incomplete_frame)
        .with_last_assembled_timestamp(last_assembled_timestamp)
        .with_last_playout_rtp_timestamp(last_playout_rtp_timestamp);

    let control_info = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status,
        ltr_bits,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame,
            frame_sequence_number,
        }),
        fec_data: None,
        probe_size: None,
    };

    let packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc,
        payload_type,
        sequence_id,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet,
        network_packet_size: 12 /* RTP header size */ + 28 /* UDP IpV4 header size*/ + payload.len(),
        is_audio_duplicate: false,
        payload: Bytes::from_static(payload),
        extension: Bytes::new(),
    };
    buffer.add_packet(packet, decoding_order, None, control_info).unwrap();

    assert_eq!(buffer.frame_list().len(), 0);
    assert_eq!(buffer.incompleted_frames_list().len(), 0);
}

#[test]
fn correct_frame_stats_sequence_number_matches() {
    let frame_sequence_number: u16 = 0x1234;

    let frame_stats = BurstyLossStatistics {
        frame_sequence_number: Some(frame_sequence_number),
        max_video_packets_lost_per_frame: 2,
        ..Default::default()
    };

    let mut bursty_loss_statistics = [BurstyLossStatistics::default(); 128];
    bursty_loss_statistics[usize::from(frame_sequence_number) & 127] = frame_stats;

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_bursty_loss_statistics(bursty_loss_statistics);

    buffer.correct_frame_stats(frame_sequence_number);

    let bursty_loss_stats = buffer.bursty_loss_statistics();
    assert_eq!(
        bursty_loss_stats[usize::from(frame_sequence_number) & 127].max_video_packets_lost_per_frame,
        1
    );
}

#[test]
fn correct_frame_stats_skips_entry_with_mismatched_sequence_number() {
    let frame_sequence_number: u16 = 0x1234;

    let frame_stats = BurstyLossStatistics {
        frame_sequence_number: Some(frame_sequence_number + 1),
        max_video_packets_lost_per_frame: 2,
        ..Default::default()
    };

    let mut bursty_loss_statistics = [BurstyLossStatistics::default(); 128];
    bursty_loss_statistics[usize::from(frame_sequence_number) & 127] = frame_stats;

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_bursty_loss_statistics(bursty_loss_statistics);

    buffer.correct_frame_stats(frame_sequence_number);

    let bursty_loss_stats = buffer.bursty_loss_statistics();
    assert_eq!(
        bursty_loss_stats[usize::from(frame_sequence_number) & 127].max_video_packets_lost_per_frame,
        2
    );
}

#[test]
fn correct_frame_stats_video_loss_count_saturates_at_zero() {
    let frame_sequence_number: u16 = 0x1234;

    let frame_stats = BurstyLossStatistics {
        frame_sequence_number: Some(frame_sequence_number),
        max_video_packets_lost_per_frame: 0,
        ..Default::default()
    };

    let mut bursty_loss_statistics = [BurstyLossStatistics::default(); 128];
    bursty_loss_statistics[usize::from(frame_sequence_number) & 127] = frame_stats;

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_bursty_loss_statistics(bursty_loss_statistics);

    buffer.correct_frame_stats(frame_sequence_number);

    let bursty_loss_stats = buffer.bursty_loss_statistics();
    // Check that the `max_video_packets_lost_per_frame` saturates at zero.
    assert_eq!(
        bursty_loss_stats[usize::from(frame_sequence_number) & 127].max_video_packets_lost_per_frame,
        0
    );
}

#[test]
fn process_frame_stats_caches_max_loss_frame_and_updates_loss_histograms() {
    let last_assembled_frame_time = OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(10);

    // Frame 1: loss ratio = 2 / 4 = 50 %
    let frame1_sequence_number: u16 = 0x82;
    let frame1_size = 4;
    let frame1_max_video_packets_lost_per_frame = 2;

    // Frame 2: loss ratio = 3 / 4 = 75 %
    let frame2_sequence_number: u16 = frame1_sequence_number + 0x10;
    let frame2_size = 4;
    let frame2_max_video_packets_lost_per_frame = 3;

    let frame1_stats = BurstyLossStatistics {
        frame_sequence_number: Some(frame1_sequence_number),
        packet_timestamp: 0x01020304,
        size: frame1_size,
        max_video_packets_lost_per_frame: frame1_max_video_packets_lost_per_frame,
        packet_arrival_time: last_assembled_frame_time - time::Duration::seconds(2),
        history: [BurstyLossStatisticHistoryEntry::default(); 128],
        ..Default::default()
    };
    let frame2_stats = BurstyLossStatistics {
        frame_sequence_number: Some(frame2_sequence_number),
        packet_timestamp: 0x01020305,
        size: frame2_size,
        max_video_packets_lost_per_frame: frame2_max_video_packets_lost_per_frame,
        packet_arrival_time: last_assembled_frame_time - time::Duration::seconds(1),
        history: [BurstyLossStatisticHistoryEntry::default(); 128],
        ..Default::default()
    };

    let mut bursty_loss_statistics = [BurstyLossStatistics::default(); 128];
    bursty_loss_statistics[usize::from(frame1_sequence_number & 127)] = frame1_stats;
    bursty_loss_statistics[usize::from(frame2_sequence_number & 127)] = frame2_stats;

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_bursty_loss_statistics(bursty_loss_statistics)
        .with_last_playout_rtp_timestamp(0x01020305);

    buffer.process_frame_stats(last_assembled_frame_time);

    // Check that both entries marked as processed.
    let bursty_loss_statistics = buffer.bursty_loss_statistics();
    assert_eq!(
        bursty_loss_statistics[usize::from(frame1_sequence_number & 127)].frame_sequence_number,
        None
    );
    assert_eq!(
        bursty_loss_statistics[usize::from(frame2_sequence_number & 127)].frame_sequence_number,
        None
    );

    // Check that frame 2 loss stats is cached, since it has the max loss ratio.
    let cached_bursty_loss_statistics = buffer.cached_bursty_loss_statistics();
    assert_eq!(
        BurstyLossStatistics {
            // The `array` is not cached.
            history: [BurstyLossStatisticHistoryEntry::default(); 128],
            ..frame2_stats
        },
        cached_bursty_loss_statistics
    );

    // Check that the video loss histogram are updated.
    let video_loss_histogram = buffer.video_loss_histogram();
    assert_eq!(
        video_loss_histogram[usize::from(frame1_size)][usize::from(frame1_max_video_packets_lost_per_frame)],
        1
    );
    assert_eq!(
        video_loss_histogram[usize::from(frame2_size)][usize::from(frame2_max_video_packets_lost_per_frame)],
        1
    );
}

#[rstest]
#[case::frame_size_is_zero(0, Some(0x82))]
#[case::entry_already_processed(4, None)]
fn process_frame_stats_skips_entries(#[case] frame_size: u16, #[case] frame_seq_num: Option<u16>) {
    process_frame_stats_skips_entries_impl(frame_size, frame_seq_num);

    // Clippy fires a large-stack-frame warning if the body is inlined directly; this is likely a false positive,
    // as no stack overflow has been observed in practice.
    fn process_frame_stats_skips_entries_impl(frame_size: u16, frame_seq_num: Option<u16>) {
        let last_assembled_frame_time = OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(10);

        let frame_stats = BurstyLossStatistics {
            frame_sequence_number: frame_seq_num,
            packet_timestamp: 100,
            size: frame_size,
            max_video_packets_lost_per_frame: 1,
            packet_arrival_time: last_assembled_frame_time - time::Duration::seconds(1),
            ..Default::default()
        };

        #[expect(clippy::as_conversions, reason = "value is < 128, which fits into usize")]
        let stats_entry_index = (frame_seq_num.unwrap_or(0) & 127) as usize;

        let mut bursty_loss_statistics = [BurstyLossStatistics::default(); 128];
        bursty_loss_statistics[stats_entry_index] = frame_stats;

        let mut buffer = VideoPacketBuffer::default()
            .with_is_decoding_order_present(true)
            .with_bursty_loss_statistics(bursty_loss_statistics)
            .with_last_playout_rtp_timestamp(0x01020304);

        buffer.process_frame_stats(last_assembled_frame_time);

        // Check that entry is skipped (stats entries, stats cache and loss histograms remain unchanged).
        assert_eq!(
            buffer.bursty_loss_statistics()[stats_entry_index].frame_sequence_number,
            frame_seq_num
        );
        assert_eq!(buffer.cached_bursty_loss_statistics(), BurstyLossStatistics::default());
        assert_eq!(buffer.video_loss_histogram(), [[0; 103]; 103]);
    }
}

#[test]
fn process_frame_stats_skips_entry_ahead_of_playout_rtp_timestamp() {
    let last_assembled_frame_time = OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(10);
    let frame_sequence_number = 0x82;

    let frame_stats = BurstyLossStatistics {
        frame_sequence_number: Some(frame_sequence_number),
        packet_timestamp: 1000,
        size: 4,
        max_video_packets_lost_per_frame: 1,
        packet_arrival_time: last_assembled_frame_time - time::Duration::seconds(1),
        ..Default::default()
    };

    #[expect(clippy::as_conversions, reason = "value is < 128, which fits into usize")]
    let stats_entry_index = (frame_sequence_number & 127) as usize;

    let mut bursty_loss_statistics = [BurstyLossStatistics::default(); 128];
    bursty_loss_statistics[stats_entry_index] = frame_stats;

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_bursty_loss_statistics(bursty_loss_statistics)
        .with_last_playout_rtp_timestamp(500);

    buffer.process_frame_stats(last_assembled_frame_time);

    // Check that entry is skipped (stats entries, stats cache and loss histograms remain unchanged).
    assert_eq!(
        buffer.bursty_loss_statistics()[stats_entry_index].frame_sequence_number,
        Some(frame_sequence_number)
    );
    assert_eq!(buffer.cached_bursty_loss_statistics(), BurstyLossStatistics::default());
    assert_eq!(buffer.video_loss_histogram(), [[0; 103]; 103]);
}

/// `schedule_future_frame` updates `last_playout_rtp_timestamp`, making
/// previously-ineligible loss stats entries eligible for processing.
#[test]
fn schedule_future_frame_updates_last_playout_rtp_timestamp_for_loss_stats() {
    let last_assembled_frame_time = OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(10);
    let frame_sequence_number: u16 = 0x82;
    let stats_packet_timestamp: u32 = 1000;

    let frame_stats = BurstyLossStatistics {
        frame_sequence_number: Some(frame_sequence_number),
        packet_timestamp: stats_packet_timestamp,
        size: 4,
        max_video_packets_lost_per_frame: 1,
        packet_arrival_time: last_assembled_frame_time - time::Duration::seconds(2),
        ..Default::default()
    };

    let stats_entry_index = usize::from(frame_sequence_number & 127);
    let mut bursty_loss_statistics = [BurstyLossStatistics::default(); 128];
    bursty_loss_statistics[stats_entry_index] = frame_stats;

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_bursty_loss_statistics(bursty_loss_statistics);

    // Entry is NOT eligible yet (last_playout_rtp_timestamp = 0 < packet_timestamp = 1000).
    buffer.process_frame_stats(last_assembled_frame_time);
    assert_eq!(
        buffer.bursty_loss_statistics()[stats_entry_index].frame_sequence_number,
        Some(frame_sequence_number),
        "entry should NOT be processed before schedule_future_frame"
    );

    // schedule_future_frame updates last_playout_rtp_timestamp to 1000.
    buffer.schedule_future_frame(0, stats_packet_timestamp, false, 0, last_assembled_frame_time);

    // Entry is now eligible.
    buffer.process_frame_stats(last_assembled_frame_time);
    assert_eq!(
        buffer.bursty_loss_statistics()[stats_entry_index].frame_sequence_number,
        None,
        "entry should be processed after schedule_future_frame updated last_playout_rtp_timestamp"
    );
}

#[test]
fn process_frame_stats_skips_entry_younger_than_min_eligible_frame_age() {
    let last_assembled_frame_time = OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(10);
    let frame_sequence_number = 0x82;

    let frame_stats = BurstyLossStatistics {
        frame_sequence_number: Some(frame_sequence_number),
        packet_timestamp: 100,
        size: 4,
        max_video_packets_lost_per_frame: 1,
        // `last_assembled_frame_time` - `packet_arrival_time` < `min_eligible_frame_age` which is 300 ms.
        packet_arrival_time: last_assembled_frame_time - time::Duration::milliseconds(100),
        ..Default::default()
    };

    #[expect(clippy::as_conversions, reason = "value is < 128, which fits into usize")]
    let stats_entry_index = (frame_sequence_number & 127) as usize;

    let mut bursty_loss_statistics = [BurstyLossStatistics::default(); 128];
    bursty_loss_statistics[stats_entry_index] = frame_stats;

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_bursty_loss_statistics(bursty_loss_statistics)
        .with_last_playout_rtp_timestamp(0x01020304);

    buffer.process_frame_stats(last_assembled_frame_time);

    // Check that entry is skipped (stats entries, stats cache and loss histograms remain unchanged).
    assert_eq!(
        buffer.bursty_loss_statistics()[stats_entry_index].frame_sequence_number,
        Some(frame_sequence_number)
    );
    assert_eq!(buffer.cached_bursty_loss_statistics(), BurstyLossStatistics::default());
    assert_eq!(buffer.video_loss_histogram(), [[0; 103]; 103]);
}

#[test]
fn assemble_frame_with_jump_in_sequence_numbers() {
    let mut buffer = VideoPacketBuffer::default()
        .with_prev_seq_number(0xFF8B)
        .with_is_decoding_order_present(true);

    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x1000,
        ssrc: 0xAABBCCDD,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([
            ParityPacket {
                sequence_number: 0xFF8C,
                packet_timestamp: 0x1000,
                is_start: true,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(&[
                    0x02, 0x01, 0xD9, 0xEE, 0xD1, 0x40, 0x02, 0x1E, 0xAA, 0xAA, 0xA0, 0xAA, 0x03, 0xB9, 0x88, 0x12,
                    0xB0, 0x89, 0x21, 0xD9, 0x99, 0x55, 0x55, 0x50, 0xCC, 0xCC, 0xE0, 0xFA, 0x94, 0xD4, 0x00, 0x00,
                    0x03, 0x00, 0x07, 0xF8, 0xCA, 0xAA, 0x00, 0x00, 0x03, 0x00, 0x18, 0xB0, 0xBF, 0x80, 0x00, 0x00,
                    0x03, 0x00, 0xFF, 0x87, 0x00, 0x00, 0x03, 0x00, 0x0A, 0x68, 0x00, 0x00, 0x03, 0x00, 0x00, 0x63,
                    0x40, 0x00, 0x00, 0x03, 0x00, 0x01, 0xDF, 0x00, 0x00, 0x03, 0x00, 0x07, 0xF8, 0x00, 0x00, 0x03,
                    0x00, 0x1B, 0x10, 0x00, 0x00, 0x03, 0x00, 0x46, 0x40, 0x00, 0x00, 0x03, 0x00, 0xD8, 0x80, 0x00,
                    0x00, 0x03, 0x01, 0xFE, 0x00, 0x00, 0x04, 0x64, 0x00, 0x00, 0x08, 0xC8, 0x00, 0x00, 0x0D, 0x88,
                    0x00, 0x00, 0x17, 0x50, 0x00, 0x00, 0x26, 0x60, 0x00, 0x00, 0x37, 0x60, 0x00, 0x00, 0x03, 0x00,
                    0x22,
                ]),
            },
            ParityPacket {
                sequence_number: 0xFF8F, // 0xFF8D and 0xFF8E are missed.
                packet_timestamp: 0x1000,
                is_start: false,
                is_end: true,
                end_of_frame: true,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(&[
                    0x02, 0x01, 0xD9, 0xEE, 0xD1, 0x40, 0x02, 0x1E, 0xAA, 0xAA, 0xA0, 0xAA, 0x03, 0xB9, 0x88, 0x12,
                    0xB0, 0x89, 0x21, 0xD9, 0x99, 0x55, 0x55, 0x50, 0xCC, 0xCC, 0xE0, 0xFA, 0x94, 0xD4, 0x00, 0x00,
                    0x03, 0x00, 0x07, 0xF8, 0xCA, 0xAA, 0x00, 0x00, 0x03, 0x00, 0x18, 0xB0, 0xBF, 0x80, 0x00, 0x00,
                    0x03, 0x00, 0xFF, 0x87, 0x00, 0x00, 0x03, 0x00, 0x0A, 0x68, 0x00, 0x00, 0x03, 0x00, 0x00, 0x63,
                    0x40, 0x00, 0x00, 0x03, 0x00, 0x01, 0xDF, 0x00, 0x00, 0x03, 0x00, 0x07, 0xF8, 0x00, 0x00, 0x03,
                    0x00, 0x1B, 0x10, 0x00, 0x00, 0x03, 0x00, 0x46, 0x40, 0x00, 0x00, 0x03, 0x00, 0xD8, 0x80, 0x00,
                    0x00, 0x03, 0x01, 0xFE, 0x00, 0x00, 0x04, 0x64, 0x00, 0x00, 0x08, 0xC8, 0x00, 0x00, 0x0D, 0x88,
                    0x00, 0x00, 0x17, 0x50, 0x00, 0x00, 0x26, 0x60, 0x00, 0x00, 0x37, 0x60, 0x00, 0x00, 0x03, 0x00,
                    0x22,
                ]),
            },
        ]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0,
        is_decoding_order_valid: false,
        is_frame_sequence_number_valid: false,
        frame_sequence_number: 0,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame);
    assert!(sample_buffer.is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::LossInMiddleOfFrame)
    );
}

#[test]
fn assemble_frame_with_empty_payload() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x1000,
        ssrc: 0xAABBCCDD,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0x0001,
            packet_timestamp: 0x1000,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
            num_times_received: 1,
            // Empty RTP payload triggers AsynchronousDecoderRequestedInCallback error.
            rtp_payload: Bytes::new(),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0,
        is_decoding_order_valid: false,
        is_frame_sequence_number_valid: false,
        frame_sequence_number: 0,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame);
    assert!(sample_buffer.is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::BadBuffer)
    );
}

#[test]
fn assemble_frame_with_junk_rtp_payload() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x1000,
        ssrc: 0xAABBCCDD,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0x0001,
            packet_timestamp: 0x1000,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[0x00, 0x00]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0,
        is_decoding_order_valid: false,
        is_frame_sequence_number_valid: false,
        frame_sequence_number: 0,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame);
    assert!(sample_buffer.is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::RTPProcessPacketFailed)
    );
}

#[test]
fn assemble_slice_without_prior_image_description() {
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0x343C);

    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0xCCE20,
        ssrc: 0xAE504A10,
        ltr_bits: 1,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: true,
        is_evicted: false,
        parity_list: IndexList::from_iter([
            ParityPacket {
                sequence_number: 0x343D,
                packet_timestamp: 0xCCE20,
                is_start: true,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_slice_without_prior_image_description/parity_payload_0.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0x343E,
                packet_timestamp: 0xCCE20,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_slice_without_prior_image_description/parity_payload_1.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0x343F,
                packet_timestamp: 0xCCE20,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_slice_without_prior_image_description/parity_payload_2.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0x3440,
                packet_timestamp: 0xCCE20,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(3)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_slice_without_prior_image_description/parity_payload_3.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0x3441,
                packet_timestamp: 0xCCE20,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_slice_without_prior_image_description/parity_payload_4.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0x3442,
                packet_timestamp: 0xCCE20,
                is_start: false,
                is_end: true,
                end_of_frame: true,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_slice_without_prior_image_description/parity_payload_5.bin"
                )),
            },
        ]),
        video_packets_expected: 6,
        media_count: 6,
        decoding_order: 0xA49,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0xA233,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame);
    assert!(sample_buffer.is_none());
    assert!(buffer.has_received_intra_frame().is_none());
    assert!(buffer.should_schedule_past_incomplete_frame());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::NeedImageDescription)
    );
    assert_eq!(buffer.frame_assemble_attempts(), 1);
}

#[test]
fn assemble_intra_frame() {
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([
            ParityPacket {
                sequence_number: 0xFF8B,
                packet_timestamp: 0x4F7E0,
                is_start: true,
                is_end: true,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF8C,
                packet_timestamp: 0x4F7E0,
                is_start: true,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_1.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF8D,
                packet_timestamp: 0x4F7E0,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_2.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF8E,
                packet_timestamp: 0x4F7E0,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_3.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF8F,
                packet_timestamp: 0x4F7E0,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_4.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF90,
                packet_timestamp: 0x4F7E0,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_5.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF91,
                packet_timestamp: 0x4F7E0,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_6.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF92,
                packet_timestamp: 0x4F7E0,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_7.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF93,
                packet_timestamp: 0x4F7E0,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_8.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF94,
                packet_timestamp: 0x4F7E0,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_9.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF95,
                packet_timestamp: 0x4F7E0,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_10.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF96,
                packet_timestamp: 0x4F7E0,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_11.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF97,
                packet_timestamp: 0x4F7E0,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_12.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF98,
                packet_timestamp: 0x4F7E0,
                is_start: false,
                is_end: true,
                end_of_frame: true,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_13.bin"
                )),
            },
        ]),
        video_packets_expected: 14,
        media_count: 14,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0x869C,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame).unwrap();

    let expected_sps = &[
        0x42, 0x01, 0x01, 0x04, 0x08, 0x00, 0x00, 0x03, 0x00, 0xbe, 0x08, 0x00, 0x00, 0x03, 0x00, 0x00, 0x99, 0x90,
        0x00, 0x3c, 0x04, 0x01, 0x10, 0xb1, 0x00, 0x87, 0x72, 0x29, 0x04, 0x57, 0x3f, 0x09, 0xe8, 0x5f, 0x50, 0xba,
        0xb1, 0xb5, 0x70, 0xfa, 0xba, 0x08, 0xd5, 0xd4, 0x13, 0xab, 0xaa, 0x0a, 0xd5, 0xd5, 0x41, 0x7a, 0xba, 0xaa,
        0x0c, 0xd5, 0xd5, 0x54, 0x1b, 0xab, 0xaa, 0xaa, 0x0e, 0xd5, 0xd5, 0x55, 0x41, 0xfa, 0xba, 0xaa, 0xaa, 0x04,
        0x35, 0x75, 0x55, 0x55, 0x29, 0xb8, 0x60, 0x68, 0x08, 0x04,
    ];
    assert_eq!(&sample_buffer.extract_payload(sample_buffer.sps).unwrap(), expected_sps);
    assert_eq!(
        &sample_buffer.extract_payload(sample_buffer.pps).unwrap(),
        &[0x44, 0x01, 0xc0, 0x72, 0xf0, 0x5b, 0x24]
    );
    assert!(sample_buffer.img_desc.is_empty());
    let actual_frame_payload_len: usize = sample_buffer.frame_payload.iter().map(|payload| payload.len()).sum();
    assert_eq!(actual_frame_payload_len, 0x3FF8);
    assert_eq!(sample_buffer.frame_payload_length, 0x3FF8);
    assert_eq!(sample_buffer.slice_data.length, 0x3F7C);
    assert_eq!(sample_buffer.slice_data.offset, 0x7C);

    assert!(!buffer.should_schedule_past_incomplete_frame());
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: 0xf00,
            height: 0x220
        })
    );

    let slice_cached_array = buffer.slices_cache_array();
    assert_eq!(slice_cached_array.len(), 1);
    assert_eq!(slice_cached_array[0], 0);
    assert_eq!(buffer.frame_width(), 0xf00);
    assert_eq!(buffer.frame_height(), 0x220);
    assert_eq!(buffer.last_assembled_sequence_number(), 0xFF98);
    assert_eq!(buffer.last_assembled_frame_sequence_number(), 0x869D);
    assert!(frame.is_intra_frame);
}

#[test]
fn assemble_frame_with_matching_slice_after_intra_frame() {
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_slices_cache_array(vec![0])
        .with_has_received_intra_frame(HasReceivedIntraFrame::Sps { width: 0, height: 0 })
        .with_prev_seq_number(0x5b00);

    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x70710a00,
        ssrc: 0xd8e00e9a,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0x5b01,
            packet_timestamp: 0x70710a00,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, 0xD9, 0xEE, 0xD1, 0x40, 0x02, 0x1E, 0xAA, 0xAA, 0xA0, 0xAA, 0x03, 0xB9, 0x88, 0x12, 0xB0,
                0x89, 0x21, 0xD9, 0x99, 0x55, 0x55, 0x50, 0xCC, 0xCC, 0xE0, 0xFA, 0x94, 0xD4, 0x00, 0x00, 0x03, 0x00,
                0x07, 0xF8, 0xCA, 0xAA, 0x00, 0x00, 0x03, 0x00, 0x18, 0xB0, 0xBF, 0x80, 0x00, 0x00, 0x03, 0x00, 0xFF,
                0x87, 0x00, 0x00, 0x03, 0x00, 0x0A, 0x68, 0x00, 0x00, 0x03, 0x00, 0x00, 0x63, 0x40, 0x00, 0x00, 0x03,
                0x00, 0x01, 0xDF, 0x00, 0x00, 0x03, 0x00, 0x07, 0xF8, 0x00, 0x00, 0x03, 0x00, 0x1B, 0x10, 0x00, 0x00,
                0x03, 0x00, 0x46, 0x40, 0x00, 0x00, 0x03, 0x00, 0xD8, 0x80, 0x00, 0x00, 0x03, 0x01, 0xFE, 0x00, 0x00,
                0x04, 0x64, 0x00, 0x00, 0x08, 0xC8, 0x00, 0x00, 0x0D, 0x88, 0x00, 0x00, 0x17, 0x50, 0x00, 0x00, 0x26,
                0x60, 0x00, 0x00, 0x37, 0x60, 0x00, 0x00, 0x03, 0x00, 0x22,
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0xeed9,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x6cd6,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame).unwrap();
    let actual_frame_payload_len: usize = sample_buffer.frame_payload.iter().map(|payload| payload.len()).sum();
    assert_eq!(actual_frame_payload_len, 0x83);
    assert_eq!(sample_buffer.frame_payload_length, 0x83);
    assert_eq!(sample_buffer.slice_data.length, 0x83);
    assert!(!sample_buffer.slice_data.is_empty());

    assert!(!buffer.should_schedule_past_incomplete_frame());
    assert!(buffer.has_received_intra_frame().is_some());
    assert!(buffer.last_frame_assembly_error().is_none());

    let slice_cached_array = buffer.slices_cache_array();
    assert_eq!(slice_cached_array.len(), 1);
    assert_eq!(slice_cached_array[0], 0);
    assert_eq!(buffer.last_assembled_sequence_number(), 0x5b01);
    assert_eq!(buffer.last_assembled_frame_sequence_number(), 0x6cd6);
}

#[test]
fn assemble_frame_with_not_matching_slice_after_intra_frame() {
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    // ===== Step 1: Assemble an intra frame to populate SPS/PPS caches =====
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();

    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );

    // ===== Step 2: Assemble a frame with slice segment address equal to zero =====
    // The 0xD1 byte has first_slice_segment_in_pic_flag = 1, which means segment_address = 0.
    let mut frame_zero = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x70710a00,
        ssrc: 0xd8e00e9a,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8C,
            packet_timestamp: 0x70710a00,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, 0xD9, 0xEE, 0xD1, 0x40, 0x02, 0x1E, 0xAA, 0xAA, 0xA0, 0xAA, 0x03, 0xB9, 0x88, 0x12, 0xB0,
                0x89, 0x21, 0xD9, 0x99, 0x55, 0x55, 0x50, 0xCC, 0xCC, 0xE0, 0xFA, 0x94, 0xD4, 0x00, 0x00, 0x03, 0x00,
                0x07, 0xF8, 0xCA, 0xAA, 0x00, 0x00, 0x03, 0x00, 0x18, 0xB0, 0xBF, 0x80, 0x00, 0x00, 0x03, 0x00, 0xFF,
                0x87, 0x00, 0x00, 0x03, 0x00, 0x0A, 0x68, 0x00, 0x00, 0x03, 0x00, 0x00, 0x63, 0x40, 0x00, 0x00, 0x03,
                0x00, 0x01, 0xDF, 0x00, 0x00, 0x03, 0x00, 0x07, 0xF8, 0x00, 0x00, 0x03, 0x00, 0x1B, 0x10, 0x00, 0x00,
                0x03, 0x00, 0x46, 0x40, 0x00, 0x00, 0x03, 0x00, 0xD8, 0x80, 0x00, 0x00, 0x03, 0x01, 0xFE, 0x00, 0x00,
                0x04, 0x64, 0x00, 0x00, 0x08, 0xC8, 0x00, 0x00, 0x0D, 0x88, 0x00, 0x00, 0x17, 0x50, 0x00, 0x00, 0x26,
                0x60, 0x00, 0x00, 0x37, 0x60, 0x00, 0x00, 0x03, 0x00, 0x22,
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AE,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869E,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame_zero).unwrap();
    assert_eq!(sample_buffer.slice_data.length, 0x83);
    assert!(!sample_buffer.slice_data.is_empty());

    assert!(!buffer.should_schedule_past_incomplete_frame());
    assert!(buffer.has_received_intra_frame().is_some());

    let slice_cached_array = buffer.slices_cache_array();
    assert_eq!(slice_cached_array.len(), 1);
    assert_eq!(slice_cached_array[0], 0);

    // ===== Step 3: Assemble a frame with slice segment address not equal to zero =====
    // We use an HEVC Aggregation Packet (AP, type=48) containing:
    //  1) A PPS NALU — parsed first at offset 0, so the slice at offset > 0
    //     does not trigger the TooManySlices guard.
    //  2) A slice NALU with first_slice_segment_in_pic_flag = 0 (the 0x51 byte),
    //     which causes the parser to read a non-zero segment_address from the
    //     populated SPS cache. The resulting slices cache won't match the cached [0].
    let mut frame_nonzero = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x70710b00,
        ssrc: 0xd8e00e9a,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([
            // Parity 1: PPS as a single-NAL unit.
            // Places the PPS NALU at offset 0 in the frame payload, so the subsequent
            // slice NALU lands at offset > 0 and avoids the TooManySlices guard.
            ParityPacket {
                sequence_number: 0xFF8D,
                packet_timestamp: 0x70710b00,
                is_start: true,
                is_end: true,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(3)),
                num_times_received: 1,
                // Single-NAL: [HEVC header type=PPS(34)][decoding order][PPS body]
                rtp_payload: Bytes::from_static(&[
                    0x44, 0x01, // HEVC header: nal_unit_type=34 (PPS), temporal_id=0
                    0xEE, 0xDA, // Decoding order
                    0xC0, 0x72, 0xF0, 0x5B, 0x24, // PPS body (same as intra frame)
                ]),
            },
            // Parity 2: FU start — first fragment of the slice NALU (type=1).
            // first_slice_segment_in_pic_flag = 0 (the 0x51 byte), so the parser reads
            // a non‑zero segment_address from the populated SPS cache.
            ParityPacket {
                sequence_number: 0xFF8E,
                packet_timestamp: 0x70710b00,
                is_start: true,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                // FU: [HEVC header type=FU(49)][frag header][decoding order][payload]
                rtp_payload: Bytes::from_static(&[
                    0x62, 0x01, // HEVC header: nal_unit_type=49 (FU), temporal_id=0
                    0x81, // FragmentationNalu: is_start=1, is_end=0, fragment_nalu=1
                    0xEE, 0xDA, // Decoding order
                    // First 64 bytes of slice data (first_slice_segment_in_pic_flag = 0)
                    0x51, 0x40, 0x02, 0x1E, 0xAA, 0xAA, 0xA0, 0xAA, 0x03, 0xB9, 0x88, 0x12, 0xB0, 0x89, 0x21, 0xD9,
                    0x99, 0x55, 0x55, 0x50, 0xCC, 0xCC, 0xE0, 0xFA, 0x94, 0xD4, 0x00, 0x00, 0x03, 0x00, 0x07, 0xF8,
                    0xCA, 0xAA, 0x00, 0x00, 0x03, 0x00, 0x18, 0xB0, 0xBF, 0x80, 0x00, 0x00, 0x03, 0x00, 0xFF, 0x87,
                    0x00, 0x00, 0x03, 0x00, 0x0A, 0x68, 0x00, 0x00, 0x03, 0x00, 0x00, 0x63, 0x40, 0x00, 0x00, 0x03,
                ]),
            },
            // Parity 3: FU end — last fragment of the slice NALU.
            ParityPacket {
                sequence_number: 0xFF8F,
                packet_timestamp: 0x70710b00,
                is_start: false,
                is_end: true,
                end_of_frame: true,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
                num_times_received: 1,
                // FU: [HEVC header type=FU(49)][frag header][decoding order][payload]
                rtp_payload: Bytes::from_static(&[
                    0x62, 0x01, // HEVC header: nal_unit_type=49 (FU), temporal_id=0
                    0x41, // FragmentationNalu: is_start=0, is_end=1, fragment_nalu=1
                    0xEE, 0xDA, // Decoding order
                    // Remaining 63 bytes of slice data
                    0x00, 0x01, 0xDF, 0x00, 0x00, 0x03, 0x00, 0x07, 0xF8, 0x00, 0x00, 0x03, 0x00, 0x1B, 0x10, 0x00,
                    0x00, 0x03, 0x00, 0x46, 0x40, 0x00, 0x00, 0x03, 0x00, 0xD8, 0x80, 0x00, 0x00, 0x03, 0x01, 0xFE,
                    0x00, 0x00, 0x04, 0x64, 0x00, 0x00, 0x08, 0xC8, 0x00, 0x00, 0x0D, 0x88, 0x00, 0x00, 0x17, 0x50,
                    0x00, 0x00, 0x26, 0x60, 0x00, 0x00, 0x37, 0x60, 0x00, 0x00, 0x03, 0x00, 0x22,
                ]),
            },
        ]),
        video_packets_expected: 3,
        media_count: 3,
        decoding_order: 0x58AF,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869F,
        prev_frame_sequence_number: 0x869E,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame_nonzero);
    assert!(sample_buffer.is_none());

    assert!(buffer.should_schedule_past_incomplete_frame());
    assert!(buffer.has_received_intra_frame().is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::SlicesDontMatchWithoutNewImageDescription)
    );

    let slice_cached_array = buffer.slices_cache_array();
    assert_eq!(slice_cached_array.len(), 1);
    assert_eq!(slice_cached_array[0], 0);
    assert_eq!(buffer.last_assembled_sequence_number(), 0xFF8C);
    assert_eq!(buffer.last_assembled_frame_sequence_number(), 0x869E);
}

#[test]
fn assemble_frame_with_no_parity_packets() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x1000,
        ssrc: 0xAABBCCDD,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::new(),
        video_packets_expected: 1,
        media_count: 0,
        decoding_order: 0,
        is_decoding_order_valid: false,
        is_frame_sequence_number_valid: false,
        frame_sequence_number: 0,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame);
    assert!(sample_buffer.is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::FrameDidNotEndWithEndOfFramePacket)
    );
}

#[test]
fn assemble_frame_with_no_end_of_frame() {
    let mut buffer = VideoPacketBuffer::default()
        .with_prev_seq_number(0xFF8B)
        .with_is_decoding_order_present(true);

    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x1000,
        ssrc: 0xAABBCCDD,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([
            ParityPacket {
                sequence_number: 0xFF8C,
                packet_timestamp: 0x1000,
                is_start: true,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(&[
                    0x02, 0x01, 0xD9, 0xEE, 0xD1, 0x40, 0x02, 0x1E, 0xAA, 0xAA, 0xA0, 0xAA, 0x03, 0xB9, 0x88, 0x12,
                    0xB0, 0x89, 0x21, 0xD9, 0x99, 0x55, 0x55, 0x50, 0xCC, 0xCC, 0xE0, 0xFA, 0x94, 0xD4, 0x00, 0x00,
                    0x03, 0x00, 0x07, 0xF8, 0xCA, 0xAA, 0x00, 0x00, 0x03, 0x00, 0x18, 0xB0, 0xBF, 0x80, 0x00, 0x00,
                    0x03, 0x00, 0xFF, 0x87, 0x00, 0x00, 0x03, 0x00, 0x0A, 0x68, 0x00, 0x00, 0x03, 0x00, 0x00, 0x63,
                    0x40, 0x00, 0x00, 0x03, 0x00, 0x01, 0xDF, 0x00, 0x00, 0x03, 0x00, 0x07, 0xF8, 0x00, 0x00, 0x03,
                    0x00, 0x1B, 0x10, 0x00, 0x00, 0x03, 0x00, 0x46, 0x40, 0x00, 0x00, 0x03, 0x00, 0xD8, 0x80, 0x00,
                    0x00, 0x03, 0x01, 0xFE, 0x00, 0x00, 0x04, 0x64, 0x00, 0x00, 0x08, 0xC8, 0x00, 0x00, 0x0D, 0x88,
                    0x00, 0x00, 0x17, 0x50, 0x00, 0x00, 0x26, 0x60, 0x00, 0x00, 0x37, 0x60, 0x00, 0x00, 0x03, 0x00,
                    0x22,
                ]),
            },
            ParityPacket {
                sequence_number: 0xFF8D,
                packet_timestamp: 0x1000,
                is_start: false,
                is_end: true,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(&[
                    0x02, 0x01, 0xD9, 0xEE, 0xD1, 0x40, 0x02, 0x1E, 0xAA, 0xAA, 0xA0, 0xAA, 0x03, 0xB9, 0x88, 0x12,
                    0xB0, 0x89, 0x21, 0xD9, 0x99, 0x55, 0x55, 0x50, 0xCC, 0xCC, 0xE0, 0xFA, 0x94, 0xD4, 0x00, 0x00,
                    0x03, 0x00, 0x07, 0xF8, 0xCA, 0xAA, 0x00, 0x00, 0x03, 0x00, 0x18, 0xB0, 0xBF, 0x80, 0x00, 0x00,
                    0x03, 0x00, 0xFF, 0x87, 0x00, 0x00, 0x03, 0x00, 0x0A, 0x68, 0x00, 0x00, 0x03, 0x00, 0x00, 0x63,
                    0x40, 0x00, 0x00, 0x03, 0x00, 0x01, 0xDF, 0x00, 0x00, 0x03, 0x00, 0x07, 0xF8, 0x00, 0x00, 0x03,
                    0x00, 0x1B, 0x10, 0x00, 0x00, 0x03, 0x00, 0x46, 0x40, 0x00, 0x00, 0x03, 0x00, 0xD8, 0x80, 0x00,
                    0x00, 0x03, 0x01, 0xFE, 0x00, 0x00, 0x04, 0x64, 0x00, 0x00, 0x08, 0xC8, 0x00, 0x00, 0x0D, 0x88,
                    0x00, 0x00, 0x17, 0x50, 0x00, 0x00, 0x26, 0x60, 0x00, 0x00, 0x37, 0x60, 0x00, 0x00, 0x03, 0x00,
                    0x22,
                ]),
            },
        ]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0,
        is_decoding_order_valid: false,
        is_frame_sequence_number_valid: false,
        frame_sequence_number: 0,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame);
    assert!(sample_buffer.is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::FrameDidNotEndWithEndOfFramePacket)
    );
}

#[test]
fn assemble_frame_with_missing_starting_frame() {
    let mut buffer = VideoPacketBuffer::default()
        .with_prev_seq_number(0xFF8A)
        .with_is_decoding_order_present(true);

    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x1000,
        ssrc: 0xAABBCCDD,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8C,
            packet_timestamp: 0x1000,
            is_start: false,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x62, 0x01, 0x41, 0xEE, 0xDA, 0x00, 0x01, 0xDF, 0x00, 0x00, 0x03, 0x00, 0x07, 0xF8, 0x00, 0x00, 0x03,
                0x00, 0x1B, 0x10, 0x00, 0x00, 0x03, 0x00, 0x46, 0x40, 0x00, 0x00, 0x03, 0x00, 0xD8, 0x80, 0x00, 0x00,
                0x03, 0x01, 0xFE, 0x00, 0x00, 0x04, 0x64, 0x00, 0x00, 0x08, 0xC8, 0x00, 0x00, 0x0D, 0x88, 0x00, 0x00,
                0x17, 0x50, 0x00, 0x00, 0x26, 0x60, 0x00, 0x00, 0x37, 0x60, 0x00, 0x00, 0x03, 0x00, 0x22,
            ]),
        }]),
        video_packets_expected: 3,
        media_count: 1,
        decoding_order: 0,
        is_decoding_order_valid: false,
        is_frame_sequence_number_valid: false,
        frame_sequence_number: 0,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame);
    assert!(sample_buffer.is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::LossInMiddleOfFrame)
    );
}

#[test]
fn assemble_frame_without_end_flag() {
    let mut buffer = VideoPacketBuffer::default().with_is_decoding_order_present(true);

    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x1000,
        ssrc: 0xAABBCCDD,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0x0001,
            packet_timestamp: 0x1000,
            is_start: true,
            is_end: false,
            end_of_frame: false,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
            num_times_received: 1,
            // FU-start packet: HEVC header (type=49/FU, temporal_id=0),
            // fragmentation header (is_start=1, is_end=0, nalu_type=1),
            // decoding order, and a small payload.
            // Since is_end is never set, frame assemble fails with FrameDidNotEndWithEndOfFramePacket.
            rtp_payload: Bytes::from_static(&[
                0x62, 0x01, // HEVC header: nal_unit_type=49 (FU), temporal_id=0
                0x81, // FragmentationNalu: is_start=1, is_end=0, fragment_nalu=1
                0x00, 0x01, // Decoding order
                0xD1, 0x40, 0x02, 0x1E, // Payload fragment
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0,
        is_decoding_order_valid: false,
        is_frame_sequence_number_valid: false,
        frame_sequence_number: 0,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame);
    assert!(sample_buffer.is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::FrameDidNotEndWithEndOfFramePacket)
    );
}

#[test]
fn assemble_frame_with_first_slice_segment_not_equal_zero() {
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    // ===== Step 1: Assemble an intra frame to populate SPS/PPS caches =====
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );

    // ===== Step 2: Assemble a frame with slice segment address not equal to zero =====
    // The slice NALU is at offset 0 in the frame payload (no PPS before it).
    // first_slice_segment_in_pic_flag = 0 → non-zero segment_address.
    // Since offset == 0 && segment_address != 0, TooManySlices is returned.
    //
    // Slice body bit layout (using SPS cache from step 1):
    //   bit 0:     first_slice_segment_in_pic_flag = 0
    //   bit 1:     pps_id = 0 (exp-golomb: 1)
    //   bits 2-12: segment_address = 1 (11 bits from SPS: pic_size_ctbs_y=2040)
    //   bits 13-15: slice_type = I (exp-golomb for 2: 011)
    //   → bytes: 0x40, 0x0B
    let mut frame_nonzero = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x70710b00,
        ssrc: 0xd8e00e9a,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([
            // Parity 1: FU start — first fragment of the slice NALU (type=1).
            ParityPacket {
                sequence_number: 0xFF8C,
                packet_timestamp: 0x70710b00,
                is_start: true,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(&[
                    0x62, 0x01, // HEVC header: nal_unit_type=49 (FU), temporal_id=0
                    0x81, // FragmentationNalu: is_start=1, is_end=0, fragment_nalu=1
                    0xEE, 0xDA, // Decoding order
                    // Slice data: first_slice_segment_in_pic_flag=0, pps_id=0,
                    // segment_address=1 (11 bits), slice_type=I (exp-golomb 2)
                    0x40, 0x0B,
                ]),
            },
            // Parity 2: FU end — last fragment of the slice NALU.
            ParityPacket {
                sequence_number: 0xFF8D,
                packet_timestamp: 0x70710b00,
                is_start: false,
                is_end: true,
                end_of_frame: true,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(&[
                    0x62, 0x01, // HEVC header: nal_unit_type=49 (FU), temporal_id=0
                    0x41, // FragmentationNalu: is_start=0, is_end=1, fragment_nalu=1
                    0xEE, 0xDA, // Decoding order
                    // Padding byte (remaining slice body data)
                    0x00,
                ]),
            },
        ]),
        video_packets_expected: 2,
        media_count: 2,
        decoding_order: 0x58AE,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869E,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame_nonzero);
    assert!(sample_buffer.is_none());

    assert!(buffer.should_schedule_past_incomplete_frame());
    // TooManySlices does not clear the intra frame flag or slices cache.
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::NonZeroMacroblockOnFirstSlice)
    );

    let slice_cached_array = buffer.slices_cache_array();
    assert!(slice_cached_array.is_empty());
    assert_eq!(buffer.last_assembled_sequence_number(), 0xFF8B);
    assert_eq!(buffer.last_assembled_frame_sequence_number(), 0x869D);
}

#[test]
fn assemble_frame_with_too_many_slices() {
    // Exercise the `i_slices >= MAX_SLICES` (MAX_SLICES = 8) guard in parse_complete_packet.
    //
    // Each parity packet is a single-NAL HEVC packet (type 1 = TRAIL_R) carrying
    // a minimal slice header:
    //   - first_slice_segment_in_pic_flag = 1   → segment_address = 0
    //   - pps_id = 0  (exp-golomb '1')
    //   - slice_type = 2 = I  (exp-golomb '011')
    //   → body byte = 0b1101_1000 = 0xD8
    //
    // After the GobFinalizer emits 9 AVCC-framed NALUs (each 7 bytes: 4-byte length
    // prefix + 2-byte HEVC header + 1-byte slice body), the parse loop successfully
    // pushes 8 slices into `slices_cache`, and on the 9th slice
    // `slices_cache.len() = 8 >= MAX_SLICES` triggers TooManySlices.

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xA000);

    // RTP payload per single-NAL packet:
    //   [0x02, 0x01]  — HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
    //   [0x00, 0x01]  — DecodingOrder: 1
    //   [0xD8]        — Slice body (see bit layout above)
    const SINGLE_NAL_SLICE: &[u8] = &[0x02, 0x01, 0x00, 0x01, 0xD8, 0x00];

    let parity_packets: Vec<ParityPacket> = (0u16..9)
        .map(|i| ParityPacket {
            sequence_number: 0xA001 + i,
            packet_timestamp: 0x50000,
            is_start: true,
            is_end: true,
            end_of_frame: i == 8,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(SINGLE_NAL_SLICE),
        })
        .collect();

    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50000,
        ssrc: 0xAABBCCDD,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter(parity_packets),
        video_packets_expected: 9,
        media_count: 9,
        decoding_order: 0x0001,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x1000,
        prev_frame_sequence_number: 0x0FFF,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame);
    assert!(sample_buffer.is_none());

    assert!(buffer.should_schedule_past_incomplete_frame());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::TooManySlices)
    );
    // TooManySlices does not update last_assembled_sequence_number.
    assert_eq!(buffer.last_assembled_sequence_number(), 0);
    assert_eq!(buffer.last_assembled_frame_sequence_number(), 0);
}

#[test]
fn assemble_img_desc_intra_frame() {
    // Exercise the IMGDESC path in parse_complete_packet.
    //
    // The IMGDESC NALU must start with the magic bytes [0xA3, 0xC0, 0xE6, 0x92]
    // and be at least 92 bytes long. Width is read as u16 BE at offset 36,
    // height at offset 38.
    //
    // To deliver arbitrary NALU bytes verbatim into the AVCC frame, we use an
    // Aggregation Packet (AP, HEVC NAL type 48). The AP wire format carries
    // raw NALU data that is copied into the AVCC output without modification.
    //
    // RTP payload layout:
    //   [0x60, 0x01]  — HevcHeader: nal_unit_type=48 (AP), temporal_id=0
    //   [0x00, 0x01]  — DecodingOrder: 1
    //   [0x00, 0x5C]  — AP NALU size prefix: 92 bytes
    //   [92 bytes]    — IMGDESC NALU body

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xB000);

    // Build the 92-byte IMGDESC NALU body.
    let width: u16 = 1920;
    let height: u16 = 1080;
    let mut imgdesc_nalu = [0u8; 92];
    imgdesc_nalu[..IMG_DESC_MAGIC_START.len()].copy_from_slice(&IMG_DESC_MAGIC_START);
    // Width at byte offset 36 (u16 BE).
    imgdesc_nalu[36..38].copy_from_slice(&width.to_be_bytes());
    // Height at byte offset 38 (u16 BE).
    imgdesc_nalu[38..40].copy_from_slice(&height.to_be_bytes());

    // Assemble the RTP payload: HevcHeader(AP) + DecodingOrder + AP(NALU size + NALU body).
    let mut rtp_payload = vec![
        0x60, 0x01, // HevcHeader: type=48 (AP), temporal_id=0
        0x00, 0x01, //  DecodingOrder: 1
    ];
    let imgdesc_len: u16 = imgdesc_nalu.len().try_into().unwrap();
    rtp_payload.extend_from_slice(&imgdesc_len.to_be_bytes());
    rtp_payload.extend_from_slice(&imgdesc_nalu);

    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x60000,
        ssrc: 0xDDCCBBAA,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xB001,
            packet_timestamp: 0x60000,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
            num_times_received: 1,
            rtp_payload: Bytes::from(rtp_payload),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x0001,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x2000,
        prev_frame_sequence_number: 0x1FFF,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame).unwrap();

    assert_eq!(sample_buffer.img_desc.length, imgdesc_nalu.len());
    assert!(
        sample_buffer
            .extract_payload(sample_buffer.img_desc)
            .unwrap()
            .starts_with(&IMG_DESC_MAGIC_START)
    );

    // No SPS/PPS in this frame.
    assert!(sample_buffer.sps.is_empty());
    assert!(sample_buffer.pps.is_empty());

    // No slices in this frame.
    assert!(sample_buffer.slice_data.is_empty());

    assert_eq!(buffer.has_received_intra_frame(), Some(HasReceivedIntraFrame::ImgDesc));
    assert_eq!(buffer.frame_width(), u32::from(width));
    assert_eq!(buffer.frame_height(), u32::from(height));
    assert!(frame.is_intra_frame);

    // Successful assemble updates sequence tracking.
    assert_eq!(buffer.last_assembled_sequence_number(), 0xB001);
    assert_eq!(buffer.last_assembled_frame_sequence_number(), 0x2000);
}

#[test]
fn assemble_frame_with_loss_of_refresh_frame() {
    // Simulate a situation where the first parity packet carrying SPS/PPS (refresh data) was
    // lost, but a subsequent parity packet with slice data is still present.
    //
    // Step 1: Assemble an intra frame to populate SPS/PPS caches
    //         (otherwise parse_complete_packet returns NeedImageDescription).
    // Step 2: Assemble a frame that:
    //         - Has a sequence gap (first parity packet's seq is >1 ahead of prev_seq_number),
    //           which sets `this_frame_experienced_packet_loss = true`.
    //         - Contains only a P-slice (not I), so `received_intra_frame = false`.
    //         - Has `ltr_bits = 0`, so it is NOT a refresh frame.
    //         → triggers `PrecedingLossButNotRefreshFrame`.

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    // ===== Step 1: Assemble intra frame (SPS/PPS) =====
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );

    // ===== Step 2: Assemble a frame with a missing first parity packet =====
    //
    // The "lost" parity packets would have been at sequences 0xFF8C and 0xFF8D
    // (carrying SPS/PPS refresh data). We only have sequence 0xFF8E (the slice data
    // packet), creating a gap of 3 from prev_seq_number (0xFF8B). The internal
    // formula computes missed_count = seq - prev - 1 = 2, which is > 1, triggering
    // `this_frame_experienced_packet_loss`.
    //
    // RTP payload: single-NAL HEVC packet (type 1 = TRAIL_R) with a P-slice header:
    //   [0x02, 0x01]  — HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
    //   [0x00, 0x02]  — DecodingOrder: 2
    //   [0xD0]        — Slice body: first_slice_segment_in_pic_flag=1,
    //                   pps_id=0 (exp-golomb: 1), slice_type=P=1 (exp-golomb: 010)
    //                   → bits: 1 1 010 000 = 0xD0
    //   [0x00]        — Padding
    //
    // P-slices are collapsed to B by the Apple mapping in HevcSliceReader,
    // so `received_intra_frame` stays false (slice_type != I).
    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50000,
        ssrc: 0x19217A32,
        ltr_bits: 0, // NOT a refresh frame
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            // Sequence 0xFF8E — gap from prev (0xFF8B), the "lost" 0xFF8C/0xFF8D had SPS/PPS.
            sequence_number: 0xFF8E,
            packet_timestamp: 0x50000,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x02, // DecodingOrder: 2
                0xD0, // Slice body: P-slice (see bit layout above)
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AE,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869E,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame);
    assert!(sample_buffer.is_none());

    assert!(buffer.should_schedule_past_incomplete_frame());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::PrecedingLossButNotRefreshFrame)
    );
}

#[test]
fn assemble_ltrp_frame() {
    // Exercise the LTRP (Long-Term Reference Picture) path.
    //
    // When `ltr_bits & 2 != 0`, the frame is marked as `is_ltrp_frame = true` and
    // treated as a refresh frame for loss-recovery purposes.
    //
    // Step 1: Assemble an intra frame to populate SPS/PPS caches.
    // Step 2: Assemble a frame with `ltr_bits = 2` and a P-slice, with no packet loss.
    //         Assert: sample buffer returned, `is_ltrp_frame == true`, slice data present.

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    // ===== Step 1: Assemble intra frame (SPS/PPS) =====
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );

    // ===== Step 2: Assemble an LTRP frame with ltr_bits = 2 =====
    //
    // Sequence number 0xFF8C is contiguous with prev (0xFF8B), so NO packet loss.
    //
    // RTP payload: single-NAL HEVC packet (type 1 = TRAIL_R) with a P-slice header:
    //   [0x02, 0x01]  — HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
    //   [0x00, 0x02]  — DecodingOrder: 2
    //   [0xD0]        — Slice body: first_slice_segment_in_pic_flag=1,
    //                   pps_id=0 (exp-golomb: 1), slice_type=P=1 (exp-golomb: 010)
    //   [0x00]        — Padding (NALU body must be ≥ 4 bytes without decoding order)

    let mut ltrp_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50000,
        ssrc: 0x19217A32,
        ltr_bits: 2,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8C,
            packet_timestamp: 0x50000,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x02, // DecodingOrder: 2
                0xD0, // Slice body: P-slice (see bit layout above)
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AE,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869E,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut ltrp_frame).unwrap();

    // The frame should be marked as LTRP.
    assert!(ltrp_frame.is_ltrp_frame);
    // It is NOT an intra frame (no SPS/PPS in this frame).
    assert!(!ltrp_frame.is_intra_frame);

    // The sample buffer should contain slice data.
    assert!(!sample_buffer.slice_data.is_empty());
    // No new SPS/PPS in this frame.
    assert!(sample_buffer.sps.is_empty());
    assert!(sample_buffer.pps.is_empty());
    assert!(sample_buffer.img_desc.is_empty());

    // Sequence tracking updated.
    assert_eq!(buffer.last_assembled_sequence_number(), 0xFF8C);
    assert_eq!(buffer.last_assembled_frame_sequence_number(), 0x869E);
}

#[test]
fn assemble_frame_wait_for_refresh_frame_but_not_receive_it() {
    // Exercise the `NeededRefreshFrameButThisIsNotOne` error path (line 1326).
    //
    // Conditions:
    //   - `self.should_schedule_past_incomplete_frame == true`
    //   - `!frame.is_evicted`
    //   - `ltr_bits & 2 == 0` AND `received_intra_frame == false`
    //
    // Step 1: Assemble an intra frame (SPS/PPS) so the buffer has image description.
    // Step 2: Assemble a frame that experiences packet loss with no refresh data.
    //         This fails with PrecedingLossButNotRefreshFrame and sets
    //         `should_schedule_past_incomplete_frame = true`.
    // Step 3: Assemble a normal P-slice frame (ltr_bits=0, not intra, not evicted).
    //         → triggers NeededRefreshFrameButThisIsNotOne.

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    // ===== Step 1: Assemble intra frame (SPS/PPS) =====
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );
    assert!(!buffer.should_schedule_past_incomplete_frame());

    // ===== Step 2: Assemble a frame with packet loss (gap in seq numbers) =====
    //
    // Sequence 0xFF8E is 3 ahead of prev (0xFF8B), creating a gap.
    // ltr_bits=0, P-slice → not a refresh frame → PrecedingLossButNotRefreshFrame.
    // This sets should_schedule_past_incomplete_frame = true.
    let mut lossy_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50000,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8E,
            packet_timestamp: 0x50000,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x02, // DecodingOrder: 2
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AE,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869E,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let result = buffer.assemble_frame(&mut lossy_frame);
    assert!(result.is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::PrecedingLossButNotRefreshFrame)
    );
    assert!(buffer.should_schedule_past_incomplete_frame());

    // ===== Step 3: Assemble a normal P-slice frame (no refresh, not evicted) =====
    //
    // Sequence 0xFF8F is contiguous with prev (0xFF8E), so no additional packet loss.
    // ltr_bits=0, P-slice, is_evicted=false → NeededRefreshFrameButThisIsNotOne.
    let mut normal_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50100,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8F,
            packet_timestamp: 0x50100,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x03, // DecodingOrder: 3
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AF,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869F,
        prev_frame_sequence_number: 0x869E,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let result = buffer.assemble_frame(&mut normal_frame);
    assert!(result.is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::NeededRefreshFrameButThisIsNotOne)
    );
}

#[test]
fn assemble_frame_after_enabling_should_schedule_past_incomplete_frame() {
    // When `should_schedule_past_incomplete_frame == true` and a refresh frame
    // arrives (`ltr_bits & 2 != 0`), the buffer accepts it, clears the
    // incomplete-frame tracking state, and returns the sample buffer.
    //
    // Step 1: Assemble an intra frame (SPS/PPS) so the buffer has image description.
    // Step 2: Assemble a frame with packet loss and no refresh data.
    //         → PrecedingLossButNotRefreshFrame, sets should_schedule_past_incomplete_frame.
    // Step 3: Assemble an LTRP refresh frame (ltr_bits=2) with a P-slice.
    //         → succeeds, clears should_schedule_past_incomplete_frame.

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    // ===== Step 1: Assemble intra frame (SPS/PPS) =====
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );
    assert!(!buffer.should_schedule_past_incomplete_frame());

    // ===== Step 2: P-slice with packet loss → PrecedingLossButNotRefreshFrame =====
    //
    // Sequence 0xFF8E is 3 ahead of prev (0xFF8B), creating a gap.
    // ltr_bits=0, P-slice → not a refresh frame → PrecedingLossButNotRefreshFrame.
    // This sets should_schedule_past_incomplete_frame = true.
    let mut lossy_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50000,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8E,
            packet_timestamp: 0x50000,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x02, // DecodingOrder: 2
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AE,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869E,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let result = buffer.assemble_frame(&mut lossy_frame);
    assert!(result.is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::PrecedingLossButNotRefreshFrame)
    );
    assert!(buffer.should_schedule_past_incomplete_frame());

    // ===== Step 3: LTRP refresh frame (ltr_bits=2) → succeeds =====
    //
    // Sequence 0xFF8F is contiguous with prev (0xFF8E), so no additional packet loss.
    // ltr_bits=2 → refresh frame. The buffer accepts it and clears the flag.
    let mut refresh_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50100,
        ssrc: 0x19217A32,
        ltr_bits: 2,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8F,
            packet_timestamp: 0x50100,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x03, // DecodingOrder: 3
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AF,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869F,
        prev_frame_sequence_number: 0x869E,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut refresh_frame).unwrap();

    // The frame is marked as LTRP refresh.
    assert!(refresh_frame.is_ltrp_frame);
    assert!(!refresh_frame.is_intra_frame);

    // The sample buffer contains slice data.
    assert!(!sample_buffer.slice_data.is_empty());
    assert!(sample_buffer.sps.is_empty());
    assert!(sample_buffer.pps.is_empty());

    // The incomplete-frame tracking is cleared.
    assert!(!buffer.should_schedule_past_incomplete_frame());

    // Sequence tracking updated.
    assert_eq!(buffer.last_assembled_sequence_number(), 0xFF8F);
    assert_eq!(buffer.last_assembled_frame_sequence_number(), 0x869F);
}

#[test]
fn assemble_late_junk_frame() {
    // Exercise the late-frame discard path (line 1330-1332).
    //
    // Conditions to reach this path:
    //   - `self.should_schedule_past_incomplete_frame == true`
    //   - `frame.is_evicted == true`
    //   - `this_frame_experienced_packet_loss == true` (sequence gap)
    //   - `ltr_bits & 2 == 0` AND `received_intra_frame == false`
    //
    // Step 1: Assemble an intra frame (SPS/PPS) so the buffer has image description.
    // Step 2: Assemble a P-slice with packet loss → PrecedingLossButNotRefreshFrame,
    //         sets should_schedule_past_incomplete_frame = true.
    // Step 3: Assemble a late evicted P-slice frame with a sequence gap,
    //         ltr_bits=0, not intra → PrecedingLossButNotRefreshFrame (late discard).

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    // ===== Step 1: Assemble intra frame (SPS/PPS) =====
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );

    // ===== Step 2: P-slice with packet loss → sets should_schedule_past_incomplete_frame =====
    //
    // Sequence 0xFF8E is 3 ahead of prev (0xFF8B), creating a gap.
    let mut lossy_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50000,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8E,
            packet_timestamp: 0x50000,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x02, // DecodingOrder: 2
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AE,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869E,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let result = buffer.assemble_frame(&mut lossy_frame);
    assert!(result.is_none());
    assert!(buffer.should_schedule_past_incomplete_frame());

    // ===== Step 3: Late evicted junk frame with packet loss =====
    //
    // Sequence 0xFF91 is 3 ahead of prev (0xFF8E), creating another gap.
    // is_evicted=true → passes the `!frame.is_evicted` guard at line 1316.
    // ltr_bits=0, P-slice, packet loss → PrecedingLossButNotRefreshFrame (late discard).
    let mut late_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50200,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(3)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: true,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF91,
            packet_timestamp: 0x50200,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(3)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x04, // DecodingOrder: 4
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58B0,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x86A0,
        prev_frame_sequence_number: 0x869F,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let result = buffer.assemble_frame(&mut late_frame);
    assert!(result.is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::PrecedingLossButNotRefreshFrame)
    );
}

#[test]
fn assemble_late_refresh_frame() {
    // When `should_schedule_past_incomplete_frame == true`, `frame.is_evicted == true`,
    // and the frame is a refresh (`ltr_bits & 2 != 0`), the buffer accepts it,
    // clears the tracking state, and returns the sample buffer.
    //
    // Step 1: Assemble an intra frame (SPS/PPS) so the buffer has image description.
    // Step 2: Assemble a P-slice with packet loss → PrecedingLossButNotRefreshFrame,
    //         sets should_schedule_past_incomplete_frame = true.
    // Step 3: Assemble a late evicted LTRP refresh frame (ltr_bits=2, is_evicted=true)
    //         with contiguous sequence → succeeds.

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    // ===== Step 1: Assemble intra frame (SPS/PPS) =====
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );

    // ===== Step 2: P-slice with packet loss → sets should_schedule_past_incomplete_frame =====
    //
    // Sequence 0xFF8E is 3 ahead of prev (0xFF8B), creating a gap.
    let mut lossy_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50000,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8E,
            packet_timestamp: 0x50000,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x02, // DecodingOrder: 2
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AE,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869E,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let result = buffer.assemble_frame(&mut lossy_frame);
    assert!(result.is_none());
    assert!(buffer.should_schedule_past_incomplete_frame());

    // ===== Step 3: Late evicted LTRP refresh frame → succeeds =====
    //
    // Sequence 0xFF8F is contiguous with prev (0xFF8E), so no packet loss.
    // is_evicted=true, ltr_bits=2 → refresh frame on the late-frame path.
    let mut late_refresh = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50200,
        ssrc: 0x19217A32,
        ltr_bits: 2,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(3)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: true,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8F,
            packet_timestamp: 0x50200,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(3)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x03, // DecodingOrder: 3
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AF,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869F,
        prev_frame_sequence_number: 0x869E,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut late_refresh).unwrap();

    // The frame is marked as LTRP refresh.
    assert!(late_refresh.is_ltrp_frame);
    assert!(!late_refresh.is_intra_frame);

    // Sample buffer contains slice data.
    assert!(!sample_buffer.slice_data.is_empty());

    // The incomplete-frame tracking is cleared.
    assert!(!buffer.should_schedule_past_incomplete_frame());

    // Sequence tracking updated.
    assert_eq!(buffer.last_assembled_sequence_number(), 0xFF8F);
    assert_eq!(buffer.last_assembled_frame_sequence_number(), 0x869F);
}

#[test]
fn assemble_late_not_refresh_frame_but_decoder_out_of_sync() {
    // When `should_schedule_past_incomplete_frame == true`, `frame.is_evicted == true`,
    // the frame is a refresh (`ltr_bits & 2 == 0`), and `is_decoder_out_of_sync == true`,
    //  results in `DecoderRequested` error.
    //
    // Step 1: Assemble an intra frame (SPS/PPS) so the buffer has image description.
    // Step 2: Assemble a P-slice with packet loss → PrecedingLossButNotRefreshFrame,
    //         sets should_schedule_past_incomplete_frame = true.
    // Step 3: Assemble a late evicted LTRP refresh frame (ltr_bits=0, is_evicted=true)
    //         with `is_decoder_out_of_sync == true` → `DecoderRequested` error.

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A)
        .with_is_decoder_out_of_sync(true);

    // ===== Step 1: Assemble intra frame (SPS/PPS) =====
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );

    // ===== Step 2: P-slice with packet loss → sets should_schedule_past_incomplete_frame =====
    //
    // Sequence 0xFF8E is 3 ahead of prev (0xFF8B), creating a gap.
    let mut lossy_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50000,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8E,
            packet_timestamp: 0x50000,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x02, // DecodingOrder: 2
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AE,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869E,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let result = buffer.assemble_frame(&mut lossy_frame);
    assert!(result.is_none());
    assert!(buffer.should_schedule_past_incomplete_frame());

    // ===== Step 3: Late evicted LTRP refresh frame → succeeds =====
    //
    // Sequence 0xFF8F is contiguous with prev (0xFF8E), so no packet loss.
    // is_evicted=true, ltr_bits=0, `is_decoder_out_of_sync = true` → `DecoderRequested` error.
    let mut late_refresh = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50200,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(3)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: true,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8F,
            packet_timestamp: 0x50200,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(3)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x03, // DecodingOrder: 3
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AF,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869F,
        prev_frame_sequence_number: 0x869E,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut late_refresh);
    // SampleBuffer is not present.
    assert!(sample_buffer.is_none());
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::DecoderRequested)
    );

    // The frame is not marked as LTRP refresh or intra frame.
    assert!(!late_refresh.is_ltrp_frame);
    assert!(!late_refresh.is_intra_frame);

    // The incomplete-frame tracking is still present.
    assert!(buffer.should_schedule_past_incomplete_frame());

    // Sequence tracking is not updated.
    assert_eq!(buffer.last_assembled_sequence_number(), 0xFF8B);
    assert_eq!(buffer.last_assembled_frame_sequence_number(), 0x869D);
}

#[test]
fn assemble_frame_with_several_nalu() {
    // Assemble a frame containing two FU (Fragmentation Unit) slice NALUs,
    // each split across two parity packets (start + end).
    //
    // FU RTP payload layout per packet:
    //   [0x62, 0x01]  — HevcHeader: nal_unit_type=49 (FU), temporal_id=0
    //   [FU header]   — 1 byte: is_start|is_end|fragment_nalu(TRAIL_R=1)
    //   [0x00, 0xNN]  — DecodingOrder
    //   [payload]     — Fragment body
    //
    // FU header values:
    //   Start: 0x81 (is_start=1, is_end=0, type=1)
    //   End:   0x41 (is_start=0, is_end=1, type=1)
    //
    // Parity packets (4 total, 2 per FU NALU):
    //   seq 0xFF8C: FU NALU 1 start — slice header (first_slice_segment_in_pic_flag=1, P-slice)
    //   seq 0xFF8D: FU NALU 1 end   — continuation payload
    //   seq 0xFF8E: FU NALU 2 start — slice header (first_slice_segment_in_pic_flag=1, P-slice)
    //   seq 0xFF8F: FU NALU 2 end   — continuation payload, end_of_frame=true

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    // ===== Step 1: Assemble intra frame (SPS/PPS) =====
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );

    // ===== Step 2: Assemble frame with two FU slice NALUs =====
    let mut frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50000,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([
            // FU NALU 1: start fragment
            ParityPacket {
                sequence_number: 0xFF8C,
                packet_timestamp: 0x50000,
                is_start: true,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(&[
                    0x62, 0x01, // HevcHeader: nal_unit_type=49 (FU), temporal_id=0
                    0x81, // FU header: is_start=1, is_end=0, fragment_nalu=1 (TRAIL_R)
                    0x00, 0x01, // DecodingOrder: 1
                    0xD0, 0x00, // Slice body: first_slice_segment_in_pic_flag=1, P-slice + padding
                ]),
            },
            // FU NALU 1: end fragment
            ParityPacket {
                sequence_number: 0xFF8D,
                packet_timestamp: 0x50000,
                is_start: false,
                is_end: true,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(&[
                    0x62, 0x01, // HevcHeader: nal_unit_type=49 (FU), temporal_id=0
                    0x41, // FU header: is_start=0, is_end=1, fragment_nalu=1 (TRAIL_R)
                    0x00, 0x02, // DecodingOrder: 2
                    0x00, 0x00, // Continuation payload
                ]),
            },
            // FU NALU 2: start fragment
            ParityPacket {
                sequence_number: 0xFF8E,
                packet_timestamp: 0x50000,
                is_start: true,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(&[
                    0x62, 0x01, // HevcHeader: nal_unit_type=49 (FU), temporal_id=0
                    0x81, // FU header: is_start=1, is_end=0, fragment_nalu=1 (TRAIL_R)
                    0x00, 0x03, // DecodingOrder: 3
                    0xD0, 0x00, // Slice body: first_slice_segment_in_pic_flag=1, P-slice + padding
                ]),
            },
            // FU NALU 2: end fragment
            ParityPacket {
                sequence_number: 0xFF8F,
                packet_timestamp: 0x50000,
                is_start: false,
                is_end: true,
                end_of_frame: true,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(&[
                    0x62, 0x01, // HevcHeader: nal_unit_type=49 (FU), temporal_id=0
                    0x41, // FU header: is_start=0, is_end=1, fragment_nalu=1 (TRAIL_R)
                    0x00, 0x04, // DecodingOrder: 4
                    0x00, 0x00, // Continuation payload
                ]),
            },
        ]),
        video_packets_expected: 4,
        media_count: 4,
        decoding_order: 0x58AE,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869E,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let sample_buffer = buffer.assemble_frame(&mut frame).unwrap();

    // The frame contains slice data from both FU NALUs.
    // Each FU NALU produces: 4-byte AVCC length prefix + 2-byte reconstructed header
    // + 2 bytes (start payload) + 2 bytes (end payload) = 10 bytes.
    // Two slice NALUs → 20 bytes total.
    assert_eq!(sample_buffer.slice_data.length, 20);
    // No SPS/PPS/IMGDESC in this frame.
    assert!(sample_buffer.sps.is_empty());
    assert!(sample_buffer.pps.is_empty());
    assert!(sample_buffer.img_desc.is_empty());

    // Not an intra or LTRP frame.
    assert!(!frame.is_intra_frame);
    assert!(!frame.is_ltrp_frame);

    // Sequence tracking updated to last parity packet.
    assert_eq!(buffer.last_assembled_sequence_number(), 0xFF8F);
    assert_eq!(buffer.last_assembled_frame_sequence_number(), 0x869E);
}

#[test]
fn assemble_frame_evicted_frame_stats_no_tracking_when_start_of_tracking_is_none() {
    // When `start_of_tracking_evicted_frames` is None (the default for non-evicted frames),
    // confirm_frame_assembled_and_calculate_stats does NOT update recovery stats.

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    // Assemble intra frame (SPS/PPS).
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(10)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(10)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();

    // No evicted frame stats should be updated.
    assert_eq!(buffer.evicted_frames_recovered_count(), 0);
    assert_float_eq!(buffer.accumulated_recovery_delay().as_seconds_f64(), 0.0);
    assert_float_eq!(buffer.max_recovery_delay().as_seconds_f64(), 0.0);
    assert_float_eq!(
        buffer.average_late_packet_delay_for_evicted_frames().as_seconds_f64(),
        0.0
    );
    assert_float_eq!(buffer.perc_of_evicted_frames_recover(), 0.0);
    assert!(buffer.late_frame_delay_hist().iter().all(|&c| c == 0));
}

#[test]
fn assemble_evicted_frame_stats_single_recovered_frame() {
    // Assemble a frame with `start_of_tracking_evicted_frames` set, simulating
    // the recovery of an evicted frame. This exercises the stats accumulation
    // in confirm_frame_assembled_and_calculate_stats.
    //
    // start_of_tracking = EPOCH + 1s, frame_last_arrival_time = EPOCH + 1.005s
    // → recovery_delay_ms = 5.0 ms
    //
    // Bucket lookup (skip first, take 22):
    //   ranges = [2, 4, 6, 8, 10, 15, ...] → 5.0 < 6 → bucket_index = 2

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A)
        .with_evicted_frames_tracked_count(3);

    // Step 1: Assemble intra frame (SPS/PPS).
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();

    // Step 2: Assemble a P-slice frame with start_of_tracking_evicted_frames set.
    let tracking_start = OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1));
    let arrival_time = tracking_start.add(time::Duration::milliseconds(5)); // 5ms delay

    let mut evicted_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50000,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: arrival_time,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8C,
            packet_timestamp: 0x50000,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: arrival_time,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x02, // DecodingOrder: 2
                0xD0, 0x00, // Slice body: P-slice + padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AE,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869E,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: Some(tracking_start),
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut evicted_frame).unwrap();

    // Recovery stats should be updated.
    assert_eq!(buffer.evicted_frames_recovered_count(), 1);
    assert_eq!(buffer.accumulated_recovery_delay(), time::Duration::milliseconds(5));
    assert_eq!(buffer.max_recovery_delay(), time::Duration::milliseconds(5));
    assert_eq!(
        buffer.average_late_packet_delay_for_evicted_frames(),
        time::Duration::milliseconds(5)
    );
    // perc = recovered(1) / tracked(3) ≈ 0.333
    assert_float_eq!(buffer.perc_of_evicted_frames_recover(), 1.0 / 3.0);

    // Histogram: 5ms falls into bucket_index 2 (threshold < 6).
    let expected_bucket_index = 2;
    let hist = buffer.late_frame_delay_hist();
    assert_eq!(hist[expected_bucket_index], 1);
    // All other buckets should be zero.
    for (i, &count) in hist.iter().enumerate().filter(|(i, _)| *i != expected_bucket_index) {
        assert_eq!(count, 0, "bucket {i} should be zero");
    }
}

#[test]
fn assemble_evicted_frames_stats_two_recovered_frames() {
    // Assemble two frames with different recovery delays to verify
    // accumulation across multiple recoveries.
    //
    // Frame 1: recovery_delay = 1ms → bucket_index 0 (threshold < 2)
    // Frame 2: recovery_delay = 50ms → bucket_index 10 (threshold < 60)
    //
    // After both: accumulated = 51ms, max = 50ms, average = 25.5ms,
    // recovered = 2, tracked = 5 → perc = 0.4

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A)
        .with_evicted_frames_tracked_count(5);

    // Step 1: Assemble intra frame (SPS/PPS).
    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();

    // Step 2: First recovered frame — 1ms delay.
    let tracking_start1 = OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1));
    let arrival_time1 = tracking_start1.add(time::Duration::milliseconds(1));

    let mut frame1 = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50000,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: arrival_time1,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8C,
            packet_timestamp: 0x50000,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: arrival_time1,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x02, // DecodingOrder: 2
                0xD0, 0x00, // Slice body: P-slice + padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AE,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869E,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: Some(tracking_start1),
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut frame1).unwrap();

    assert_eq!(buffer.evicted_frames_recovered_count(), 1);
    assert_eq!(buffer.max_recovery_delay(), time::Duration::milliseconds(1));

    // Step 3: Second recovered frame — 50ms delay.
    let tracking_start2 = OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2));
    let arrival_time2 = tracking_start2.add(time::Duration::milliseconds(50));

    let mut frame2 = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x50100,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: 0x93,
        frame_last_arrival_time: arrival_time2,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8D,
            packet_timestamp: 0x50100,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: arrival_time2,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x00, 0x03, // DecodingOrder: 3
                0xD0, 0x00, // Slice body: P-slice + padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AF,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869F,
        prev_frame_sequence_number: 0x869E,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: Some(tracking_start2),
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut frame2).unwrap();

    // Cumulative stats after two recovered frames.
    assert_eq!(buffer.evicted_frames_recovered_count(), 2);
    assert_float_eq!(buffer.accumulated_recovery_delay().as_seconds_f64() * 1000.0, 51.0);
    assert_float_eq!(buffer.max_recovery_delay().as_seconds_f64() * 1000.0, 50.0);
    // average = 51 / 2 = 25.5
    assert_float_eq!(
        buffer.average_late_packet_delay_for_evicted_frames().as_seconds_f64() * 1000.0,
        25.5
    );
    // perc = 2 / 5 = 0.4
    assert_float_eq!(buffer.perc_of_evicted_frames_recover(), 0.4);

    // Histogram: 1ms → bucket 0, 50ms → bucket 10 (threshold < 60).
    let hist = buffer.late_frame_delay_hist();
    let expect_bucket_index1 = 0;
    let expect_bucket_index2 = 10;
    assert_eq!(hist[expect_bucket_index1], 1);
    assert_eq!(hist[expect_bucket_index2], 1);
    for (i, &count) in hist
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != expect_bucket_index1 && *i != expect_bucket_index2)
    {
        assert_eq!(count, 0, "bucket {i} should be zero");
    }
}

#[test]
fn add_frame_to_buffer_in_order_single_frame_into_empty_buffer() {
    let mut frames = IndexList::new();

    let frame = Frame {
        packet_timestamp: 1000,
        frame_sequence_number: 1,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };

    add_frame_to_buffer_in_order(&mut frames, frame).unwrap();

    assert_eq!(frames.len(), 1);
    let first = frames.get_first().unwrap();
    assert_eq!(first.packet_timestamp, 1000);
    assert_eq!(first.frame_sequence_number, 1);
}

#[test]
fn add_frame_to_buffer_in_order_two_frames_ascending_order() {
    let mut frames = IndexList::new();

    let frame1 = Frame {
        packet_timestamp: 1000,
        frame_sequence_number: 1,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };
    let frame2 = Frame {
        packet_timestamp: 2000,
        frame_sequence_number: 2,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };

    add_frame_to_buffer_in_order(&mut frames, frame1).unwrap();
    add_frame_to_buffer_in_order(&mut frames, frame2).unwrap();

    assert_eq!(frames.len(), 2);
    let first = frames.get_first().unwrap();
    assert_eq!(first.packet_timestamp, 1000);
    assert_eq!(first.frame_sequence_number, 1);
    let last = frames.get_last().unwrap();
    assert_eq!(last.packet_timestamp, 2000);
    assert_eq!(last.frame_sequence_number, 2);
    // Frame's is_out_of_order remains at default (false) since
    // add_frame_to_buffer_in_order doesn't set it on the frame struct
    assert!(!last.is_out_of_order);
    // Second frame should have prev_frame_sequence_number set from first frame
    assert_eq!(last.prev_frame_sequence_number, 1);
    assert!(last.is_prev_frame_sequence_number_valid);
}

#[test]
fn add_frame_to_buffer_in_order_insert_before_head_out_of_order() {
    let mut frames = IndexList::new();

    // Insert a frame with a higher timestamp first
    let frame_later = Frame {
        packet_timestamp: 5000,
        frame_sequence_number: 2,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };
    add_frame_to_buffer_in_order(&mut frames, frame_later).unwrap();

    // Insert a frame with a lower timestamp (should go before the head)
    let frame_earlier = Frame {
        packet_timestamp: 1000,
        frame_sequence_number: 1,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };
    add_frame_to_buffer_in_order(&mut frames, frame_earlier).unwrap();

    assert_eq!(frames.len(), 2);
    let first = frames.get_first().unwrap();
    assert_eq!(first.packet_timestamp, 1000);
    assert_eq!(first.frame_sequence_number, 1);
    // is_out_of_order stays at default (false) as the function doesn't modify it
    assert!(!first.is_out_of_order);
    let last = frames.get_last().unwrap();
    assert_eq!(last.packet_timestamp, 5000);
    // The later frame should now have prev_frame_sequence_number updated
    assert_eq!(last.prev_frame_sequence_number, 1);
    assert!(last.is_prev_frame_sequence_number_valid);
}

#[test]
fn add_frame_to_buffer_in_order_insert_between_existing_frames() {
    let mut frames = IndexList::new();

    let frame1 = Frame {
        packet_timestamp: 1000,
        frame_sequence_number: 1,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };
    let frame3 = Frame {
        packet_timestamp: 3000,
        frame_sequence_number: 3,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };
    let frame2 = Frame {
        packet_timestamp: 2000,
        frame_sequence_number: 2,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };

    add_frame_to_buffer_in_order(&mut frames, frame1).unwrap();
    add_frame_to_buffer_in_order(&mut frames, frame3).unwrap();
    // Insert frame2 (timestamp 2000) into [frame1(1000), frame3(3000)].
    // head_timestamp(1000).wrapping_sub(2000) overflows to a large value ≥ THRESHOLD,
    // so we enter the loop. The first next_frame is frame3(3000).
    // 3000u32.wrapping_sub(2000) = 1000 < THRESHOLD, so `is_new_frame_out_of_order = true`
    // and the loop breaks without advancing `index` past frame1.
    // `inserted_frame_index_after` = frame1's index → frame2 isа inserted after frame1.
    // Final order: [frame1(1000), frame2(2000), frame3(3000)].
    add_frame_to_buffer_in_order(&mut frames, frame2).unwrap();

    assert_eq!(frames.len(), 3);

    let first = frames.get_first().unwrap();
    assert_eq!(first.packet_timestamp, 1000);

    // Walk to second frame
    let first_idx = frames.first_index();
    let second_idx = frames.next_index(first_idx);
    let second = frames.get(second_idx).unwrap();
    assert_eq!(second.packet_timestamp, 2000);
    assert_eq!(second.prev_frame_sequence_number, 1);
    assert!(second.is_prev_frame_sequence_number_valid);

    let last = frames.get_last().unwrap();
    assert_eq!(last.packet_timestamp, 3000);
    assert_eq!(last.prev_frame_sequence_number, 2);
    assert!(last.is_prev_frame_sequence_number_valid);
}

#[test]
fn add_frame_to_buffer_in_order_same_timestamp_appends_after() {
    let mut frames = IndexList::new();

    let frame1 = Frame {
        packet_timestamp: 1000,
        frame_sequence_number: 1,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };
    let frame2 = Frame {
        packet_timestamp: 1000,
        frame_sequence_number: 2,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };

    add_frame_to_buffer_in_order(&mut frames, frame1).unwrap();
    add_frame_to_buffer_in_order(&mut frames, frame2).unwrap();

    assert_eq!(frames.len(), 2);
    // Both frames have the same timestamp; second should be inserted after first
    let first = frames.get_first().unwrap();
    assert_eq!(first.frame_sequence_number, 1);
    let last = frames.get_last().unwrap();
    assert_eq!(last.frame_sequence_number, 2);
    assert_eq!(last.prev_frame_sequence_number, 1);
    assert!(last.is_prev_frame_sequence_number_valid);
}

#[test]
fn add_frame_to_buffer_in_order_multiple_ascending_frames() {
    let mut frames = IndexList::new();

    for i in 0..5u16 {
        let frame = Frame {
            packet_timestamp: u32::from((i + 1) * 1000),
            frame_sequence_number: i + 1,
            is_frame_sequence_number_valid: true,
            ..Default::default()
        };
        add_frame_to_buffer_in_order(&mut frames, frame).unwrap();
    }

    assert_eq!(frames.len(), 5);

    let mut idx = frames.first_index();
    for i in 0..5u16 {
        let frame = frames.get(idx).unwrap();
        assert_eq!(frame.packet_timestamp, u32::from((i + 1) * 1000));
        assert_eq!(frame.frame_sequence_number, i + 1);
        idx = frames.next_index(idx);
    }
}

#[test]
fn add_frame_to_buffer_in_order_timestamp_wrap_around() {
    let mut frames = IndexList::new();
    // Insert a frame near the top of the u32 range
    let frame1 = Frame {
        packet_timestamp: 0xFFFF_FF00,
        frame_sequence_number: 1,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };
    // Insert a frame that wraps around (small value, but logically "after")
    let frame2 = Frame {
        packet_timestamp: 0x0000_0100,
        frame_sequence_number: 2,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };

    add_frame_to_buffer_in_order(&mut frames, frame1).unwrap();
    add_frame_to_buffer_in_order(&mut frames, frame2).unwrap();

    assert_eq!(frames.len(), 2);
    // frame1 (0xFFFF_FF00) should be first, frame2 (0x100) should be after
    // because head_timestamp.wrapping_sub(packet_timestamp) for frame2:
    // 0xFFFF_FF00.wrapping_sub(0x0000_0100) = 0xFFFF_FE00 which is >= 0x8000_0000 threshold
    // so frame2 enters the loop and is appended after frame1
    let first = frames.get_first().unwrap();
    assert_eq!(first.packet_timestamp, 0xFFFF_FF00);
    let last = frames.get_last().unwrap();
    assert_eq!(last.packet_timestamp, 0x0000_0100);
}

#[test]
fn add_frame_to_buffer_in_order_out_of_order_flag_when_inserting_before_head() {
    let mut frames = IndexList::new();
    let frame1 = Frame {
        packet_timestamp: 3000,
        frame_sequence_number: 3,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };
    let frame2 = Frame {
        packet_timestamp: 4000,
        frame_sequence_number: 4,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };
    // frame that should be at the beginning
    let frame_early = Frame {
        packet_timestamp: 1000,
        frame_sequence_number: 1,
        is_frame_sequence_number_valid: true,
        ..Default::default()
    };

    add_frame_to_buffer_in_order(&mut frames, frame1).unwrap();
    add_frame_to_buffer_in_order(&mut frames, frame2).unwrap();
    add_frame_to_buffer_in_order(&mut frames, frame_early).unwrap();

    assert_eq!(frames.len(), 3);
    // frame_early is inserted before the head (timestamp 1000 < 3000)
    let first = frames.get_first().unwrap();
    assert_eq!(first.packet_timestamp, 1000);
    // is_out_of_order stays at default since add_frame_to_buffer_in_order doesn't set it
    assert!(!first.is_out_of_order);

    // frame1 (3000) should now have prev_frame_sequence_number updated to frame_early's
    let first_idx = frames.first_index();
    let second_idx = frames.next_index(first_idx);
    let second = frames.get(second_idx).unwrap();
    assert_eq!(second.packet_timestamp, 3000);
    assert_eq!(second.prev_frame_sequence_number, 1);
    assert!(second.is_prev_frame_sequence_number_valid);
}

#[test]
fn get_next_frame_on_intra_frame() {
    let frame_timestamp = 0x4F7E0;
    let decoding_order = 0x58AD;
    let expected_camera_status = 0x93;
    let frame_sequence_number = 0x869D;

    let frame = Frame {
        payload_type: 0x64,
        packet_timestamp: frame_timestamp,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: true,
        is_evicted: false,
        parity_list: IndexList::from_iter([
            ParityPacket {
                sequence_number: 0xFF8B,
                packet_timestamp: frame_timestamp,
                is_start: true,
                is_end: true,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF8C,
                packet_timestamp: frame_timestamp,
                is_start: true,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_1.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF8D,
                packet_timestamp: frame_timestamp,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_2.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF8E,
                packet_timestamp: frame_timestamp,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_3.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF8F,
                packet_timestamp: frame_timestamp,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_4.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF90,
                packet_timestamp: frame_timestamp,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_5.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF91,
                packet_timestamp: frame_timestamp,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_6.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF92,
                packet_timestamp: frame_timestamp,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_7.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF93,
                packet_timestamp: frame_timestamp,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_8.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF94,
                packet_timestamp: frame_timestamp,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_9.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF95,
                packet_timestamp: frame_timestamp,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_10.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF96,
                packet_timestamp: frame_timestamp,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_11.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF97,
                packet_timestamp: frame_timestamp,
                is_start: false,
                is_end: false,
                end_of_frame: false,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(4)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_12.bin"
                )),
            },
            ParityPacket {
                sequence_number: 0xFF98,
                packet_timestamp: frame_timestamp,
                is_start: false,
                is_end: true,
                end_of_frame: true,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
                num_times_received: 1,
                rtp_payload: Bytes::from_static(include_bytes!(
                    "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_13.bin"
                )),
            },
        ]),
        video_packets_expected: 14,
        media_count: 14,
        decoding_order,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A)
        .with_frame(frame);

    let mut out = GetNextFrameResult::default();
    let succeeded = buffer.get_next_frame(frame_timestamp, &mut out);
    assert!(succeeded);
    assert!(!out.assembling_past_incomplete_frame);
    assert!(out.reference_frame_for_ltrp.is_none());
    assert_eq!(out.camera_status, expected_camera_status);
    assert!(out.refresh_reason.is_none());

    let sample_buffer = out.sample_buffer.unwrap();

    assert!(sample_buffer.is_refresh_frame);
    assert_matches!(
        sample_buffer.has_received_intra_frame,
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );
    assert_eq!(sample_buffer.frame_decoding_order, decoding_order);
    assert!(sample_buffer.is_frame_decoding_order_valid);
    assert_eq!(sample_buffer.frame_sequence_number, frame_sequence_number);
    assert!(!sample_buffer.is_out_of_order_packet);
    assert!(sample_buffer.is_first_frame);
    assert_eq!(
        sample_buffer.frame_last_arrival_time,
        OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5))
    );

    assert!(buffer.frame_list().is_empty());
    assert_eq!(buffer.last_assembled_not_evicted_frame_timestamp(), frame_timestamp);
    assert_ne!(buffer.pixel_count_threshold_for_dynamic_video_jitter_buffer_mode(), 0);
}

#[test]
fn get_next_frame_ltrp_frame() {
    let frame_timestamp = 0x1F04A0;
    let decoding_order = 0xABED;
    let expected_camera_status = 0x93;
    let frame_sequence_number = 0x2ED;

    let frame = Frame {
        payload_type: 0x64,
        packet_timestamp: frame_timestamp,
        ssrc: 0x5D04AFCF,
        ltr_bits: 1,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xAC00,
            packet_timestamp: frame_timestamp,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, 0xAB, 0xED, 0xD1, 0xA9, 0x02, 0x1E, 0xAA, 0xAA, 0x83, 0x80, 0x16, 0x60, 0xD8, 0x19, 0x98,
                0x9B, 0x08, 0x92, 0x61, 0xE5, 0xD9, 0x95, 0x55, 0x7A, 0x10, 0xCE, 0xF7, 0x3A, 0xFF, 0x40, 0x00, 0x00,
                0x03, 0x00, 0x18, 0x30, 0xC1, 0x89, 0x00, 0x00, 0x03, 0x00, 0x00, 0xDC, 0x80, 0xB6, 0x00, 0x00, 0x03,
                0x00, 0x00, 0x0B, 0x68, 0x87, 0x00, 0x00, 0x03, 0x00, 0x84, 0xEB, 0x34, 0xEE, 0xA8, 0x00, 0x00, 0x03,
                0x00, 0x00, 0x03, 0x03, 0xE2, 0x00, 0x00, 0x03, 0x00, 0x00, 0x20, 0xA0, 0x00, 0x00, 0x03, 0x00, 0x00,
                0xCB, 0x80, 0x00, 0x00, 0x03, 0x00, 0x03, 0x9A, 0x00, 0x00, 0x03, 0x00, 0x0D, 0xC8, 0x00, 0x00, 0x03,
                0x00, 0x26, 0x60, 0x00, 0x00, 0x03, 0x00, 0x65, 0xC0, 0x00, 0x01, 0xC3, 0xC5, 0x2F, 0xF6, 0xF1, 0x33,
                0x3E, 0xC1, 0x7F, 0xA0, 0x34, 0x0C, 0x28, 0x00, 0x03, 0xE2, 0x21, 0x75, 0x23, 0x45, 0x18, 0xD0, 0x00,
                0x00, 0x03, 0x02, 0x9E, 0x00, 0x00, 0x08, 0xC8, 0x00, 0x00, 0x0E, 0xA8, 0x00, 0x00, 0x19, 0x90, 0x00,
                0x22, 0x00, 0x22,
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xABFF)
        .with_frame(frame)
        .with_has_received_intra_frame(HasReceivedIntraFrame::Sps { width: 0, height: 0 });

    let mut out = GetNextFrameResult::default();
    let succeeded = buffer.get_next_frame(frame_timestamp, &mut out);
    assert!(succeeded);
    assert!(!out.assembling_past_incomplete_frame);
    assert_eq!(
        out.reference_frame_for_ltrp,
        Some(ReferenceFrameForLtrp::DecodingOrder(decoding_order))
    );
    assert_eq!(out.camera_status, expected_camera_status);
    assert!(out.refresh_reason.is_none());

    let sample_buffer = out.sample_buffer.unwrap();

    assert!(!sample_buffer.is_refresh_frame);
    assert_eq!(sample_buffer.frame_decoding_order, decoding_order);
    assert!(sample_buffer.is_frame_decoding_order_valid);
    assert_eq!(sample_buffer.frame_sequence_number, frame_sequence_number);
    assert!(!sample_buffer.is_out_of_order_packet);
    assert!(!sample_buffer.is_first_frame);
    assert_eq!(
        sample_buffer.frame_last_arrival_time,
        OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5))
    );

    assert!(buffer.frame_list().is_empty());
    assert_eq!(buffer.last_assembled_not_evicted_frame_timestamp(), frame_timestamp);
}

#[test]
fn get_next_frame_incomplete_frame_assembly_merges_to_frame_list() {
    // Exercise the incomplete frame assembly path in `get_next_frame`:
    //   - `should_schedule_past_incomplete_frame == true`
    //   - Primary frame list has a frame too new for the scheduled timestamp
    //   - `incompleted_frames_list` has evicted frames whose timestamp <= scheduled_frame_timestamp
    //   - First evicted frame assembles successfully (is_evicted=true, no packet loss)
    //   - After assembly, `assembled_incomplete_frame` is set → remaining incomplete frames
    //     are merged back into `self.frames_list`.

    let evicted_frame_timestamp = 0x50000;
    let newer_frame_timestamp = 0x60000;
    let second_evicted_frame_timestamp = 0x50100;
    let decoding_order_evicted = 0x58AE;
    let decoding_order_evicted2 = 0x58AF;
    let decoding_order_newer = 0x58B0;
    let frame_sequence_number_evicted = 0x869E;
    let frame_sequence_number_evicted2 = 0x869F;
    let frame_sequence_number_newer = 0x86A0;
    let expected_camera_status: u32 = 0x93;

    // ===== Step 1: Bootstrap image description by assembling an intra frame =====
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );

    // ===== Step 2: Configure buffer for incomplete frame assembly path =====
    buffer = buffer.with_should_schedule_past_incomplete_frame(true);

    // First evicted frame: P-slice with ltr_bits=2 (refresh frame, so it assembles successfully
    // even with `should_schedule_past_incomplete_frame`).
    // Sequence 0xFF8C is prev_seq_number + 1 (no gap → no packet loss).
    let evicted_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: evicted_frame_timestamp,
        ssrc: 0x19217A32,
        ltr_bits: 2,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
        is_recovered: false,
        is_frame_scheduled: false,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: true,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8C,
            packet_timestamp: evicted_frame_timestamp,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x58, 0xAE, // DecodingOrder: 0x58AE
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: decoding_order_evicted,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: frame_sequence_number_evicted,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: Some(OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1))),
        is_out_of_order: false,
    };

    // Second evicted frame: will remain in the incomplete list and should be merged back to frames_list.
    let second_evicted_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: second_evicted_frame_timestamp,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(3)),
        is_recovered: false,
        is_frame_scheduled: false,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: true,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8D,
            packet_timestamp: second_evicted_frame_timestamp,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(3)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x58, 0xAF, // DecodingOrder: 0x58AF
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: decoding_order_evicted2,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: frame_sequence_number_evicted2,
        prev_frame_sequence_number: frame_sequence_number_evicted,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: Some(OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1))),
        is_out_of_order: false,
    };

    // Newer primary frame: its timestamp is much larger than `scheduled_frame_timestamp`,
    // forcing `get_next_frame` to pick the `incompleted_frames_list`.
    let newer_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: newer_frame_timestamp,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(10)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8E,
            packet_timestamp: newer_frame_timestamp,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(10)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x58, 0xB0, // DecodingOrder: 0x58B0
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: decoding_order_newer,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: frame_sequence_number_newer,
        prev_frame_sequence_number: frame_sequence_number_evicted2,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    // Place frames in the buffer: evicted frames in incompleted list, newer in primary list.
    buffer = buffer
        .with_incomplete_frame(evicted_frame)
        .with_incomplete_frame(second_evicted_frame)
        .with_frame(newer_frame);

    // Verify initial state.
    assert_eq!(buffer.frame_list().len(), 1);
    assert_eq!(buffer.incompleted_frames_list().len(), 2);

    // ===== Step 3: Call get_next_frame with the evicted frame's timestamp =====
    // This will pick the incompleted_frames_list (since primary list timestamp > scheduled + 1
    // and incomplete list head timestamp <= scheduled).
    let mut out = GetNextFrameResult::default();
    let succeeded = buffer.get_next_frame(evicted_frame_timestamp, &mut out);
    assert!(succeeded);
    // The first evicted frame was assembled successfully.
    // `assembled_past_incomplete_frame` is false because `should_schedule_past_incomplete_frame`
    // was cleared inside `assemble_frame_impl` upon successful evicted frame assembly.
    assert!(!out.assembling_past_incomplete_frame);
    // ltr_bits=2 but reference_frame_for_ltrp checks ltr_bits & 1, which is 0 for ltr_bits=2.
    assert!(out.reference_frame_for_ltrp.is_none());
    assert_eq!(out.camera_status, expected_camera_status);

    let sample_buffer = out.sample_buffer.unwrap();

    assert!(sample_buffer.is_refresh_frame);
    assert_eq!(sample_buffer.frame_decoding_order, decoding_order_evicted);
    assert!(sample_buffer.is_frame_decoding_order_valid);
    assert_eq!(sample_buffer.frame_sequence_number, frame_sequence_number_evicted);

    // After assembly of the evicted frame, remaining incomplete frames are merged back
    // into the primary frame list.
    assert!(buffer.incompleted_frames_list().is_empty());

    // The primary frame list now contains the newer frame + the second evicted frame merged back.
    let frame_list = buffer.frame_list();
    assert_eq!(frame_list.len(), 2);

    // Frames should be ordered by timestamp: second_evicted < newer.
    let first = frame_list.get_first().unwrap();
    assert_eq!(first.packet_timestamp, second_evicted_frame_timestamp);
    assert_eq!(first.frame_sequence_number, frame_sequence_number_evicted2);

    // should_schedule_past_incomplete_frame should be cleared after successful assembly.
    assert!(!buffer.should_schedule_past_incomplete_frame());
}

#[test]
fn get_next_frame_evicts_frame_to_incomplete_list() {
    // Exercise the eviction path in `get_next_frame` where a frame fails assembly
    // and is moved from the primary `frames_list` to `incompleted_frames_list`.
    //
    // Conditions for eviction (lines 1256-1272):
    //   - `sample_buffer_out` is None (assembly failed)
    //   - `should_schedule_past_incomplete_frame` is true
    //   - `flushed_incomplete_frames` is false
    //   - `frame.is_evicted` is false
    //
    // This happens when a non-refresh frame arrives while the buffer is waiting
    // for a refresh/intra frame to recover from packet loss.

    let frame_timestamp = 0x50000;
    let decoding_order: u16 = 0x58AE;
    let expected_camera_status: u32 = 0x93;
    let frame_sequence_number: u16 = 0x869E;

    // ===== Step 1: Bootstrap image description by assembling an intra frame =====
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );

    // ===== Step 2: Set should_schedule_past_incomplete_frame = true =====
    // This simulates the state after a prior frame experienced packet loss.
    buffer = buffer.with_should_schedule_past_incomplete_frame(true);

    // ===== Step 3: Place a non-refresh P-slice frame in the primary frame list =====
    // ltr_bits=0, not intra, not evicted → will hit NeededRefreshFrameButThisIsNotOne.
    // Sequence 0xFF8C is contiguous with prev (0xFF8B), so no additional packet loss detection.
    let p_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: frame_timestamp,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8C,
            packet_timestamp: frame_timestamp,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x58, 0xAE, // DecodingOrder: 0x58AE
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer = buffer.with_frame(p_frame);

    // Verify initial state: frame is in primary list, incomplete list is empty.
    assert_eq!(buffer.frame_list().len(), 1);
    assert!(buffer.incompleted_frames_list().is_empty());

    // ===== Step 4: Call get_next_frame =====
    // Assembly will fail (NeededRefreshFrameButThisIsNotOne), and the frame
    // will be evicted to incompleted_frames_list.
    let mut out = GetNextFrameResult::default();

    let succeeded = buffer.get_next_frame(frame_timestamp, &mut out);
    assert!(!succeeded);

    // Assembly failed → no sample buffer output.
    assert!(out.sample_buffer.is_none());
    // should_schedule_past_incomplete_frame is still true → assembling_past_incomplete_frame is set.
    assert!(out.assembling_past_incomplete_frame);
    assert!(out.reference_frame_for_ltrp.is_none());
    assert_eq!(out.camera_status, 0);
    // refresh_reason reports the last bad frame reason.
    assert_eq!(
        out.refresh_reason,
        Some(KeyFrameRequestReason::NeededRefreshFrameButThisIsNotOne)
    );

    // ===== Step 5: Verify the frame was evicted to the incomplete list =====
    assert!(buffer.frame_list().is_empty());

    let incompleted_frames = buffer.incompleted_frames_list();
    assert_eq!(incompleted_frames.len(), 1);

    let evicted = incompleted_frames.get_first().unwrap();
    assert_eq!(evicted.packet_timestamp, frame_timestamp);
    assert_eq!(evicted.frame_sequence_number, frame_sequence_number);
    assert!(evicted.is_evicted);
    assert!(!evicted.is_frame_scheduled);
    assert!(!evicted.is_recovered);

    // should_schedule_past_incomplete_frame remains true (still waiting for refresh).
    assert!(buffer.should_schedule_past_incomplete_frame());
}

#[test]
fn get_next_frame_updates_bursty_loss_statistics() {
    // Verify that `get_next_frame` updates bursty loss statistics for the assembled frame:
    //   1. `update_max_frame_bursty_loss_statistics` writes the frame's stats at its index.
    //   2. The history loop finds the entry with max `max_burst_loss_count` (not equal to 8)
    //      and updates `group_size`, `loss`, and `max_burst_end_marker`.
    //   3. `cached_bursty_loss_statistics.history` is set from the entry's history.

    let frame_timestamp = 0x1F04A0;
    let decoding_order: u16 = 0xABED;
    let frame_sequence_number: u16 = 0x2ED;
    let video_packets_expected: u16 = 5;
    let video_packets_received: u16 = 3; // 2 packets lost
    let expected_camera_status: u32 = 0x93;

    let frame_index = usize::from(frame_sequence_number & BURSTY_STATISTICS_MASK);

    // Pre-populate history entries in the bursty loss statistics slot for this frame.
    let mut pre_existing_stats = BurstyLossStatistics::default();
    pre_existing_stats.history[0] = BurstyLossStatisticHistoryEntry {
        group_size: 10,
        max_burst_loss_count: 3, // >= initial loss (0), != 8 → will be picked
        max_burst_end_marker: 42,
    };
    pre_existing_stats.history[1] = BurstyLossStatisticHistoryEntry {
        group_size: 20,
        max_burst_loss_count: 5, // > 3, != 8 → will supersede entry [0]
        max_burst_end_marker: 99,
    };
    pre_existing_stats.history[2] = BurstyLossStatisticHistoryEntry {
        group_size: 30,
        max_burst_loss_count: 8, // == 8, will be skipped
        max_burst_end_marker: 200,
    };

    let mut bursty_loss_statistics = [BurstyLossStatistics::default(); 128];
    bursty_loss_statistics[frame_index] = pre_existing_stats;

    // ===== Set up buffer with an intra frame first (for image description) =====
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();

    // Set the pre-populated bursty loss statistics.
    buffer = buffer.with_bursty_loss_statistics(bursty_loss_statistics);

    // ===== Place the frame under test in the primary list =====
    // This frame simulates partial packet loss: expected 5 packets, received 3 → 2 lost.
    // It uses a single parity packet with end_of_frame=true (so is_frame_complete passes),
    // but `video_packets_expected` > `media_count` to reflect the loss in statistics.
    let frame = Frame {
        payload_type: 0x64,
        packet_timestamp: frame_timestamp,
        ssrc: 0x5D04AFCF,
        ltr_bits: 1,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8C,
            packet_timestamp: frame_timestamp,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, 0xAB, 0xED, 0xD1, 0xA9, 0x02, 0x1E, 0xAA, 0xAA, 0x83, 0x80, 0x16, 0x60, 0xD8, 0x19, 0x98,
                0x9B, 0x08, 0x92, 0x61, 0xE5, 0xD9, 0x95, 0x55, 0x7A, 0x10, 0xCE, 0xF7, 0x3A, 0xFF, 0x40, 0x00, 0x00,
                0x03, 0x00, 0x18, 0x30, 0xC1, 0x89, 0x00, 0x00, 0x03, 0x00, 0x00, 0xDC, 0x80, 0xB6, 0x00, 0x00, 0x03,
                0x00, 0x00, 0x0B, 0x68, 0x87, 0x00, 0x00, 0x03, 0x00, 0x84, 0xEB, 0x34, 0xEE, 0xA8, 0x00, 0x00, 0x03,
                0x00, 0x00, 0x03, 0x03, 0xE2, 0x00, 0x00, 0x03, 0x00, 0x00, 0x20, 0xA0, 0x00, 0x00, 0x03, 0x00, 0x00,
                0xCB, 0x80, 0x00, 0x00, 0x03, 0x00, 0x03, 0x9A, 0x00, 0x00, 0x03, 0x00, 0x0D, 0xC8, 0x00, 0x00, 0x03,
                0x00, 0x26, 0x60, 0x00, 0x00, 0x03, 0x00, 0x65, 0xC0, 0x00, 0x01, 0xC3, 0xC5, 0x2F, 0xF6, 0xF1, 0x33,
                0x3E, 0xC1, 0x7F, 0xA0, 0x34, 0x0C, 0x28, 0x00, 0x03, 0xE2, 0x21, 0x75, 0x23, 0x45, 0x18, 0xD0, 0x00,
                0x00, 0x03, 0x02, 0x9E, 0x00, 0x00, 0x08, 0xC8, 0x00, 0x00, 0x0E, 0xA8, 0x00, 0x00, 0x19, 0x90, 0x00,
                0x22, 0x00, 0x22,
            ]),
        }]),
        video_packets_expected,
        media_count: video_packets_received,
        decoding_order,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer = buffer
        .with_has_received_intra_frame(HasReceivedIntraFrame::ImgDesc)
        .with_frame(frame);

    // ===== Call get_next_frame =====
    let succeeded = buffer.get_next_frame(frame_timestamp, &mut GetNextFrameResult::default());
    assert!(succeeded);

    // ===== Verify bursty loss statistics were updated =====
    let stats = buffer.bursty_loss_statistics();
    let entry = &stats[frame_index];

    // `update_max_frame_bursty_loss_statistics` should have written:
    assert_eq!(entry.frame_sequence_number, Some(frame_sequence_number));
    assert_eq!(entry.packet_timestamp, frame_timestamp);
    assert_eq!(entry.size, video_packets_expected);
    assert_eq!(
        entry.max_video_packets_lost_per_frame,
        video_packets_expected - video_packets_received
    );
    assert!(!entry.is_recovered);
    assert_eq!(
        entry.packet_arrival_time,
        OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5))
    );

    // The history loop should have found entry [1] (max_burst_loss_count=5, != 8, >= max_loss)
    // as the maximum, updating the bursty loss statistics:
    assert_eq!(entry.group_size, 20);
    assert_eq!(entry.loss, 5);
    assert_eq!(entry.max_burst_end_marker, 99);

    // The cached bursty loss statistics history should match the entry's history.
    let cached = buffer.cached_bursty_loss_statistics();
    assert_eq!(cached.history[0], pre_existing_stats.history[0]);
    assert_eq!(cached.history[1], pre_existing_stats.history[1]);
    assert_eq!(cached.history[2], pre_existing_stats.history[2]);
}

#[test]
fn get_next_frame_assembles_from_incomplete_list_when_primary_is_empty() {
    // Exercise the path in `get_next_frame` where the primary `frames_list` is empty
    // and the incomplete list is used instead (line 1130-1131):
    //
    //   } else if !self.incompleted_frames_list.is_empty() {
    //       (core::mem::take(&mut self.incompleted_frames_list), false)
    //   }
    //
    // The evicted frame in the incomplete list assembles successfully (ltr_bits=2,
    // refresh frame), triggering the `assembled_incomplete_frame` merge path.
    // After assembly, any remaining frames in the incomplete list are merged
    // back into `frames_list`.

    let evicted_frame_timestamp = 0x50000;
    let second_evicted_frame_timestamp = 0x50100;
    let decoding_order_evicted: u16 = 0x58AE;
    let decoding_order_evicted2: u16 = 0x58AF;
    let frame_sequence_number_evicted: u16 = 0x869E;
    let frame_sequence_number_evicted2: u16 = 0x869F;
    let expected_camera_status: u32 = 0x93;

    // ===== Step 1: Bootstrap image description by assembling an intra frame =====
    let mut buffer = VideoPacketBuffer::default()
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );

    // ===== Step 2: Configure buffer for incomplete frame assembly =====
    buffer = buffer.with_should_schedule_past_incomplete_frame(true);

    // First evicted frame: P-slice with ltr_bits=2 (refresh frame).
    // Sequence 0xFF8C is contiguous with prev (0xFF8B) → no packet loss.
    let evicted_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: evicted_frame_timestamp,
        ssrc: 0x19217A32,
        ltr_bits: 2,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
        is_recovered: false,
        is_frame_scheduled: false,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: true,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8C,
            packet_timestamp: evicted_frame_timestamp,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(2)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x58, 0xAE, // DecodingOrder: 0x58AE
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: decoding_order_evicted,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: frame_sequence_number_evicted,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: Some(OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1))),
        is_out_of_order: false,
    };

    // Second evicted frame: will remain and be merged to frames_list after assembly.
    let second_evicted_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: second_evicted_frame_timestamp,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(3)),
        is_recovered: false,
        is_frame_scheduled: false,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: true,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8D,
            packet_timestamp: second_evicted_frame_timestamp,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(3)),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x58, 0xAF, // DecodingOrder: 0x58AF
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: decoding_order_evicted2,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: frame_sequence_number_evicted2,
        prev_frame_sequence_number: frame_sequence_number_evicted,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: Some(OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(1))),
        is_out_of_order: false,
    };

    // Place frames ONLY in the incomplete list — primary list stays empty.
    buffer = buffer
        .with_incomplete_frame(evicted_frame)
        .with_incomplete_frame(second_evicted_frame);

    // Verify initial state: primary list is empty, incomplete list has 2 frames.
    assert!(buffer.frame_list().is_empty());
    assert_eq!(buffer.incompleted_frames_list().len(), 2);

    // ===== Step 3: Call get_next_frame =====
    // Primary list is empty → picks the incomplete list.
    // First evicted frame assembles successfully (refresh frame, no packet loss).
    // `assembled_incomplete_frame` is set → remaining frames merge to frames_list.
    let mut out = GetNextFrameResult::default();
    let succeeded = buffer.get_next_frame(evicted_frame_timestamp, &mut out);
    assert!(succeeded);
    // `assembling_past_incomplete_frame` was cleared during assembly.
    assert!(!out.assembling_past_incomplete_frame);
    assert!(out.reference_frame_for_ltrp.is_none());
    assert_eq!(out.camera_status, expected_camera_status);

    let sample_buffer = out.sample_buffer.unwrap();

    assert!(sample_buffer.is_refresh_frame);
    assert_eq!(sample_buffer.frame_decoding_order, decoding_order_evicted);
    assert!(sample_buffer.is_frame_decoding_order_valid);
    assert_eq!(sample_buffer.frame_sequence_number, frame_sequence_number_evicted);

    // After assembly, the incomplete list is drained and remaining frames merged
    // back into the primary frame list.
    assert!(buffer.incompleted_frames_list().is_empty());

    let frame_list = buffer.frame_list();
    assert_eq!(frame_list.len(), 1);

    let remaining = frame_list.get_first().unwrap();
    assert_eq!(remaining.packet_timestamp, second_evicted_frame_timestamp);
    assert_eq!(remaining.frame_sequence_number, frame_sequence_number_evicted2);

    // should_schedule_past_incomplete_frame is cleared after successful assembly.
    assert!(!buffer.should_schedule_past_incomplete_frame());
}

#[test]
fn get_next_frame_skips_loss_stats_when_incomplete_frame_too_recent() {
    // Exercise the false branch of the condition in `get_next_frame`:
    //
    //   if (time_now - self.last_assembled_incomplete_frame_time) > self.min_frame_age_for_loss_stats
    //
    // When `should_schedule_past_incomplete_frame` is true but the elapsed time since the
    // last incomplete frame assembly is ≤ 250 ms (MIN_FRAME_AGE_FOR_LOSS_STATS), the inner
    // block is skipped:
    //   - `refresh_reason` is NOT set to `last_frame_assembly_error`
    //   - `succeed` is NOT set to true (from the loss-stats path)
    //   - `last_assembled_incomplete_frame_time` is NOT updated
    //
    // Because assembly also fails (P-frame, needs refresh) and `succeed` stays false,
    // `get_next_frame` returns `None`. The frame is still evicted to the incomplete list.

    let frame_timestamp = 0x50000;
    let decoding_order: u16 = 0x58AE;
    let expected_camera_status: u32 = 0x93;
    let frame_sequence_number: u16 = 0x869E;

    // Use a MockClock set to UNIX_EPOCH + 100ms.
    // Since `last_assembled_incomplete_frame_time` starts at UNIX_EPOCH,
    // the difference is 100ms which is ≤ 250ms → condition is false.
    let mock_time = OffsetDateTime::UNIX_EPOCH + time::Duration::milliseconds(100);
    let mock_clock = MockClock::new(mock_time);

    // ===== Step 1: Bootstrap image description by assembling an intra frame =====
    let mut buffer = VideoPacketBuffer::default()
        .with_clock(Box::new(mock_clock))
        .with_is_decoding_order_present(true)
        .with_prev_seq_number(0xFF8A);

    let mut intra_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: 0x4F7E0,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8B,
            packet_timestamp: 0x4F7E0,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 1,
            rtp_payload: Bytes::from_static(include_bytes!(
                "../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin"
            )),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0x58AD,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number: 0x869D,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer.assemble_frame(&mut intra_frame).unwrap();
    assert_matches!(
        buffer.has_received_intra_frame(),
        Some(HasReceivedIntraFrame::Sps {
            width: SPS_FRAME_WIDTH,
            height: SPS_FRAME_HEIGHT
        })
    );

    // ===== Step 2: Enable should_schedule_past_incomplete_frame =====
    buffer = buffer.with_should_schedule_past_incomplete_frame(true);

    // ===== Step 3: Place a non-refresh P-slice frame in the primary frame list =====
    // ltr_bits=0, not intra → assembly will fail with NeededRefreshFrameButThisIsNotOne.
    let p_frame = Frame {
        payload_type: 0x64,
        packet_timestamp: frame_timestamp,
        ssrc: 0x19217A32,
        ltr_bits: 0,
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(2),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xFF8C,
            packet_timestamp: frame_timestamp,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(2),
            num_times_received: 1,
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                0x58, 0xAE, // DecodingOrder: 0x58AE
                0xD0, // Slice body: P-slice
                0x00, // Padding
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order,
        is_decoding_order_valid: true,
        is_frame_sequence_number_valid: true,
        frame_sequence_number,
        prev_frame_sequence_number: 0x869D,
        is_prev_frame_sequence_number_valid: true,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    buffer = buffer.with_frame(p_frame);

    // Verify initial state.
    assert_eq!(buffer.frame_list().len(), 1);
    assert_eq!(buffer.incompleted_frames_list().len(), 0);
    assert_eq!(
        buffer.last_assembled_incomplete_frame_time(),
        OffsetDateTime::UNIX_EPOCH
    );

    // ===== Step 4: Call get_next_frame =====
    // Assembly fails (needs refresh). `should_schedule_past_incomplete_frame` is true,
    // so the code enters the outer `if`. But `time_now - UNIX_EPOCH = 100ms ≤ 250ms`,
    // so the inner condition is false → `refresh_reason` stays None, `succeed` stays false.
    // The function returns None.
    let succeeded = buffer.get_next_frame(frame_timestamp, &mut GetNextFrameResult::default());
    assert!(!succeeded);

    // ===== Step 5: Verify side effects =====
    // The frame was evicted to the incomplete list (same as normal eviction path).
    assert!(buffer.frame_list().is_empty());

    let incompleted_frames = buffer.incompleted_frames_list();
    assert_eq!(incompleted_frames.len(), 1);

    let evicted = incompleted_frames.get_first().unwrap();
    assert_eq!(evicted.packet_timestamp, frame_timestamp);
    assert_eq!(evicted.frame_sequence_number, frame_sequence_number);
    assert!(evicted.is_evicted);
    assert!(!evicted.is_frame_scheduled);
    assert!(!evicted.is_recovered);

    // `last_assembled_incomplete_frame_time` was NOT updated (stays at UNIX_EPOCH)
    // because the inner condition was false.
    assert_eq!(
        buffer.last_assembled_incomplete_frame_time(),
        OffsetDateTime::UNIX_EPOCH
    );

    // `should_schedule_past_incomplete_frame` remains true.
    assert!(buffer.should_schedule_past_incomplete_frame());

    // `last_frame_assembly_error` was set by the failed assembly.
    assert_eq!(
        buffer.last_frame_assembly_error(),
        Some(KeyFrameRequestReason::NeededRefreshFrameButThisIsNotOne)
    );
}

#[test]
fn get_next_frame_ltrp_reference_frame_uses_timestamp_when_decoding_order_not_present() {
    // Exercise the `reference_frame_for_ltrp` path in `get_next_frame` when
    // `is_decoding_order_present` is false (line 1197-1201):
    //
    //   reference_frame_for_ltrp = if self.is_decoding_order_present {
    //       Some(u32::from(frame.decoding_order))
    //   } else {
    //       Some(frame.packet_timestamp)  // ← this branch
    //   };
    //
    // When decoding order is not present, `reference_frame_for_ltrp` should
    // contain the frame's RTP timestamp instead of the decoding order.
    //
    // Conditions:
    //   - `ltr_bits & 1 != 0` (bit 0 set) → LTRP marking triggered
    //   - `!should_schedule_past_incomplete_frame` → true (default is false)
    //   - `is_decoding_order_present` → false (no `.with_is_decoding_order_present(true)`)
    //   - Assembly succeeds → `succeed = true`
    //
    // The RTP payload does NOT contain decoding order bytes after the HEVC header,
    // because when `is_decoding_order_present` is false, `rtp_process_hevc_packet`
    // skips reading the 2-byte decoding order field.

    let frame_timestamp = 0x1F04A0;
    let expected_camera_status: u32 = 0x93;
    let frame_sequence_number: u16 = 0x2ED;

    // RTP payload layout (NO decoding order bytes):
    //   [0x02, 0x01]  — HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
    //   [slice body]  — Slice data directly after HEVC header
    //
    // This is the same slice body as in `get_next_frame_ltrp_frame`, but without
    // the 2-byte decoding order prefix (0xAB, 0xED).
    let frame = Frame {
        payload_type: 0x64,
        packet_timestamp: frame_timestamp,
        ssrc: 0x5D04AFCF,
        ltr_bits: 1, // bit 0 set → triggers LTRP marking
        camera_status: expected_camera_status,
        frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
        is_recovered: false,
        is_frame_scheduled: true,
        is_intra_frame: false,
        is_ltrp_frame: false,
        is_first_frame: false,
        is_evicted: false,
        parity_list: IndexList::from_iter([ParityPacket {
            sequence_number: 0xAC00,
            packet_timestamp: frame_timestamp,
            is_start: true,
            is_end: true,
            end_of_frame: true,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5)),
            num_times_received: 1,
            // Same slice body as `get_next_frame_ltrp_frame` but WITHOUT decoding order bytes.
            rtp_payload: Bytes::from_static(&[
                0x02, 0x01, // HevcHeader: nal_unit_type=1 (TRAIL_R), temporal_id=0
                // Slice body starts immediately (no decoding order field):
                0xD1, 0xA9, 0x02, 0x1E, 0xAA, 0xAA, 0x83, 0x80, 0x16, 0x60, 0xD8, 0x19, 0x98, 0x9B, 0x08, 0x92, 0x61,
                0xE5, 0xD9, 0x95, 0x55, 0x7A, 0x10, 0xCE, 0xF7, 0x3A, 0xFF, 0x40, 0x00, 0x00, 0x03, 0x00, 0x18, 0x30,
                0xC1, 0x89, 0x00, 0x00, 0x03, 0x00, 0x00, 0xDC, 0x80, 0xB6, 0x00, 0x00, 0x03, 0x00, 0x00, 0x0B, 0x68,
                0x87, 0x00, 0x00, 0x03, 0x00, 0x84, 0xEB, 0x34, 0xEE, 0xA8, 0x00, 0x00, 0x03, 0x00, 0x00, 0x03, 0x03,
                0xE2, 0x00, 0x00, 0x03, 0x00, 0x00, 0x20, 0xA0, 0x00, 0x00, 0x03, 0x00, 0x00, 0xCB, 0x80, 0x00, 0x00,
                0x03, 0x00, 0x03, 0x9A, 0x00, 0x00, 0x03, 0x00, 0x0D, 0xC8, 0x00, 0x00, 0x03, 0x00, 0x26, 0x60, 0x00,
                0x00, 0x03, 0x00, 0x65, 0xC0, 0x00, 0x01, 0xC3, 0xC5, 0x2F, 0xF6, 0xF1, 0x33, 0x3E, 0xC1, 0x7F, 0xA0,
                0x34, 0x0C, 0x28, 0x00, 0x03, 0xE2, 0x21, 0x75, 0x23, 0x45, 0x18, 0xD0, 0x00, 0x00, 0x03, 0x02, 0x9E,
                0x00, 0x00, 0x08, 0xC8, 0x00, 0x00, 0x0E, 0xA8, 0x00, 0x00, 0x19, 0x90, 0x00, 0x22, 0x00, 0x22,
            ]),
        }]),
        video_packets_expected: 1,
        media_count: 1,
        decoding_order: 0,
        is_decoding_order_valid: false, // No decoding order present
        is_frame_sequence_number_valid: true,
        frame_sequence_number,
        prev_frame_sequence_number: 0,
        is_prev_frame_sequence_number_valid: false,
        is_complete: false,
        start_of_tracking_evicted_frames: None,
        is_out_of_order: false,
    };

    // NOTE: No `.with_is_decoding_order_present(true)` → `is_decoding_order_present = false`.
    let mut buffer = VideoPacketBuffer::default()
        .with_prev_seq_number(0xABFF)
        .with_frame(frame)
        .with_has_received_intra_frame(HasReceivedIntraFrame::Sps { width: 0, height: 0 });

    let mut out = GetNextFrameResult::default();
    let succeeded = buffer.get_next_frame(frame_timestamp, &mut out);
    assert!(succeeded);

    // LTRP marking is triggered (ltr_bits & 1 != 0).
    assert!(out.reference_frame_for_ltrp.is_some());
    assert!(!out.assembling_past_incomplete_frame);

    // Key assertion: `reference_frame_for_ltrp` contains the frame's RTP timestamp
    // (not the decoding order) because `is_decoding_order_present` is false.
    assert_eq!(
        out.reference_frame_for_ltrp,
        Some(ReferenceFrameForLtrp::Timestamp(frame_timestamp))
    );

    assert_eq!(out.camera_status, expected_camera_status);
    assert!(out.refresh_reason.is_none());

    let sample_buffer = out.sample_buffer.unwrap();

    assert!(!sample_buffer.is_refresh_frame);
    // Decoding order is 0 since it was not present in the stream.
    assert_eq!(sample_buffer.frame_decoding_order, 0);
    assert!(!sample_buffer.is_frame_decoding_order_valid);
    assert_eq!(sample_buffer.frame_sequence_number, frame_sequence_number);
    assert!(sample_buffer.is_frame_sequence_number_valid);
    assert!(!sample_buffer.is_out_of_order_packet);
    assert!(!sample_buffer.is_first_frame);
    assert_eq!(
        sample_buffer.frame_last_arrival_time,
        OffsetDateTime::UNIX_EPOCH.add(time::Duration::seconds(5))
    );

    assert!(buffer.frame_list().is_empty());
    assert_eq!(buffer.last_assembled_not_evicted_frame_timestamp(), frame_timestamp);
}

#[test]
fn get_next_frame_when_no_frames_available() {
    let mut buffer = VideoPacketBuffer::default();
    let succeeded = buffer.get_next_frame(0x12345, &mut GetNextFrameResult::default());
    assert!(!succeeded);
}

/// Timestamp diff exactly at `THRESHOLD - 1`: frame is treated as in-order.
#[test]
fn timestamp_diff_at_boundary_is_in_order() {
    // 0x8000_0000.wrapping_sub(1) = 0x7FFF_FFFF < TIMESTAMP_WRAP_AROUND_THRESHOLD
    let mut buffer = VideoPacketBuffer::default().with_frame(Frame {
        packet_timestamp: 1,
        ..Default::default()
    });

    assert_eq!(buffer.frame_list().len(), 1);
    buffer.get_next_frame(0x8000_0000, &mut GetNextFrameResult::default());
    assert_eq!(buffer.frame_list().len(), 0, "frame should be consumed (in-order)");
}

/// Timestamp diff exactly at `THRESHOLD`: frame is treated as out-of-order.
#[test]
fn timestamp_diff_at_threshold_is_out_of_order() {
    // 0x8000_0001.wrapping_sub(1) = 0x8000_0000 >= TIMESTAMP_WRAP_AROUND_THRESHOLD
    let mut buffer = VideoPacketBuffer::default().with_frame(Frame {
        packet_timestamp: 1,
        ..Default::default()
    });

    assert_eq!(buffer.frame_list().len(), 1);
    let succeeded = buffer.get_next_frame(0x8000_0001, &mut GetNextFrameResult::default());
    assert!(!succeeded);
    assert_eq!(buffer.frame_list().len(), 1, "frame should remain (too-new)");
}

/// Sequence ID diff exactly at `THRESHOLD - 1`: frame is relevant (not stale).
#[test]
fn sequence_id_diff_at_boundary_is_relevant() {
    // 0x8FFF.wrapping_sub(0x1000) = 0x7FFF < SEQUENCE_ID_WRAP_AROUND_THRESHOLD
    let mut buffer = VideoPacketBuffer::default()
        .with_should_schedule_past_incomplete_frame(true)
        .with_last_assembled_frame_sequence_number(0x1000)
        .with_incomplete_frame(Frame {
            is_frame_sequence_number_valid: true,
            frame_sequence_number: 0x8FFF,
            parity_list: IndexList::from_iter([ParityPacket {
                sequence_number: 0,
                packet_timestamp: 0,
                is_start: true,
                is_end: true,
                end_of_frame: true,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
                num_times_received: 1,
                rtp_payload: Bytes::new(),
            }]),
            ..Default::default()
        });

    assert_eq!(buffer.incompleted_frames_list().len(), 1);
    buffer.schedule_past_incomplete_frame(0, 0, false, 0);
    assert_eq!(
        buffer.incompleted_frames_list().len(),
        1,
        "frame should remain (relevant)"
    );
}

/// Sequence ID diff exactly at `THRESHOLD`: frame is stale and removed.
#[test]
fn sequence_id_diff_at_threshold_is_stale() {
    // 0x9000.wrapping_sub(0x1000) = 0x8000 >= SEQUENCE_ID_WRAP_AROUND_THRESHOLD
    let mut buffer = VideoPacketBuffer::default()
        .with_should_schedule_past_incomplete_frame(true)
        .with_last_assembled_frame_sequence_number(0x1000)
        .with_incomplete_frame(Frame {
            is_frame_sequence_number_valid: true,
            frame_sequence_number: 0x9000,
            parity_list: IndexList::from_iter([ParityPacket {
                sequence_number: 0,
                packet_timestamp: 0,
                is_start: true,
                is_end: true,
                end_of_frame: true,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
                num_times_received: 1,
                rtp_payload: Bytes::new(),
            }]),
            ..Default::default()
        });

    assert_eq!(buffer.incompleted_frames_list().len(), 1);
    buffer.schedule_past_incomplete_frame(0, 0, false, 0);
    assert_eq!(
        buffer.incompleted_frames_list().len(),
        0,
        "frame should be removed (stale)"
    );
}

/// Decoding order diff exactly at `THRESHOLD - 1`: frame is rejected (jumped ahead).
#[test]
fn decoding_order_diff_at_boundary_rejects_frame() {
    // 0x8FFE.wrapping_sub(0x1000) = 0x7FFE; satisfies (diff != 0 && diff < 0x7FFF)
    let mut buffer = VideoPacketBuffer::default()
        .with_should_schedule_past_incomplete_frame(true)
        .with_is_decoding_order_present(true)
        .with_last_assembled_sequence_number(0x0000)
        .with_prev_seq_number(0x0000)
        .with_last_assembled_frame_sequence_number(0x0000)
        .with_incomplete_frame(Frame {
            is_frame_sequence_number_valid: true,
            frame_sequence_number: 1,
            is_decoding_order_valid: true,
            decoding_order: 0x8FFE,
            parity_list: IndexList::from_iter([ParityPacket {
                sequence_number: 1,
                packet_timestamp: 0,
                is_start: true,
                is_end: true,
                end_of_frame: true,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
                num_times_received: 1,
                rtp_payload: Bytes::new(),
            }]),
            ..Default::default()
        });

    let result = buffer.schedule_past_incomplete_frame(0, 0, true, 0x1000);
    assert_eq!(result, None, "frame with jumped decoding order should not be scheduled");
}

/// Decoding order diff exactly at `THRESHOLD`: frame is accepted (wrap-around).
#[test]
fn decoding_order_diff_at_threshold_accepts_frame() {
    // 0x8FFF.wrapping_sub(0x1000) = 0x7FFF; does NOT satisfy (diff < 0x7FFF)
    let frame_timestamp: u32 = 0x5000;
    let mut buffer = VideoPacketBuffer::default()
        .with_should_schedule_past_incomplete_frame(true)
        .with_is_decoding_order_present(true)
        .with_last_assembled_sequence_number(0x0000)
        .with_prev_seq_number(0x0000)
        .with_last_assembled_frame_sequence_number(0x0000)
        .with_incomplete_frame(Frame {
            is_frame_sequence_number_valid: true,
            frame_sequence_number: 1,
            is_decoding_order_valid: true,
            decoding_order: 0x8FFF,
            packet_timestamp: frame_timestamp,
            parity_list: IndexList::from_iter([ParityPacket {
                sequence_number: 1,
                packet_timestamp: frame_timestamp,
                is_start: true,
                is_end: true,
                end_of_frame: true,
                packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
                num_times_received: 1,
                rtp_payload: Bytes::new(),
            }]),
            ..Default::default()
        });

    let result = buffer.schedule_past_incomplete_frame(0, 0, true, 0x1000);
    assert_eq!(result, Some(frame_timestamp), "frame at threshold should be scheduled");
}
