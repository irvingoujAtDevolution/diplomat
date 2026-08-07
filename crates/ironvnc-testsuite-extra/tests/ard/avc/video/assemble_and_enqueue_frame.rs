use bytes::Bytes;
use ironard_avc_impl::{ArdAvcEvent, AvcRtpPacket, VideoReceiver};
use ironard_avc_pdu::{
    DecodingOrder, FragmentationNalu, FrameInfo, HevcHeader, HevcNalUnitType, TilesPerFrame,
    VcMediaControlInfoFaceTimeVideo, VideoStreamConfiguration,
};
use ironvnc_core::Encode as _;
use ironvnc_graphics::{COLOR_DARK, Framebuffer, PixelLayout};
use ironvnc_session::{EventQueue, SessionEvent};
use ironvnc_testsuite_extra::mock::MockClock;
use time::{Duration, OffsetDateTime};

use super::{RTP_AND_UDP_IPV4_HEADER_SIZE, build_fu_payload, make_control_info};
use crate::ard::{ArdSessionBuilder, DummyVideoDecoder};

/// Payload from captured ARD AVC intra-frame data (AP packet containing VPS+SPS+PPS).
/// This sets `has_received_intra_frame` in the `VideoPacketBuffer` so subsequent frames can assemble.
/// NOTE: This payload contains a DecodingOrder field, so it must be used with `tiles_per_frame >= 2`
/// (which sets `is_decoding_order_present = true`).
// TODO: Reuse the constant in other files.
const SPS_PAYLOAD: &[u8] =
    include_bytes!("../../../../test_data/avc/frame_assemble/assemble_intra_frame/parity_payload_0.bin");

/// Sends an initial SPS/PPS (image description) AP packet through the video handler.
///
/// This is required before any frame can be fully assembled, because `VideoPacketBuffer`
/// rejects frame assembly with `NeedImageDescription` until it has received an intra-frame
/// (SPS or IMGDESC) packet.
///
/// Returns the sequence_id and frame_sequence_number used (both are 1), so callers can
/// continue numbering from 2.
/// The default decoding order value embedded in the SPS_PAYLOAD binary (bytes 2-3, big-endian).
const SPS_DEFAULT_DECODING_ORDER: u16 = 0x58AD;

fn send_initial_sps_frame(
    video_handler: &mut VideoReceiver<DummyVideoDecoder>,
    event_queue: &mut EventQueue,
    remote_ssrc: u32,
    packet_timestamp: u32,
    packet_arrival_time: OffsetDateTime,
) {
    let sps_payload = Bytes::from(SPS_PAYLOAD);
    let extension = make_control_info(1, 1).encode_vec().unwrap();
    let packet = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0001,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet: true,
        network_packet_size: RTP_AND_UDP_IPV4_HEADER_SIZE + sps_payload.len(),
        is_audio_duplicate: false,
        payload: sps_payload,
        extension: Bytes::from(extension),
    };

    video_handler
        .handle(
            event_queue,
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();
}

/// Sends initial SPS/PPS frames for all streams (one per tile).
/// With `tiles_per_frame = 4`, SSRCs are `remote_ssrc`, `remote_ssrc + 1`, ..., `remote_ssrc + 3`.
/// Each stream gets an incrementing decoding order starting from `SPS_DEFAULT_DECODING_ORDER`.
fn send_initial_sps_frames_for_all_streams(
    video_handler: &mut VideoReceiver<DummyVideoDecoder>,
    event_queue: &mut EventQueue,
    remote_ssrc: u32,
    tiles_per_frame: u8,
    packet_timestamp: u32,
    packet_arrival_time: OffsetDateTime,
) {
    for i in 0..tiles_per_frame {
        let decoding_order = SPS_DEFAULT_DECODING_ORDER + u16::from(i);
        let frame_sequence_number = u16::from(i + 1);

        // Patch the DecodingOrder field (bytes 2-3, big-endian u16) in the SPS payload.
        let mut sps_bytes = SPS_PAYLOAD.to_vec();
        sps_bytes[2..4].copy_from_slice(&decoding_order.to_be_bytes());
        let sps_payload = Bytes::from(sps_bytes);

        let extension = make_control_info(1, frame_sequence_number).encode_vec().unwrap();
        let packet = AvcRtpPacket {
            end_of_frame: true,
            ssrc: remote_ssrc + u32::from(i),
            payload_type: 0x64,
            sequence_id: u16::from(i + 1),
            packet_timestamp,
            packet_arrival_time,
            is_first_packet: i == 0,
            network_packet_size: RTP_AND_UDP_IPV4_HEADER_SIZE + sps_payload.len(),
            is_audio_duplicate: false,
            payload: sps_payload,
            extension: Bytes::from(extension),
        };

        video_handler
            .handle(
                event_queue,
                packet,
                &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
            )
            .unwrap();
    }
}

/// Single-packet complete frame triggers `assemble_and_enqueue_frame`
/// and updates `last_scheduled_frame_timestamp`.
#[test]
fn single_packet_complete_frame_updates_last_scheduled_frame_timestamp() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_timestamp = 0x0001_0000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // Send initial SPS frame to set up `has_received_intra_frame`
    send_initial_sps_frame(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        packet_timestamp - 0x1000,
        packet_arrival_time,
    );

    let extension = make_control_info(1, 2).encode_vec().unwrap();
    let packet = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, 0x58AF, 0xAA),
        extension: Bytes::from(extension),
    };

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    assert_eq!(video_handler.last_scheduled_frame_timestamp(), packet_timestamp);
    assert_eq!(video_handler.late_frames_scheduled_count(), 0);
}

/// When a frame timestamp decreases (small backward jump detected),
/// `late_frames_scheduled_count` is incremented.
#[test]
fn late_frame_increments_count() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // First frame: an SPS/PPS (image description) AP packet at a high timestamp.
    // This sets `has_received_intra_frame` in the buffer so subsequent frames can assemble.
    let first_timestamp = 0xFFFF_FF00;
    let sps_payload = Bytes::from_static(SPS_PAYLOAD);
    let extension = make_control_info(1, 1).encode_vec().unwrap();
    let packet1 = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0001,
        packet_timestamp: first_timestamp,
        packet_arrival_time,
        is_first_packet: true,
        network_packet_size: RTP_AND_UDP_IPV4_HEADER_SIZE + sps_payload.len(),
        is_audio_duplicate: false,
        payload: sps_payload,
        extension: Bytes::from(extension),
    };

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet1,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    assert_eq!(video_handler.last_scheduled_frame_timestamp(), first_timestamp);
    assert_eq!(video_handler.late_frames_scheduled_count(), 0);

    // Second frame with a lower timestamp (late frame).
    // Uses a regular FU payload; assembly succeeds because the buffer now has `has_received_intra_frame`.
    let second_timestamp = 0x0000_0100;
    let extension2 = make_control_info(1, 2).encode_vec().unwrap();
    let packet2 = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp: second_timestamp,
        packet_arrival_time: packet_arrival_time + Duration::milliseconds(100),
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, 0x58AE, 0xBB),
        extension: Bytes::from(extension2),
    };

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet2,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    assert_eq!(video_handler.last_scheduled_frame_timestamp(), second_timestamp);
    assert_eq!(video_handler.late_frames_scheduled_count(), 1);
}

/// When frames are assembled in order (ascending timestamps), late frame count stays at 0.
#[test]
fn no_late_frames_for_ascending_timestamps() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // Send initial SPS frame to set up `has_received_intra_frame`
    send_initial_sps_frame(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        0x0500,
        packet_arrival_time,
    );

    let timestamps = [0x1000, 0x2000, 0x3000];
    for (&ts, i) in timestamps.iter().zip(0u16..) {
        let extension = make_control_info(1, i + 2).encode_vec().unwrap();
        let packet = AvcRtpPacket {
            end_of_frame: true,
            ssrc: remote_ssrc,
            payload_type: 0x64,
            sequence_id: i + 2,
            packet_timestamp: ts,
            packet_arrival_time: packet_arrival_time + Duration::milliseconds(i64::from(i) * 100),
            is_first_packet: false,
            network_packet_size: 100,
            is_audio_duplicate: false,
            payload: build_fu_payload(true, true, 0x58AE + i, 0xCC),
            extension: Bytes::from(extension),
        };
        video_handler
            .handle(
                &mut EventQueue::default(),
                packet,
                &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
            )
            .unwrap();
    }

    assert_eq!(video_handler.last_scheduled_frame_timestamp(), 0x3000);
    assert_eq!(video_handler.late_frames_scheduled_count(), 0);
}

/// Multi-tile frame assembly updates `expected_decoding_order` and `refresh_frame_count`.
#[test]
fn multi_tile_frame_updates_expected_decoding_order() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_timestamp = 0x0001_0000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // Send initial SPS frame to set up `has_received_intra_frame`
    send_initial_sps_frame(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        packet_timestamp - 0x1000,
        packet_arrival_time,
    );

    let decoding_order: u16 = SPS_DEFAULT_DECODING_ORDER + 1;
    let extension = make_control_info(1, 2).encode_vec().unwrap();
    let packet = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, decoding_order, 0xAA),
        extension: Bytes::from(extension),
    };

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // After second refresh frame with tiles_per_frame=4, refresh_frame_count should be 2
    // (one from SPS frame, one from this frame) and expected_decoding_order should be set.
    assert_eq!(video_handler.refresh_frame_count(), 2);
    assert_eq!(video_handler.expected_decoding_order(), decoding_order + 1);
    // Not yet valid because refresh_frame_count (2) != tiles_per_frame (4)
    assert!(!video_handler.is_expected_decoding_order_valid());
}

/// Frame erasure detection: when frame_sequence_number jumps by more than 1,
/// frame_erasures_count is incremented.
#[test]
fn frame_erasure_detection() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // Send initial SPS frame for each of the 4 streams (tiles_per_frame=4).
    send_initial_sps_frames_for_all_streams(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        4,
        0x0500,
        packet_arrival_time,
    );

    assert!(video_handler.is_expected_decoding_order_valid());
    assert!(video_handler.look_for_frame_erasures());

    // Frame 2 (sequence_id continues from SPS frame)
    let extension1 = make_control_info(1, 5).encode_vec().unwrap();
    let packet1 = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp: 0x1000,
        packet_arrival_time,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, SPS_DEFAULT_DECODING_ORDER + 4, 0xAA),
        extension: Bytes::from(extension1),
    };

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet1,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    assert_eq!(video_handler.last_frame_sequence_number(), 5);
    assert_eq!(video_handler.frame_erasures_count(), 0);

    // Frame 8 (skipping frames 6 and 7)
    let extension2 = make_control_info(1, 8).encode_vec().unwrap();
    let packet2 = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0003,
        packet_timestamp: 0x2000,
        packet_arrival_time: packet_arrival_time + Duration::milliseconds(100),
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, SPS_DEFAULT_DECODING_ORDER + 5, 0xBB),
        extension: Bytes::from(extension2),
    };

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet2,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    assert_eq!(video_handler.last_frame_sequence_number(), 8);
    assert!(video_handler.look_for_frame_erasures());
    // Erasure count = frame_sequence_number_diff - 1 = (8 - 5) - 1 = 2
    assert_eq!(video_handler.frame_erasures_count(), 2);
}

/// Consecutive frames (no gap in frame_sequence_number) produce zero erasures.
#[test]
fn no_frame_erasure_for_consecutive_frames() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock))
    .with_live_playout_timestamp_update(false);

    // Send initial SPS frame for each of the 4 streams (tiles_per_frame=4).
    // After 4 SPS frames with consecutive DONs (0x58AD..0x58B0), `is_expected_decoding_order_valid`
    // becomes true and `expected_decoding_order` = 0x58B1.
    send_initial_sps_frames_for_all_streams(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        4,
        0x0500,
        packet_arrival_time,
    );

    assert!(video_handler.is_expected_decoding_order_valid());
    assert!(video_handler.look_for_frame_erasures());

    // Send frames 5..=9 (consecutive frame_sequence_numbers, starting after 4 SPS frames).
    // DONs continue naturally from SPS: 0x58B1, 0x58B2, 0x58B3, 0x58B4, 0x58B5.
    let last_decoding_order = SPS_DEFAULT_DECODING_ORDER + 9 - 1;
    for i in 5..=9u16 {
        let extension = make_control_info(1, i).encode_vec().unwrap();
        let decoding_order = SPS_DEFAULT_DECODING_ORDER + i - 1;
        let packet = AvcRtpPacket {
            end_of_frame: true,
            ssrc: remote_ssrc,
            payload_type: 0x64,
            sequence_id: i,
            packet_timestamp: u32::from(i) * 0x1000,
            packet_arrival_time: packet_arrival_time + Duration::milliseconds(i64::from(i) * 100),
            is_first_packet: false,
            network_packet_size: 100,
            is_audio_duplicate: false,
            payload: build_fu_payload(true, true, decoding_order, 0xCC),
            extension: Bytes::from(extension),
        };
        video_handler
            .handle(
                &mut EventQueue::default(),
                packet,
                &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
            )
            .unwrap();
    }

    assert_eq!(video_handler.last_frame_sequence_number(), 9);
    assert!(video_handler.look_for_frame_erasures());
    assert_eq!(video_handler.frame_erasures_count(), 0);
    assert!(video_handler.is_expected_decoding_order_valid());
    assert_eq!(video_handler.expected_decoding_order(), last_decoding_order + 1);
    assert_eq!(video_handler.refresh_frame_count(), 4);
}

#[test]
fn enqueue_frame_with_old_decoding_order() {
    let tiles_per_frame = TilesPerFrame::new(4).unwrap();
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let (mut session, _) = ArdSessionBuilder::new().build();

    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // Send initial SPS frame for each of the 4 streams (tiles_per_frame=4).
    // After 4 SPS frames with consecutive DONs (0x58AD..0x58B0), `is_expected_decoding_order_valid`
    // becomes true and `expected_decoding_order` = 0x58B1.
    send_initial_sps_frames_for_all_streams(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        4,
        0x0500,
        packet_arrival_time,
    );

    let expected_decoding_order = SPS_DEFAULT_DECODING_ORDER + 4;
    assert!(video_handler.is_expected_decoding_order_valid());
    assert_eq!(video_handler.expected_decoding_order(), expected_decoding_order);
    assert_eq!(video_handler.refresh_frame_count(), 4);

    let extension = make_control_info(1, 2).encode_vec().unwrap();
    let packet = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp: 0x0001_0000,
        packet_arrival_time,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, SPS_DEFAULT_DECODING_ORDER, 0xAA),
        extension: Bytes::from(extension),
    };

    video_handler
        .handle(
            &mut session.ctx_mut().event_queue,
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    assert!(video_handler.is_expected_decoding_order_valid());
    assert_eq!(video_handler.expected_decoding_order(), expected_decoding_order);
    assert_eq!(video_handler.refresh_frame_count(), 4);
}

/// Multi-packet frame (two FU fragments) is assembled correctly and
/// last_scheduled_frame_timestamp is updated.
#[test]
fn multi_packet_complete_frame_assembled() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_timestamp = 0x0005_0000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // Send initial SPS frame to set up `has_received_intra_frame`
    send_initial_sps_frame(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        packet_timestamp - 0x1000,
        packet_arrival_time,
    );

    let extension = make_control_info(2, 2).encode_vec().unwrap();

    // First fragment
    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, false, 0x58AF, 0xAA),
        extension: Bytes::from(extension.clone()),
    };

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet1,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // Frame not yet assembled (incomplete)
    // last_scheduled_frame_timestamp is set from SPS frame
    let sps_timestamp = packet_timestamp - 0x1000;
    assert_eq!(video_handler.last_scheduled_frame_timestamp(), sps_timestamp);

    // Second fragment (completes the frame)
    let packet2 = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0003,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time + Duration::milliseconds(10),
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(false, true, 0x58AF, 0xBB),
        extension: Bytes::from(extension),
    };

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet2,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // Now the frame should be assembled
    assert_eq!(video_handler.last_scheduled_frame_timestamp(), packet_timestamp);
    assert_eq!(video_handler.last_frame_sequence_number(), 2);
}

/// Multiple consecutive complete frames: each updates last_scheduled_frame_timestamp.
#[test]
fn multiple_frames_assembled_in_sequence() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // Send initial SPS frame to set up `has_received_intra_frame`
    send_initial_sps_frame(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        0x0500,
        packet_arrival_time,
    );

    let frame_timestamps = [0x1000u32, 0x2000, 0x3000, 0x4000];

    for (&ts, i) in frame_timestamps.iter().zip(0u16..) {
        let frame_seq = i + 2;
        let extension = make_control_info(1, frame_seq).encode_vec().unwrap();
        let packet = AvcRtpPacket {
            end_of_frame: true,
            ssrc: remote_ssrc,
            payload_type: 0x64,
            sequence_id: frame_seq,
            packet_timestamp: ts,
            packet_arrival_time: packet_arrival_time + Duration::milliseconds(i64::from(i) * 50),
            is_first_packet: false,
            network_packet_size: 100,
            is_audio_duplicate: false,
            payload: build_fu_payload(true, true, 0x58AE + frame_seq, 0xDD),
            extension: Bytes::from(extension),
        };
        video_handler
            .handle(
                &mut EventQueue::default(),
                packet,
                &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
            )
            .unwrap();

        assert_eq!(video_handler.last_scheduled_frame_timestamp(), ts);
        assert_eq!(video_handler.last_frame_sequence_number(), frame_seq);
    }

    assert_eq!(video_handler.late_frames_scheduled_count(), 0);
    assert_eq!(video_handler.frame_erasures_count(), 0);
}

/// When a frame cannot be scheduled (incomplete), `assemble_and_enqueue_frame` is not called
/// and `last_scheduled_frame_timestamp` remains unchanged.
#[test]
fn incomplete_frame_does_not_trigger_assembly() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_timestamp = 0x0005_0000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // Send initial SPS frame to set up `has_received_intra_frame`
    let sps_timestamp = packet_timestamp - 0x1000;
    send_initial_sps_frame(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        sps_timestamp,
        packet_arrival_time,
    );

    // Send a packet that expects 2 packets total, but only send 1 without end_of_frame
    let extension = make_control_info(2, 2).encode_vec().unwrap();
    let packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, false, 0x58AF, 0xAA),
        extension: Bytes::from(extension),
    };

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // Frame is not assembled, timestamp stays at the SPS frame's timestamp
    assert_eq!(video_handler.last_scheduled_frame_timestamp(), sps_timestamp);
}

/// Picture loss during `get_next_frame` triggers a FIR when frame is past-incomplete.
/// This test sets up a scenario where `schedule_past_incomplete_frame` can fire.
#[test]
fn past_incomplete_frame_resets_expected_decoding_order() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let first_arrival = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);
    let playout_rtp_timestamp = 0x0010_0000;

    let clock = MockClock::new(first_arrival);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock.clone()))
    .with_expected_decoding_order(50)
    .with_is_expected_decoding_order_valid(true)
    .with_playout_rtp_timestamp(playout_rtp_timestamp)
    .with_last_success_show_frame_handling_time(Some(first_arrival));

    // Send first frame (incomplete - expects 2 packets, only send 1) at an old timestamp
    let old_timestamp = playout_rtp_timestamp - 100_000;
    let extension1 = make_control_info(2, 1).encode_vec().unwrap();
    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0001,
        packet_timestamp: old_timestamp,
        packet_arrival_time: first_arrival,
        is_first_packet: true,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, 50, 0xAA),
        extension: Bytes::from(extension1.clone()),
    };
    video_handler
        .handle(
            &mut EventQueue::default(),
            packet1,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // Now send a new frame at a newer timestamp that should trigger scheduling
    // of the past incomplete frame. The past_incomplete_frame scheduling only triggers
    // if current packet timestamp is newer and past frame was incomplete (end_of_frame was false).
    let new_timestamp = playout_rtp_timestamp + 1;
    let second_arrival = first_arrival + Duration::seconds(1);
    clock.update_time(second_arrival);

    let extension2 = make_control_info(1, 2).encode_vec().unwrap();
    let packet2 = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp: new_timestamp,
        packet_arrival_time: second_arrival,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, 51, 0xBB),
        extension: Bytes::from(extension2),
    };

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet2,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    let packet3 = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0001,
        packet_timestamp: old_timestamp,
        packet_arrival_time: first_arrival,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, 50, 0xAA),
        extension: Bytes::from(extension1),
    };
    video_handler
        .handle(
            &mut EventQueue::default(),
            packet3,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // After past incomplete frame is assembled, expected_decoding_order is reset.
    // The reset happens because `assembling_past_incomplete_frame` triggers
    // `reset_expected_decoding_order`.
    assert!(!video_handler.is_expected_decoding_order_valid());
    assert_eq!(video_handler.refresh_frame_count(), 0);
}

/// When a frame is assembled with picture loss (incomplete past frame), a FIR is sent.
/// This verifies that `total_fir_count` is incremented and an `ArdAvcVideoRtcpResponse` event
/// is enqueued.
#[test]
fn fir_sent_on_picture_loss_during_assembly() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let first_arrival = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);
    let playout_rtp_timestamp = 0x0010_0000;

    let clock = MockClock::new(first_arrival);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock.clone()))
    .with_live_playout_timestamp_update(false);

    // Send SPS frame so `has_received_intra_frame` and `seen_intra_frame` are set.
    // Without these, `picture_loss` would remain false even when assembly fails.
    let sps_timestamp = playout_rtp_timestamp - 20_000;
    send_initial_sps_frame(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        sps_timestamp,
        first_arrival,
    );

    // Configure state so that scheduling logic works correctly.
    video_handler = video_handler
        .with_expected_decoding_order(0x58AF)
        .with_is_expected_decoding_order_valid(true)
        .with_playout_rtp_timestamp(playout_rtp_timestamp)
        .with_last_success_show_frame_handling_time(Some(first_arrival));

    assert_eq!(video_handler.total_fir_count(), 0);

    // Send an incomplete frame (expects 2 packets, only send 1 without end_of_frame)
    // at a timestamp slightly older than playout. The missed_playout_delta must be ≤ 0.5s
    // (i.e., diff ≤ 12000 RTP ticks at 24kHz) for the frame to be force-scheduled rather
    // than discarded.
    let old_timestamp = playout_rtp_timestamp - 5_000;
    let extension1 = make_control_info(2, 2).encode_vec().unwrap();
    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp: old_timestamp,
        packet_arrival_time: first_arrival,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, 0x58AF, 0xAA),
        extension: Bytes::from(extension1),
    };
    video_handler
        .handle(
            &mut EventQueue::default(),
            packet1,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // No FIR sent yet - frame was not assembled.
    assert_eq!(video_handler.total_fir_count(), 0);

    // Send a newer frame that triggers scheduling. The newer frame's timestamp is
    // past the playout point, which causes the buffer to pick the incomplete frame
    // from `incompleted_frames_list` and attempt assembly. Assembly fails because
    // the frame is missing its second packet → `picture_loss = true` → FIR is sent.
    let new_timestamp = playout_rtp_timestamp + 1;
    let second_arrival = first_arrival + Duration::seconds(1);
    clock.update_time(second_arrival);

    let mut event_queue = EventQueue::default();
    let extension2 = make_control_info(1, 3).encode_vec().unwrap();
    let packet2 = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0003,
        packet_timestamp: new_timestamp,
        packet_arrival_time: second_arrival,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, 0x58B0, 0xBB),
        extension: Bytes::from(extension2),
    };

    video_handler
        .handle(
            &mut event_queue,
            packet2,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // FIR should have been sent due to picture loss during incomplete frame assembly.
    assert_eq!(video_handler.total_fir_count(), 1);

    // Verify an RTCP FIR event was enqueued.
    let events: Vec<_> = event_queue.inspect().collect();
    assert!(
        events.iter().any(|ev| {
            if let SessionEvent::Custom(ext) = ev {
                ext.downcast_ref::<ArdAvcEvent>()
                    .is_some_and(|e| matches!(e, ArdAvcEvent::ArdAvcVideoRtcpResponse(_)))
            } else {
                false
            }
        }),
        "Expected an ArdAvcVideoRtcpResponse (FIR) event in the queue"
    );
}

/// When `enqueue_frames_to_jitter_buffer` is true and the current jitter buffer size
/// is non-zero (previously set), assembling a frame triggers the jitter stats update
/// (target=0 != previous=non-zero), incrementing `count_of_jitter_buffer_changes`
/// and updating `time_weighted_jitter_sum`.
#[test]
fn jitter_stats_updated_when_target_differs_from_current() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_timestamp = 0x0001_0000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // Send initial SPS frame
    send_initial_sps_frame(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        packet_timestamp - 0x1000,
        packet_arrival_time,
    );

    // Simulate a previous jitter buffer size of 5 (non-zero).
    // Since `get_target_jitter_queue_size()` always returns 0, the next frame assembly
    // will detect previous(5) != target(0) and update stats.
    video_handler = video_handler.with_current_jitter_buffer_size(5);

    let extension = make_control_info(1, 2).encode_vec().unwrap();
    let packet = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, 0x58AF, 0xAA),
        extension: Bytes::from(extension),
    };

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // After assembly: previous = current(5), target = 0, previous(5) != target(0) → update
    assert_eq!(video_handler.current_jitter_buffer_size(), 0);
    assert_eq!(video_handler.previous_jitter_buffer_size(), 5);
    assert_eq!(video_handler.count_of_jitter_buffer_changes(), 1);

    // time_weighted_jitter_sum = elapsed_since_last_update * previous_jitter_buffer_size
    // elapsed_since_last_update = packet_arrival_time(10s) - last_jitter_size_update_time(UNIX_EPOCH) = 10s
    // time_weighted_jitter_sum = 10_000_000 (microseconds) * 5 = 50_000_000
    assert_eq!(video_handler.time_weighted_jitter_sum(), 50_000_000);

    // target(0) == 0 && previous(5) != 0 → time_entering_low_latency is updated
    // time_entering_low_latency += 10 seconds
    assert_eq!(video_handler.time_entering_low_latency(), Duration::seconds(10));

    // last_jitter_size_update_time is updated to time_now
    assert_eq!(video_handler.last_jitter_size_update_time(), packet_arrival_time);
}

/// When `enqueue_frames_to_jitter_buffer` is false, jitter stats are not updated
/// even when current_jitter_buffer_size differs from target.
#[test]
fn jitter_stats_not_updated_when_enqueue_disabled() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_timestamp = 0x0001_0000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // Send initial SPS frame
    send_initial_sps_frame(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        packet_timestamp - 0x1000,
        packet_arrival_time,
    );

    // Set a non-zero current size and disable jitter buffer enqueue
    video_handler = video_handler
        .with_current_jitter_buffer_size(5)
        .with_enqueue_frames_to_jitter_buffer(false);

    let extension = make_control_info(1, 2).encode_vec().unwrap();
    let packet = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, 0x58AF, 0xAA),
        extension: Bytes::from(extension),
    };

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // Jitter stats should NOT be updated because enqueue_frames_to_jitter_buffer is false
    assert_eq!(video_handler.current_jitter_buffer_size(), 5); // unchanged
    assert_eq!(video_handler.count_of_jitter_buffer_changes(), 0);
    assert_eq!(video_handler.time_weighted_jitter_sum(), 0);
    assert_eq!(video_handler.time_entering_low_latency(), Duration::ZERO);
}

/// `time_entering_low_latency` accumulates across multiple transitions from non-zero
/// to zero jitter buffer size.
#[test]
fn jitter_stats_low_latency_accumulates_across_multiple_transitions() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_timestamp = 0x0001_0000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock.clone()));

    // Send initial SPS frame
    send_initial_sps_frame(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        packet_timestamp - 0x1000,
        packet_arrival_time,
    );

    // First transition: current=3 → target=0
    video_handler = video_handler.with_current_jitter_buffer_size(3);

    let extension = make_control_info(1, 2).encode_vec().unwrap();
    let packet = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, 0x58AF, 0xAA),
        extension: Bytes::from(extension),
    };
    video_handler
        .handle(
            &mut EventQueue::default(),
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // First transition recorded: elapsed = 10s, previous = 3
    assert_eq!(video_handler.count_of_jitter_buffer_changes(), 1);
    assert_eq!(video_handler.time_entering_low_latency(), Duration::seconds(10));

    // Second transition: set current=7, advance clock, send another frame
    video_handler = video_handler.with_current_jitter_buffer_size(7);
    let second_arrival = packet_arrival_time + Duration::seconds(5);
    clock.update_time(second_arrival);

    let extension2 = make_control_info(1, 3).encode_vec().unwrap();
    let packet2 = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0003,
        packet_timestamp: packet_timestamp + 0x1000,
        packet_arrival_time: second_arrival,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, 0x58B0, 0xBB),
        extension: Bytes::from(extension2),
    };
    video_handler
        .handle(
            &mut EventQueue::default(),
            packet2,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // Second transition: elapsed since last update = 5s, previous = 7
    // time_entering_low_latency accumulates: 10s + 5s = 15s
    assert_eq!(video_handler.count_of_jitter_buffer_changes(), 2);
    assert_eq!(video_handler.time_entering_low_latency(), Duration::seconds(15));

    // time_weighted_jitter_sum = 10s * 3 + 5s * 7 = 30_000_000 + 35_000_000 = 65_000_000
    assert_eq!(video_handler.time_weighted_jitter_sum(), 65_000_000);
}

/// When `current_jitter_buffer_size` is non-zero and target is also non-zero (same value),
/// no stats update occurs. Since `get_target_jitter_queue_size()` always returns 0, we verify
/// that when current is already 0 (matching target), repeated frames don't trigger updates.
#[test]
fn jitter_stats_no_change_when_target_equals_current() {
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_timestamp = 0x0001_0000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);

    let clock = MockClock::new(packet_arrival_time);
    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // Send initial SPS frame
    send_initial_sps_frame(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        packet_timestamp - 0x1000,
        packet_arrival_time,
    );

    // Both current and target are 0, so previous will become 0, and target is 0.
    // No update. Send two frames to confirm it stays at 0.
    for i in 0..3u16 {
        let extension = make_control_info(1, i + 2).encode_vec().unwrap();
        let packet = AvcRtpPacket {
            end_of_frame: true,
            ssrc: remote_ssrc,
            payload_type: 0x64,
            sequence_id: i + 2,
            packet_timestamp: packet_timestamp + u32::from(i) * 0x1000,
            packet_arrival_time: packet_arrival_time + Duration::milliseconds(i64::from(i) * 100),
            is_first_packet: false,
            network_packet_size: 100,
            is_audio_duplicate: false,
            payload: build_fu_payload(true, true, 0x58AF + i, 0xCC),
            extension: Bytes::from(extension),
        };
        video_handler
            .handle(
                &mut EventQueue::default(),
                packet,
                &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
            )
            .unwrap();
    }

    // No changes because previous always equals target (both 0)
    assert_eq!(video_handler.count_of_jitter_buffer_changes(), 0);
    assert_eq!(video_handler.time_weighted_jitter_sum(), 0);
    assert_eq!(video_handler.time_entering_low_latency(), Duration::ZERO);
}

/// When `enqueue_for_decode` is called with `is_expected_decoding_order_valid = false`
/// and the sample buffer is NOT a refresh frame, the function returns
/// `Err(ExpectedDecodingOrderIsInvalid)` and a decoder refresh (FIR) is triggered.
#[test]
fn decoder_refresh_on_invalid_decoding_order_non_refresh_frame() {
    let tiles_per_frame = TilesPerFrame::new(4).unwrap();
    let remote_ssrc = 0x1000;
    let local_ssrc = 0x2000;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);
    let playout_rtp_timestamp = 0x0010_0000;

    let clock = MockClock::new(packet_arrival_time);
    let (mut session, _) = ArdSessionBuilder::new().build();

    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(clock));

    // Send initial SPS frame to set up `has_received_intra_frame`
    send_initial_sps_frame(
        &mut video_handler,
        &mut EventQueue::default(),
        remote_ssrc,
        playout_rtp_timestamp - 20_000,
        packet_arrival_time,
    );
    assert!(!video_handler.is_expected_decoding_order_valid());
    assert_eq!(video_handler.refresh_frame_count(), 1);
    assert_eq!(video_handler.total_fir_count(), 0);

    video_handler = video_handler.with_last_success_show_frame_handling_time(Some(packet_arrival_time));

    // Send a complete, non-refresh FU frame. This will:
    // 1. Be assembled successfully by the packet buffer.
    // 2. In `assemble_and_enqueue_for_decode`: since `!is_expected_decoding_order_valid`
    //    and `!is_refresh_frame`,  `refresh_frame_count` is 1, which != 4,
    //    so `is_expected_decoding_order_valid` stays false.
    // 3. In `enqueue_for_decode`: `!is_expected_decoding_order_valid && !is_refresh_frame`
    //    → returns Err(ExpectedDecodingOrderIsInvalid).
    // 4. Back in the caller: Err + tiles_per_frame >= 2 + !is_expected_decoding_order_valid
    //    → `decoder_needs_refresh` is called → FIR sent.
    let decoding_order = SPS_DEFAULT_DECODING_ORDER + 4;
    let extension = {
        VcMediaControlInfoFaceTimeVideo {
            version: 2,
            camera_status: 0x01,
            ltr_bits: 0x00, // Not bits, present so it's not an LTRP frame.
            ltr_timestamp: None,
            frame_info: Some(FrameInfo {
                total_packets_per_frame: 1,
                frame_sequence_number: 2,
            }),
            fec_data: None,
            probe_size: None,
        }
        .encode_vec()
        .unwrap()
    };

    let payload = {
        let mut payload = HevcHeader {
            nal_unit_type: HevcNalUnitType::FU,
            temporal_id: 0,
        }
        .encode_vec()
        .unwrap();
        payload.extend(
            FragmentationNalu {
                is_start: true,
                is_end: true,
                fragment_nalu: HevcNalUnitType::from_id(9).unwrap(),
            }
            .encode_vec()
            .unwrap(),
        );

        payload.extend(DecodingOrder { decoding_order }.encode_vec().unwrap());
        // B-slice, so it's not a refresh frame.
        // The actual content doesn't matter for this test, as long as it's not an IDR/I-slice.
        payload.extend([
            0xd0, 0x29, 0x4b, 0xe1, 0x0c, 0x63, 0x89, 0x50, 0xf9, 0x82, 0x90, 0xa2, 0xe9, 0x4d,
        ]);

        Bytes::from(payload)
    };

    let packet = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0002,
        packet_timestamp: playout_rtp_timestamp + 1,
        packet_arrival_time,
        is_first_packet: false,
        network_packet_size: 100,
        is_audio_duplicate: false,
        payload,
        extension: Bytes::from(extension),
    };

    video_handler
        .handle(
            &mut session.ctx_mut().event_queue,
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // A FIR was sent due to decoder refresh.
    assert_eq!(video_handler.total_fir_count(), 1);

    // `is_expected_decoding_order_valid` is reset again by `decoder_needs_refresh`
    // (which calls `reset_expected_decoding_order`).
    assert!(!video_handler.is_expected_decoding_order_valid());
    assert_eq!(video_handler.stalls_count(), 1);

    // Verify an RTCP FIR event was enqueued.
    let events: Vec<_> = session.ctx_mut().event_queue.inspect().collect();
    assert!(
        events.iter().any(|ev| {
            if let SessionEvent::Custom(ext) = ev {
                ext.downcast_ref::<ArdAvcEvent>()
                    .is_some_and(|e| matches!(e, ArdAvcEvent::ArdAvcVideoRtcpResponse(_)))
            } else {
                false
            }
        }),
        "Expected an ArdAvcVideoRtcpResponse event for decoder refresh FIR"
    );
}
