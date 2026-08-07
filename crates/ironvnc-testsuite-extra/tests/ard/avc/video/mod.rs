use bytes::Bytes;
use ironard_avc_impl::{AvcRtpPacket, FrameType, ReadFrameSliceMetadata, VideoReceiver, read_frame_slice};
use ironard_avc_pdu::{
    DecodingOrder, FragmentationNalu, FrameInfo, HevcHeader, HevcNalUnitType, TilesPerFrame,
    VcMediaControlInfoFaceTimeVideo, VideoStreamConfiguration,
};
use ironvnc_core::Encode as _;
use ironvnc_graphics::{COLOR_DARK, Framebuffer, PixelLayout};
use ironvnc_session::EventQueue;
use ironvnc_testsuite_extra::mock::MockClock;
use rstest::rstest;
use time::{Duration, OffsetDateTime};

use crate::ard::avc::media_session::get_rtcp_packet_bytes_from_session_events;
use crate::ard::{ArdSessionBuilder, DummyVideoDecoder};

mod assemble_and_enqueue_frame;
mod frame;
mod frame_schedule;
mod hevc;
mod video_packet_buffer;

const RTP_AND_UDP_IPV4_HEADER_SIZE: usize = 12 /* RTP header */ + 28 /* UDP (8) + IPv4 (20) */;

fn build_fu_payload(is_start: bool, is_end: bool, decoding_order: u16, marker: u8) -> Bytes {
    let mut payload = HevcHeader {
        nal_unit_type: HevcNalUnitType::FU,
        temporal_id: 0,
    }
    .encode_vec()
    .unwrap();
    payload.extend(
        FragmentationNalu {
            is_start,
            is_end,
            fragment_nalu: HevcNalUnitType::VPS,
        }
        .encode_vec()
        .unwrap(),
    );
    payload.extend(DecodingOrder { decoding_order }.encode_vec().unwrap());
    payload.push(marker);

    Bytes::from(payload)
}

fn make_control_info(total_packets_per_frame: u16, frame_sequence_number: u16) -> VcMediaControlInfoFaceTimeVideo {
    VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: 0x01,
        ltr_bits: 0x01,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame,
            frame_sequence_number,
        }),
        fec_data: None,
        probe_size: None,
    }
}

#[test]
fn two_packets() {
    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH + Duration::hours(10);
    let packet_arrival_time2 = packet_arrival_time1 + Duration::new(1, 0);

    let packet_timestamp = 0x61F30;
    let remote_ssrc = 0x318DACF8;
    let payload_type = 0x64;
    let sequence_id1 = 0x268A;
    let sequence_id2 = 0x268B;

    let payload = Bytes::from_static(&[
        0x62, 0x01, 0x81, 0xb1, 0xc7, 0xd7, 0x72, 0x02, 0x1a, 0xba, 0xa4, 0x20, 0x82, 0x08, 0x20, 0x86, 0x20, 0x42,
        0xc2, 0x22, 0x07, 0x09, 0x47, 0x07, 0x08, 0x08, 0x49, 0x0a, 0x50, 0x93, 0x91, 0x1b, 0x65, 0x7e, 0x65, 0x9f,
        0x20, 0xfa, 0x9d, 0x14, 0x00, 0x34, 0x9b, 0xb5, 0xe9, 0x1e, 0x07, 0xe9, 0x64, 0xbf, 0x9c, 0x88, 0xf6, 0x1a,
        0x25, 0x31, 0x76, 0x92, 0x02, 0xd1, 0x2e, 0x5e, 0x88, 0x35, 0xbe, 0x90, 0xc9, 0x99, 0xe1, 0xa0, 0x20, 0x85,
        0x16, 0xcd, 0xfc, 0x81, 0xe9, 0x75, 0xf5, 0xa5, 0x62, 0x8c, 0x1d, 0xcb, 0x11, 0xf4, 0x2a, 0xe9, 0x08, 0x08,
        0x7d, 0x99, 0x9a, 0x1e, 0x30, 0xcc, 0xbe, 0x7e, 0x29, 0xdd, 0x8a, 0xd3, 0x0c, 0xb3, 0xbd, 0xb2, 0x9e, 0x70,
        0xd2, 0xb1, 0xa5, 0x9e, 0x3f, 0x5f, 0xfa, 0x06, 0x40, 0x5a, 0xd2, 0x84, 0x0f, 0xd2, 0x6d, 0xdc, 0xb0, 0x73,
        0xaf, 0x6a, 0x54, 0x87, 0x0e, 0x05, 0x18, 0x87, 0x00, 0x6d, 0x7c, 0x0c, 0xa0, 0x04, 0x48, 0x48, 0x8e, 0xeb,
        0x68, 0xe1, 0xc9, 0x89, 0x50, 0x62, 0x3e, 0x2f, 0x4f, 0x88, 0xc0, 0xc7, 0x9f, 0x0e, 0xf3, 0x63, 0x14, 0x5b,
        0x00, 0x12, 0xb3, 0x23, 0x3d, 0x19, 0x86, 0xc2, 0x6b, 0x80, 0xc3, 0x0e, 0x19, 0xa3, 0xf8, 0x2d, 0x7d, 0x45,
        0x49, 0xa4, 0xd3, 0xa9, 0x95, 0xb5, 0xb8, 0xd4, 0xdc, 0x20, 0xb1, 0x1a, 0x71, 0x06, 0xd4, 0x00, 0x46, 0xd6,
        0xea, 0xcd, 0xaa, 0x54, 0x6b, 0xe3, 0x07, 0x40, 0xb4, 0x4a, 0x1a, 0x69, 0x87, 0xe1, 0x01, 0xc1, 0x36, 0x97,
        0x0a, 0xca, 0xf5, 0x3c, 0xe9, 0x3b, 0x87, 0x1e, 0x48, 0x94, 0xf8, 0x02, 0x3e, 0x02, 0x77, 0x15, 0xf3, 0xb3,
        0xed, 0x2b, 0x71, 0x22, 0x44, 0x2d, 0x63, 0x57, 0x72, 0xa1, 0x9c, 0xaf, 0x6f, 0x1c, 0x2c, 0x1d, 0xed, 0xda,
        0x1e, 0x7f, 0x4f, 0x0d, 0xdb, 0x88, 0x5b, 0x4b, 0x33, 0x64, 0x98, 0xc0, 0x0a, 0xb8, 0x46, 0xbb, 0x1f, 0x8b,
        0xf1, 0x3f, 0xf1, 0x5c, 0x58, 0xf9, 0x84, 0xef, 0xc1, 0xb1, 0x23, 0xa8, 0x11, 0x46, 0xd7, 0x44, 0xaf, 0xaa,
        0xf7, 0xdb, 0x4d, 0xf6, 0xa7, 0x75, 0x8a, 0x21, 0x7a, 0x7a, 0xc5, 0x82, 0x30, 0x80, 0x2e, 0x21, 0x6d, 0xdc,
        0x98, 0x80, 0x80, 0xef, 0x51, 0x40, 0x1e, 0xfd, 0x6d, 0xa1, 0x67, 0xc2, 0xc3, 0xa3, 0x71, 0xc8, 0x1b, 0xed,
        0xe9, 0x89, 0x0a, 0xab, 0xf1, 0x1a, 0xd4, 0xb5, 0x63, 0xcb, 0xd0, 0x56, 0xef, 0xcf, 0xec, 0x07, 0xbd, 0xd8,
        0xe4, 0xf0, 0xbe, 0xda, 0x58, 0x56, 0x19, 0xcf, 0x9f, 0x3f, 0x52, 0x14, 0xf6, 0xbd, 0xaa, 0x33, 0x2a, 0xf8,
        0x17, 0xec, 0x49, 0x49, 0x9f, 0x20, 0x17, 0xa1, 0xbf, 0xbd, 0x21, 0x0f, 0x30, 0x7e, 0xc0, 0x1a, 0x34, 0x25,
        0x16, 0x56, 0xcb, 0xb5, 0x9e, 0xc1, 0x91, 0x57, 0x6b, 0x92, 0x74, 0xd1, 0x24, 0x18, 0x53, 0x56, 0x21, 0x62,
        0xdf, 0x87, 0x0d, 0x69, 0xd9, 0x69, 0x47, 0xf0, 0xf5, 0xa1, 0x43, 0x69, 0x59, 0x21, 0x26, 0x4f, 0x78, 0x08,
        0x5f, 0x3b, 0x3d, 0xb9, 0xcb, 0x86, 0xd6, 0x06, 0x18, 0x33, 0x2d, 0x69, 0x3b, 0x7a, 0x95, 0xc8, 0x39, 0x5a,
        0xd6, 0x40, 0x88, 0xa8, 0x3c, 0xb2, 0x83, 0xc6, 0xf4, 0x00, 0xfc, 0x9e, 0xbf, 0x19, 0xf7, 0x29, 0x25, 0x30,
        0x84, 0xac, 0x02, 0x8e, 0x11, 0xc7, 0x10, 0xcc, 0xb1, 0xca, 0x49, 0x54, 0xfb, 0xda, 0x22, 0x2b, 0x8c, 0xe5,
        0x48, 0xa2, 0x3b, 0xb9, 0xdd, 0x8f, 0x57, 0xd7, 0xdb, 0x42, 0x95, 0x55, 0x93, 0xac, 0x98, 0x3f, 0x74, 0x87,
        0xe1, 0x5d, 0xb8, 0x06, 0x10, 0x15, 0x25, 0x3a, 0xfd, 0xd5, 0x8d, 0xf0, 0x26, 0xbc, 0xd6, 0xfe, 0xc7, 0x61,
        0xf5, 0x79, 0x5a, 0xfe, 0x01, 0x60, 0x94, 0x85, 0x99, 0x75, 0x8e, 0x6a, 0x2f, 0xf6, 0xb6, 0xe0, 0x7c, 0x0f,
        0xc8, 0x44, 0x0b, 0xb0, 0xa8, 0x88, 0xa6, 0xd6, 0x4f, 0xd4, 0x71, 0xcd, 0x7f, 0xd7, 0x44, 0x53, 0x99, 0xb0,
        0x40, 0x7a, 0x06, 0xeb, 0xb1, 0x3d, 0x80, 0x54, 0xe5, 0x56, 0xd0, 0xa8, 0xf2, 0x41, 0xb2, 0xbb, 0x54, 0x36,
        0x6f, 0x7e, 0x50, 0x4a, 0x1c, 0x9a, 0xa2, 0xb9, 0x79, 0xee, 0x6b, 0x11, 0xa8, 0x9f, 0x6c, 0x25, 0xd8, 0x84,
        0x9f, 0xf9, 0x04, 0x81, 0x4b, 0x75, 0x3f, 0xb0, 0x1e, 0xd4, 0xd2, 0xdb, 0x19, 0xfe, 0x38, 0x54, 0xdc, 0x63,
        0x23, 0x6f, 0x74, 0x57, 0x91, 0x4b, 0x03, 0xf0, 0xfc, 0x09, 0x5c, 0xee, 0x62, 0x6d, 0xab, 0x87, 0xee, 0x8c,
        0xdb, 0x41, 0xd4, 0xe6, 0xf6, 0xd5, 0xf2, 0x0e, 0x6c, 0xb3, 0xd9, 0x8a, 0x56, 0xe0, 0x50, 0xa4, 0xed, 0x05,
        0x44, 0xbc, 0x20, 0xaa, 0x63, 0x3d, 0x49, 0x1f, 0x64, 0x13, 0xba, 0x6b, 0x84, 0x33, 0xec, 0x01, 0x7b, 0xd1,
        0x4e, 0x34, 0xe3, 0x9c, 0x17, 0x18, 0x1b, 0xdb, 0x30, 0x0e, 0x38, 0xcc, 0x16, 0xa8, 0xb2, 0xc3, 0xc0, 0x3e,
        0x26, 0x90, 0xb5, 0xcb, 0xa7, 0x66, 0x82, 0x9d, 0x22, 0xa5, 0xfc, 0xe2, 0xff, 0xdb, 0x6c, 0x4a, 0x1c, 0x4c,
        0x61, 0xe3, 0xc3, 0xa7, 0x1b, 0x96, 0x9a, 0x76, 0xf6, 0x43, 0xfc, 0x97, 0xda, 0x41, 0x3a, 0x1e, 0xdd, 0x24,
        0x73, 0x13, 0x49, 0x25, 0xd6, 0x36, 0x37, 0x44, 0xa5, 0xb9, 0xf3, 0xde, 0x0d, 0xe1, 0x86, 0xf3, 0xfb, 0x15,
        0x50, 0xbe, 0x08, 0x6a, 0x27, 0x5c, 0x88, 0xe2, 0x92,
    ]);
    let extension = Bytes::from_static(&[0x93, 0x01, 0x00, 0x01, 0x00, 0x02, 0x4b, 0x3a]);
    let packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet: true,
        network_packet_size: 0x313,
        is_audio_duplicate: false,
        payload,
        extension,
    };

    let mut video_handler = VideoReceiver::new(
        0,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ltrp_enabled: true,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    );
    video_handler
        .handle(
            &mut EventQueue::default(),
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    let payload = Bytes::from_static(&[
        0x62, 0x01, 0x41, 0xb1, 0xc7, 0x57, 0xd1, 0xff, 0x2d, 0x35, 0x10, 0xe1, 0xd8, 0xd9, 0x4b, 0x5a, 0x9c, 0x37,
        0x32, 0x36, 0x0d, 0x51, 0xd9, 0x70, 0x8e, 0x2d, 0x04, 0xd8, 0x39, 0x01, 0x92, 0xb3, 0x2b, 0x7b, 0x81, 0xb9,
        0xb5, 0x13, 0x72, 0x44, 0x05, 0x4f, 0xc5, 0x2d, 0xff, 0xc7, 0x35, 0x97, 0x52, 0xea, 0x42, 0xad, 0x8e, 0x8f,
        0xcd, 0x52, 0xf0, 0xfd, 0x80, 0x7f, 0x31, 0x64, 0x1f, 0x30, 0xfd, 0x73, 0x20, 0xbf, 0xe6, 0x65, 0xf2, 0xc5,
        0xa6, 0x68, 0x10, 0xa5, 0x49, 0xbe, 0xb8, 0x96, 0xe1, 0x39, 0xa3, 0x90, 0xe0, 0xde, 0xe1, 0xed, 0x59, 0xde,
        0x45, 0x05, 0xb1, 0x82, 0x75, 0x62, 0xcb, 0xc2, 0x75, 0x27, 0x21, 0x39, 0x85, 0x10, 0x4b, 0x9a, 0xc6, 0x53,
        0xd6, 0x19, 0xa6, 0x7e, 0x76, 0x8c, 0xc4, 0xb3, 0xea, 0x1e, 0x50, 0xa7, 0xbf, 0x8c, 0x16, 0x39, 0x51, 0x6d,
        0x92, 0x5c, 0xb2, 0x49, 0xeb, 0x7c, 0xe8, 0x48, 0x02, 0x5d, 0x8d, 0x9f, 0x9a, 0xd6, 0x3b, 0x25, 0x7a, 0xb9,
        0x53, 0xd1, 0x66, 0x10, 0xeb, 0x99, 0x7a, 0xb8, 0xf6, 0xf0, 0x1e, 0xe4, 0x07, 0x43, 0xc9, 0x2c, 0xa0, 0x87,
        0x30, 0xcc, 0x43, 0xf1, 0xd7, 0x98, 0x5c, 0xb1, 0x8b, 0x08, 0x39, 0x76, 0x2b, 0x23, 0xfd, 0xcb, 0x51, 0xaf,
        0x80, 0x69, 0xb3, 0x15, 0x21, 0x3f, 0x3f, 0x5e, 0x88, 0xe7, 0xf8, 0x88, 0xb3, 0xa6, 0x7b, 0x1e, 0x86, 0x07,
        0x99, 0xbc, 0x97, 0xf8, 0x9d, 0x74, 0x00, 0x9e, 0xe4, 0xb7, 0x7e, 0xaa, 0xfe, 0x5e, 0xf4, 0x0f, 0x56, 0x80,
        0xba, 0x07, 0xbf, 0xed, 0xc0, 0x19, 0x9d, 0xf4, 0x83, 0x19, 0xfc, 0x47, 0xb6, 0x29, 0x18, 0xb6, 0x95, 0xf8,
        0x28, 0xad, 0x89, 0x50, 0x1a, 0xe0, 0xbd, 0xb0, 0x6a, 0xff, 0x7a, 0x57, 0x0a, 0x91, 0x9b, 0x33, 0xc2, 0x8e,
        0x02, 0x97, 0x4f, 0x84, 0x8f, 0x6d, 0x58, 0x36, 0x2e, 0x66, 0x1d, 0x65, 0x76, 0x64, 0xa3, 0x1d, 0x3b, 0xaa,
        0x51, 0x74, 0x06, 0xb2, 0x10, 0x16, 0x30, 0x3f, 0x8a, 0xb6, 0xab, 0xa6, 0x6d, 0x10, 0x11, 0xaa, 0x1d, 0x5c,
        0x4c, 0xf2, 0xba, 0x0e, 0x9b, 0xa4, 0x68, 0x09, 0xdf, 0x79, 0x2b, 0xb5, 0x5d, 0x8b, 0x09, 0x23, 0x7f, 0xac,
        0x0c, 0x99, 0x55, 0x11, 0x36, 0xcf, 0xb0, 0x6c, 0xf2, 0x4b, 0x14, 0x08, 0xf4, 0xe2, 0xf8, 0x4b, 0x19, 0xbb,
        0xf9, 0xe1, 0x11, 0x72, 0xc4, 0x40, 0x3c, 0x94, 0x94, 0x95, 0xa2, 0x3b, 0x76, 0xe2, 0xa7, 0x0d, 0x35, 0xab,
        0xb1, 0x2e, 0xbb, 0xb3, 0x0b, 0xd2, 0x10, 0xb9, 0x81, 0xa0, 0x85, 0x21, 0x76, 0xe3, 0xf3, 0xa4, 0x00, 0xdd,
        0xbd, 0xce, 0x5a, 0x91, 0x4b, 0x1d, 0x0e, 0x1a, 0x23, 0x87, 0x84, 0xdb, 0x4b, 0x18, 0xda, 0xc3, 0x1b, 0x8e,
        0xa1, 0x7e, 0x6c, 0x8a, 0x31, 0xd4, 0x89, 0x59, 0xaf, 0xdb, 0xf5, 0x24, 0xa9, 0xa9, 0x3f, 0x37, 0x8a, 0x1d,
        0x4a, 0x1d, 0xa7, 0xb2, 0xa8, 0x8c, 0x6a, 0xf5, 0x0a, 0x30, 0x45, 0xae, 0xf7, 0x39, 0xae, 0x06, 0x19, 0x2c,
        0x40, 0xbc, 0x71, 0xb0, 0x44, 0x83, 0xb0, 0xff, 0xd2, 0x49, 0x31, 0x90, 0xe0, 0x31, 0x49, 0xdd, 0x4d, 0x0f,
        0xc1, 0xc7, 0xa6, 0x37, 0x32, 0x74, 0xf1, 0xc8, 0x87, 0x32, 0x65, 0x36, 0xfc, 0x76, 0x9d, 0x1b, 0xc9, 0x43,
        0x81, 0x9c, 0x05, 0x60, 0x75, 0x51, 0x6c, 0x84, 0x6a, 0x42, 0x2f, 0xa4, 0x89, 0x58, 0x6b, 0x9e, 0xdc, 0xff,
        0x22, 0x30, 0xbd, 0x8d, 0x9a, 0xd5, 0x1c, 0x08, 0x0a, 0x66, 0xed, 0x2d, 0x15, 0x64, 0xd4, 0xe3, 0xd0, 0x81,
        0x74, 0x1a, 0xda, 0xe0, 0x0e, 0xda, 0x14, 0x0e, 0x82, 0x58, 0x4f, 0xf4, 0x87, 0x19, 0xd0, 0x0d, 0xba, 0xfe,
        0x43, 0xa1, 0xfd, 0x68, 0x02, 0xff, 0x30, 0x57, 0x6a, 0x96, 0xac, 0x89, 0xf7, 0x5d, 0x22, 0xb3, 0xa9, 0x09,
        0x92, 0x0b, 0x14, 0x53, 0x1c, 0x34, 0x93, 0xad, 0x59, 0x64, 0xb0, 0x83, 0xac, 0x09, 0xff, 0xad, 0x2d, 0x72,
        0x0e, 0xc1, 0xa0, 0xbc, 0xd1, 0xa9, 0xd3, 0x2a, 0xdd, 0xf7, 0x80, 0x65, 0xbe, 0x61, 0xfe, 0x49, 0x0b, 0xb1,
        0xf5, 0xc3, 0x5f, 0x77, 0xd5, 0x48, 0x6e, 0xb3, 0x0e, 0x13, 0xbd, 0xdb, 0x46, 0xd9, 0x58, 0xb5, 0xb7, 0xee,
        0xc7, 0x66, 0xe0, 0xcb, 0xbb, 0xf6, 0xda, 0xe3, 0x0a, 0x7b, 0x44, 0x51, 0xb0, 0x8e, 0x4e, 0xe3, 0x4e, 0xfe,
        0xe0, 0x33, 0x75, 0xfc, 0x7b, 0x13, 0x71, 0xc0, 0xbf, 0xd7, 0x1c, 0x27, 0xa8, 0x2a, 0x6d, 0x91, 0xb7, 0xc2,
        0x8b, 0x95, 0x30, 0x6d, 0x52, 0x11, 0xf4, 0xe1, 0xd8, 0x8b, 0xa9, 0xb7, 0x9c, 0xe1, 0xda, 0xbc, 0x0e, 0x67,
        0x78, 0x67, 0x28, 0x64, 0x9f, 0x42, 0xca, 0x22, 0x90, 0x6d, 0x0c, 0x14, 0xa1, 0x36, 0x37, 0x80, 0x69, 0x23,
        0xe2, 0x8e, 0x01, 0x01, 0x3e, 0x36, 0xbb, 0xe5, 0xdb, 0x69, 0xf5, 0x31, 0x4f, 0xc2, 0x7d, 0xc2, 0x0a, 0x90,
        0xc7, 0x76, 0x26, 0xcc, 0xc8, 0x09, 0x3f, 0xe0, 0x9a, 0xfd, 0x50, 0x1e, 0xb7, 0xd6, 0xa7, 0x69, 0x00, 0xf7,
        0xd2, 0x49, 0x67, 0x37, 0x2e, 0xfc, 0xd1, 0x03, 0xa8, 0x33, 0x1c, 0xb6, 0xde, 0xbf, 0x7c, 0xba, 0xfa, 0xe4,
        0x31, 0xb5, 0x53, 0xf3, 0xba, 0xef, 0x4d, 0xad, 0x14, 0x08, 0x10, 0x12, 0x15, 0x26, 0x64, 0x47, 0x84, 0x31,
        0x37, 0xb3, 0xbb, 0xf8, 0xc8, 0xd4, 0x00, 0x22, 0x00, 0x20,
    ]);
    let extension = Bytes::from_static(&[0x93, 0x01, 0x00, 0x01, 0x00, 0x02, 0x4b, 0x3a]);

    let packet = AvcRtpPacket {
        // Setting `end_of_frame` to false for this frame on purpose,
        // so it isn't scheduled. We don't need the scheduling logic happening,
        // as we verify packets collection logic.
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type,
        sequence_id: sequence_id2,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 0x314,
        is_audio_duplicate: false,
        payload,
        extension,
    };
    video_handler
        .handle(
            &mut EventQueue::default(),
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    assert_eq!(video_handler.last_probing_sequence_packet_timestamp(), packet_timestamp);
    assert_eq!(video_handler.packet_received(), 2);
    assert_eq!(video_handler.significant_out_of_order_packet_count(), 0);

    let video_packet_buffer = video_handler.video_packet_buffer(remote_ssrc).unwrap();

    let frame_list = video_packet_buffer.frame_list();
    assert_eq!(frame_list.len(), 1);

    let frame1 = frame_list.get_first().unwrap();
    assert_eq!(frame1.ssrc, remote_ssrc);
    assert_eq!(frame1.payload_type, payload_type);
    assert_eq!(frame1.packet_timestamp, packet_timestamp);
    assert_eq!(frame1.video_packets_expected, 2);
    assert_eq!(frame1.media_count, 2);
    assert_eq!(frame1.frame_last_arrival_time, packet_arrival_time2);
    assert_eq!(frame1.frame_sequence_number, 19258);
    assert_eq!(frame1.decoding_order, 45511);
    assert!(frame1.is_decoding_order_valid);

    let parity_frames = &frame1.parity_list;
    assert_eq!(parity_frames.len(), 2);
    let parity1 = parity_frames.get_first().unwrap();
    let parity2 = parity_frames.get_last().unwrap();

    assert!(parity1.is_start);
    assert!(!parity1.is_end);
    assert_eq!(parity1.packet_timestamp, packet_timestamp);
    assert_eq!(parity1.packet_arrival_time, packet_arrival_time1);
    assert!(!parity1.end_of_frame);

    assert!(!parity2.is_start);
    assert!(parity2.is_end);
    assert_eq!(parity2.packet_timestamp, packet_timestamp);
    assert_eq!(parity2.packet_arrival_time, packet_arrival_time2);
    assert!(!parity2.end_of_frame);
}

#[test]
fn standalone_packet() {
    let payload = Bytes::from_static(&[
        0x02, 0x01, 0xb1, 0xca, 0xd7, 0x75, 0x02, 0x1a, 0xba, 0xa8, 0x82, 0x08, 0x20, 0x82, 0x18, 0x82, 0xac, 0x22,
        0x62, 0x07, 0x1c, 0x61, 0x87, 0x18, 0x51, 0x46, 0x18, 0x53, 0x06, 0x6e, 0xe8, 0xf9, 0x48, 0x26, 0x00, 0x00,
        0x03, 0x00, 0x01, 0x57, 0xc8, 0x2f, 0x00, 0x00, 0x03, 0x00, 0x0c, 0x78, 0xbc, 0x80, 0x00, 0x00, 0x03, 0x00,
        0x59, 0x40, 0x87, 0x00, 0x00, 0x03, 0x00, 0x04, 0xc4, 0x00, 0x00, 0x03, 0x00, 0x00, 0x2d, 0x60, 0x00, 0x00,
        0x2a, 0xdb, 0xfc, 0xa0, 0x3a, 0xa0, 0x0c, 0x5c, 0x06, 0xa0, 0x00, 0x02, 0xae, 0x00, 0x00, 0x03, 0x00, 0x0b,
        0x68, 0x00, 0x00, 0x03, 0x00, 0x2d, 0xa0, 0x00, 0x00, 0x2c, 0x71, 0xc4, 0x85, 0x24, 0xa4, 0x3e, 0xf0, 0x00,
        0xad, 0x06, 0xa4, 0x84, 0x36, 0x01, 0x06, 0x0f, 0xf0, 0x90, 0x80, 0xfb, 0x0f, 0x05, 0x18, 0x36, 0x5a, 0x54,
        0x2b, 0x25, 0x45, 0x0f, 0x00, 0xab, 0x64, 0x5a, 0xc0, 0x3b, 0xe0, 0x04, 0x20, 0x1e, 0x87, 0x79, 0x70, 0xb6,
        0x72, 0x59, 0x97, 0x59, 0xf7, 0x80, 0x8b, 0xb2, 0x5e, 0x92, 0x10, 0x94, 0x7c, 0x9c, 0xbd, 0x98, 0xbd, 0x58,
        0xcc, 0x04, 0xc4, 0x56, 0xe2, 0x67, 0x21, 0x08, 0x18, 0xb6, 0xbe, 0x92, 0x4a, 0xa1, 0x11, 0x2b, 0x5e, 0xdf,
        0xfa, 0x92, 0x06, 0x16, 0x03, 0x8e, 0x16, 0xd5, 0x54, 0x92, 0xb4, 0x49, 0xa2, 0x2a, 0x58, 0x0f, 0x52, 0xf5,
        0x33, 0x22, 0xf8, 0x70, 0x21, 0x17, 0x14, 0xaa, 0x94, 0x7d, 0x53, 0x2a, 0x16, 0x80, 0x00, 0xec, 0xc4, 0xc5,
        0x25, 0xee, 0xf4, 0x47, 0x4c, 0x26, 0xf3, 0x30, 0x1d, 0x72, 0x44, 0xf3, 0xde, 0x76, 0xdf, 0x80, 0xd2, 0xee,
        0xca, 0x9a, 0x21, 0x4e, 0x31, 0x19, 0xce, 0x8b, 0xb9, 0x1c, 0x04, 0x5b, 0xe2, 0x30, 0x00, 0x51, 0x4c, 0x56,
        0xca, 0x0c, 0xd1, 0x72, 0x2f, 0x60, 0xbb, 0x05, 0x12, 0x35, 0xc3, 0x78, 0x8a, 0x51, 0xaf, 0x3b, 0x08, 0xc7,
        0xa7, 0x5a, 0x7d, 0x50, 0xcc, 0xec, 0x3e, 0xa9, 0x87, 0xc8, 0x42, 0x73, 0x45, 0x92, 0xb1, 0xc6, 0xd0, 0x9e,
        0x58, 0x5e, 0xd2, 0xc4, 0x80, 0x00, 0x00, 0x03, 0x00, 0x20, 0x28, 0xce, 0x38, 0x36, 0xfb, 0x60, 0xbb, 0xd2,
        0x50, 0xef, 0x7a, 0xeb, 0xc4, 0xb2, 0xce, 0x36, 0x53, 0xa8, 0x4f, 0x6b, 0x1f, 0x2b, 0xea, 0x6f, 0xde, 0x89,
        0x7e, 0x6f, 0xb7, 0x2e, 0xa8, 0xc3, 0x3e, 0xe7, 0x2e, 0x18, 0xe6, 0xd7, 0x52, 0x02, 0xd6, 0x04, 0x01, 0x4d,
        0x1e, 0xb5, 0x09, 0xf5, 0xcb, 0xc7, 0xb4, 0x9b, 0x15, 0x2f, 0xfd, 0x70, 0x59, 0xfa, 0x97, 0x0a, 0xd0, 0xb0,
        0x0e, 0x44, 0x1a, 0xea, 0xa8, 0x71, 0x32, 0x65, 0x6e, 0x5a, 0x17, 0x5f, 0xdb, 0xfc, 0x18, 0x61, 0xa0, 0xb2,
        0xdc, 0x99, 0xc4, 0x72, 0xbe, 0xf2, 0x02, 0x2d, 0xc3, 0xac, 0x08, 0x8a, 0x65, 0x49, 0x14, 0xc1, 0xcf, 0xe9,
        0x28, 0xef, 0xd5, 0x84, 0x6c, 0x00, 0x12, 0xc2, 0x9c, 0x94, 0x58, 0xf3, 0x2c, 0xa5, 0x1a, 0x65, 0xbc, 0xd9,
        0xff, 0xc7, 0xfd, 0xd9, 0x91, 0x34, 0x34, 0x82, 0x44, 0xcf, 0x90, 0x05, 0xdb, 0xed, 0x0e, 0x07, 0x31, 0x7c,
        0xf0, 0x91, 0x45, 0x03, 0xb4, 0x4b, 0xa3, 0x4a, 0x1c, 0x2a, 0x96, 0x09, 0x44, 0x38, 0xc7, 0xe3, 0xc4, 0x65,
        0x1f, 0x3e, 0xea, 0x5b, 0x84, 0xf1, 0x80, 0xbb, 0x24, 0xc2, 0x90, 0x60, 0x29, 0x26, 0xa6, 0x80, 0x30, 0x4d,
        0x62, 0x86, 0xa8, 0xa7, 0xac, 0x2b, 0x7c, 0xa6, 0xc7, 0xc5, 0xe5, 0x57, 0x53, 0x55, 0xc1, 0x70, 0xea, 0x37,
        0xc9, 0x79, 0x88, 0xe4, 0xb4, 0x44, 0x89, 0xd9, 0x12, 0x43, 0xac, 0x7a, 0x3c, 0x96, 0xb7, 0x09, 0x46, 0xfc,
        0xdc, 0x58, 0x3d, 0xae, 0x3d, 0x6b, 0xe4, 0x98, 0x7e, 0x88, 0x39, 0x5e, 0x09, 0x41, 0xae, 0x50, 0xb3, 0x28,
        0x18, 0xa3, 0xf2, 0x53, 0xce, 0x50, 0x1c, 0xd2, 0x6e, 0xc8, 0x2d, 0xc9, 0xd2, 0xc0, 0xb5, 0xad, 0x86, 0x5b,
        0x3e, 0x49, 0xac, 0x2f, 0x16, 0x25, 0x1c, 0x7f, 0x9f, 0xb3, 0xa5, 0xce, 0x2a, 0x4c, 0x8b, 0xc1, 0x45, 0xa1,
        0x81, 0x8f, 0x78, 0x34, 0x39, 0xc1, 0x01, 0x70, 0x14, 0x7d, 0x8a, 0x10, 0x3b, 0x62, 0x76, 0x6d, 0xd4, 0x6d,
        0x8a, 0x1c, 0x62, 0x5b, 0x5f, 0xd9, 0xc1, 0x7c, 0x59, 0x17, 0x99, 0x3f, 0xf6, 0x8b, 0x68, 0x33, 0xe2, 0x16,
        0xdf, 0xb4, 0xf4, 0x9e, 0x9c, 0x54, 0x2a, 0x0a, 0x1b, 0x7b, 0x17, 0x11, 0x65, 0x16, 0xf2, 0x18, 0x31, 0x8b,
        0x9c, 0x73, 0xc3, 0xe0, 0x02, 0x71, 0x0c, 0x3f, 0x6a, 0xba, 0x60, 0x83, 0x23, 0xbf, 0xed, 0x3c, 0x0b, 0xa6,
        0x0b, 0x43, 0xb4, 0xfc, 0x68, 0x92, 0x0c, 0x4f, 0x9f, 0xe5, 0x1a, 0xf1, 0xed, 0xa1, 0xa0, 0x48, 0x8e, 0xda,
        0x40, 0x03, 0xe5, 0x83, 0x32, 0xd5, 0xb3, 0xa0, 0x07, 0x3c, 0x32, 0xe2, 0x43, 0x48, 0x60, 0xb3, 0x32, 0x89,
        0x2f, 0xd1, 0x36, 0xb1, 0x92, 0x49, 0x50, 0xfa, 0x40, 0x17, 0x68, 0xb6, 0x9d, 0xc3, 0x93, 0x75, 0x0f, 0xec,
        0x63, 0x9a, 0x8a, 0x3f, 0x60, 0x1e, 0xcd, 0xb2, 0x6d, 0x52, 0x5e, 0x88, 0x62, 0x56, 0xc5, 0x5b, 0xfd, 0xbb,
        0x5f, 0x78, 0x86, 0x86, 0xf2, 0x0a, 0x0f, 0x6e, 0xe6, 0xf9, 0xd5, 0xe1, 0x9e, 0xe7, 0x5c, 0x0a, 0x34, 0xb3,
        0xb1, 0xd4, 0xa1, 0xa3, 0xc4, 0xe5, 0x64, 0xf3, 0x74, 0x7c, 0x23, 0x80, 0x00, 0x44, 0x00, 0x20,
    ]);
    let extension = Bytes::from_static(&[0x93, 0x11, 0x00, 0x01, 0x00, 0x01, 0x4b, 0x3b]);

    let packet_timestamp = 0x620C0;
    let remote_ssrc = 0x318DACF7;
    let sequence_id = 0x6FB1;
    let payload_type = 0x64;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH + Duration::hours(10);

    let packet = AvcRtpPacket {
        // Setting `end_of_frame` to false for this frame on purpose,
        // so it isn't scheduled. We don't need the scheduling logic happening,
        // as we verify packets collection logic.
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet: true,
        network_packet_size: 0x164,
        is_audio_duplicate: false,
        payload,
        extension,
    };

    let mut video_handler = VideoReceiver::new(
        0,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ltrp_enabled: true,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    );
    video_handler
        .handle(
            &mut EventQueue::default(),
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    assert_eq!(video_handler.packet_received(), 1);
    assert_eq!(video_handler.significant_out_of_order_packet_count(), 0);

    let video_packet_buffer = video_handler.video_packet_buffer(remote_ssrc).unwrap();

    let frame_list = video_packet_buffer.frame_list();
    assert_eq!(frame_list.len(), 1);

    let frame1 = frame_list.get_first().unwrap();
    assert_eq!(frame1.ssrc, remote_ssrc);
    assert_eq!(frame1.payload_type, payload_type);
    assert_eq!(frame1.packet_timestamp, packet_timestamp);
    assert_eq!(frame1.video_packets_expected, 1);
    assert_eq!(frame1.media_count, 1);
    assert_eq!(frame1.frame_last_arrival_time, packet_arrival_time);
    assert_eq!(frame1.frame_sequence_number, 19259);
    assert_eq!(frame1.decoding_order, 45514);
    assert!(frame1.is_decoding_order_valid);

    let parity_frames = &frame1.parity_list;
    assert_eq!(parity_frames.len(), 1);
    let parity1 = parity_frames.get_first().unwrap();

    assert!(parity1.is_start);
    assert!(parity1.is_end);
    assert_eq!(parity1.packet_timestamp, packet_timestamp);
    assert_eq!(parity1.packet_arrival_time, packet_arrival_time);
    assert!(!parity1.end_of_frame);
}

#[test]
fn out_of_order_packet() {
    let remote_ssrc = 0x1122_3344;
    let payload_type = 0x64;

    let frame1_timestamp = 0x0102_0001;
    let frame2_timestamp = 0x0102_0002;
    let frame1_sequence_id1 = 0xAABB;
    let frame1_sequence_id2 = frame1_sequence_id1 + 1;
    let frame2_sequence_id = frame1_sequence_id2 + 1;

    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH;
    let packet_arrival_time3 = packet_arrival_time1 + Duration::milliseconds(10);
    let packet_arrival_time2 = packet_arrival_time3 + Duration::milliseconds(10);

    let frame1_control_info = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: 0x01,
        ltr_bits: 0x01,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: 2,
            frame_sequence_number: 1,
        }),
        fec_data: None,
        probe_size: None,
    };
    let frame2_control_info = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: 0x01,
        ltr_bits: 0x01,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: 1,
            frame_sequence_number: 2,
        }),
        fec_data: None,
        probe_size: None,
    };

    let frame1_extension = Bytes::from(frame1_control_info.encode_vec().unwrap());
    let frame2_extension = Bytes::from(frame2_control_info.encode_vec().unwrap());

    let frame1_packet1 = AvcRtpPacket {
        // Setting `end_on_frame` to false for this frame and other frame on purpose,
        // so they're not scheduled. We don't need the scheduling logic happening,
        // as we verify packets collection logic.
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type,
        sequence_id: frame1_sequence_id1,
        packet_timestamp: frame1_timestamp,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet: true,
        network_packet_size: 12 + 28 + 6,
        is_audio_duplicate: false,
        // NOTE: Messing up decoding order on purpose, so this frame is not being scheduled.
        payload: build_fu_payload(true, false, 0x7FFD, 0x11),
        extension: frame1_extension.clone(),
    };

    let frame2_packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type,
        sequence_id: frame2_sequence_id,
        packet_timestamp: frame2_timestamp,
        packet_arrival_time: packet_arrival_time3,
        is_first_packet: true,
        network_packet_size: 12 + 28 + 6,
        is_audio_duplicate: false,
        // NOTE: Messing up decoding order on purpose, so this frame is not being scheduled.
        payload: build_fu_payload(true, true, 0x7FFE, 0x33),
        extension: frame2_extension,
    };

    let frame1_packet2 = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type,
        sequence_id: frame1_sequence_id2,
        packet_timestamp: frame1_timestamp,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: false,
        network_packet_size: 12 + 28 + 6,
        is_audio_duplicate: false,
        payload: build_fu_payload(false, true, 0x7FFD, 0x22),
        extension: frame1_extension,
    };

    let mut video_handler = VideoReceiver::new(
        0,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ltrp_enabled: true,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_live_playout_timestamp_update(false)
    .with_is_expected_decoding_order_valid(true)
    .with_expected_decoding_order(0x1234);

    video_handler
        .handle(
            &mut EventQueue::default(),
            frame1_packet1,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();
    video_handler
        .handle(
            &mut EventQueue::default(),
            frame2_packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();
    video_handler
        .handle(
            &mut EventQueue::default(),
            frame1_packet2,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    assert_eq!(video_handler.packet_received(), 3);
    assert_eq!(video_handler.significant_out_of_order_packet_count(), 1);
    let video_packet_buffer = video_handler.video_packet_buffer(remote_ssrc).unwrap();
    let frame_list = video_packet_buffer.frame_list();
    assert_eq!(frame_list.len(), 2);

    let frame1 = frame_list.get_first().unwrap();
    assert_eq!(frame1.packet_timestamp, frame1_timestamp);
    assert_eq!(frame1.frame_sequence_number, 1);
    assert_eq!(frame1.video_packets_expected, 2);
    assert_eq!(frame1.media_count, 2);
    assert_eq!(frame1.frame_last_arrival_time, packet_arrival_time2);
    assert_eq!(frame1.decoding_order, 0x7FFD);
    assert!(frame1.is_decoding_order_valid);

    let frame2 = frame_list.get_last().unwrap();
    assert_eq!(frame2.packet_timestamp, frame2_timestamp);
    assert_eq!(frame2.frame_sequence_number, 2);
    assert_eq!(frame2.video_packets_expected, 1);
    assert_eq!(frame2.media_count, 1);
    assert_eq!(frame2.frame_last_arrival_time, packet_arrival_time3);
    assert_eq!(frame2.decoding_order, 0x7FFE);
    assert!(frame2.is_decoding_order_valid);
}

#[test]
fn absent_control_info() {
    let packet_timestamp = 0x0203_0405;
    let remote_ssrc = 0x5566_7788;
    let payload_type = 0x64;
    let sequence_id1 = 0x1001;
    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH;

    let packet1 = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type,
        sequence_id: sequence_id1,
        packet_timestamp,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet: true,
        network_packet_size: 12 + 28 + 6,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, false, 0x2222, 0xA1),
        extension: Bytes::new(),
    };

    let mut video_handler = VideoReceiver::new(
        0,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ltrp_enabled: true,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    );

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet1,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    assert_eq!(video_handler.packet_received(), 1);
    assert_eq!(video_handler.significant_out_of_order_packet_count(), 0);

    let video_packet_buffer = video_handler.video_packet_buffer(remote_ssrc).unwrap();
    let frame_list = video_packet_buffer.frame_list();
    assert_eq!(frame_list.len(), 1);

    let frame = frame_list.get_first().unwrap();
    assert_eq!(frame.packet_timestamp, packet_timestamp);
    assert_eq!(frame.video_packets_expected, 0);
    assert_eq!(frame.frame_sequence_number, 0);
    assert!(!frame.is_frame_sequence_number_valid);
    assert_eq!(frame.decoding_order, 0x2222);
    assert!(frame.is_decoding_order_valid);

    let parity_frames = &frame.parity_list;
    assert_eq!(parity_frames.len(), 1);
    let parity1 = parity_frames.get_first().unwrap();
    assert!(parity1.is_start);
    assert!(!parity1.is_end);
}

#[test]
fn absent_decoding_order() {
    let packet_timestamp = 0x1122_3344;
    let remote_ssrc = 0x99AA_BBCC;
    let payload_type = 0x64;
    let sequence_id = 0x4001;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH;

    let control_info = VcMediaControlInfoFaceTimeVideo {
        version: 2,
        camera_status: 0x01,
        ltr_bits: 0x01,
        ltr_timestamp: None,
        frame_info: Some(FrameInfo {
            total_packets_per_frame: 1,
            frame_sequence_number: 7,
        }),
        fec_data: None,
        probe_size: None,
    };

    // Deliberately omit DecodingOrder bytes: header + FU + 1 marker byte only.
    let mut payload = HevcHeader {
        nal_unit_type: HevcNalUnitType::FU,
        temporal_id: 1,
    }
    .encode_vec()
    .unwrap();
    payload.extend(
        FragmentationNalu {
            is_start: true,
            is_end: true,
            fragment_nalu: HevcNalUnitType::VPS,
        }
        .encode_vec()
        .unwrap(),
    );
    payload.push(0x5A);

    let packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type,
        sequence_id,
        packet_timestamp,
        packet_arrival_time,
        is_first_packet: true,
        network_packet_size: 12 + 28 + payload.len(),
        is_audio_duplicate: false,
        payload: Bytes::from(payload),
        extension: Bytes::from(control_info.encode_vec().unwrap()),
    };

    let mut video_handler = VideoReceiver::new(
        0,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(1).unwrap(),
            ltrp_enabled: true,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    );

    video_handler
        .handle(
            &mut EventQueue::default(),
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    let video_packet_buffer = video_handler.video_packet_buffer(remote_ssrc).unwrap();
    let frame_list = video_packet_buffer.frame_list();
    assert_eq!(frame_list.len(), 1);

    let frame = frame_list.get_first().unwrap();
    assert_eq!(frame.packet_timestamp, packet_timestamp);
    assert_eq!(frame.frame_sequence_number, 7);
    assert!(frame.is_frame_sequence_number_valid);
    assert_eq!(frame.video_packets_expected, 1);
    assert_eq!(frame.decoding_order, 0);
    assert!(!frame.is_decoding_order_valid);

    let parity = frame.parity_list.get_first().unwrap();
    assert!(parity.is_start);
    assert!(parity.is_end);
}

#[test]
fn invalid_payload_is_rejected() {
    let remote_ssrc = 0x0102_0304;

    // HevcHeader requires at least 2 bytes; this payload is intentionally malformed.
    let packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type: 0x64,
        sequence_id: 0x0101,
        packet_timestamp: 0x1122_3344,
        packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
        is_first_packet: true,
        network_packet_size: 12 + 28 + 1,
        is_audio_duplicate: false,
        payload: Bytes::from_static(&[0x00]),
        extension: Bytes::new(),
    };

    let mut video_handler = VideoReceiver::new(
        0,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(4).unwrap(),
            ltrp_enabled: true,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    );

    let result = video_handler.handle(
        &mut EventQueue::default(),
        packet,
        &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
    );
    assert!(result.is_err());

    let error = result.err().unwrap().to_string();
    assert!(error.contains("failed to decode HevcHeader"));

    // Packet counter is incremented before payload parse, but malformed packet is not buffered.
    assert_eq!(video_handler.packet_received(), 1);
    assert!(video_handler.video_packet_buffer(remote_ssrc).is_none());
}

#[test]
fn invalid_probing_sequence_packet() {
    let remote_ssrc = 0x0102_0304;
    let payload_type = 0x64;
    let packet_arrival_time1 = OffsetDateTime::UNIX_EPOCH + Duration::seconds(10);
    let packet_arrival_time2 = packet_arrival_time1 + Duration::milliseconds(10);

    // FU maps to frame-slice code 6 and is treated as a probing packet.
    let mut probing_payload = HevcHeader {
        nal_unit_type: HevcNalUnitType::FU,
        temporal_id: 1,
    }
    .encode_vec()
    .unwrap();
    probing_payload.extend(
        FragmentationNalu {
            is_start: true,
            is_end: true,
            fragment_nalu: HevcNalUnitType::VPS,
        }
        .encode_vec()
        .unwrap(),
    );
    probing_payload.push(0xAA);

    let probing_packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type,
        sequence_id: 0x1010,
        packet_timestamp: 0x2000,
        packet_arrival_time: packet_arrival_time1,
        is_first_packet: true,
        network_packet_size: 12 + 28 + probing_payload.len(),
        is_audio_duplicate: false,
        payload: Bytes::from(probing_payload),
        extension: Bytes::new(),
    };

    // PPS maps to frame-slice code 4 and is not a probing packet.
    let mut invalid_payload = HevcHeader {
        nal_unit_type: HevcNalUnitType::PPS,
        temporal_id: 0,
    }
    .encode_vec()
    .unwrap();
    invalid_payload.push(0xBB);

    let invalid_probing_packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type,
        sequence_id: 0x1011,
        packet_timestamp: 0x2001,
        packet_arrival_time: packet_arrival_time2,
        is_first_packet: true,
        network_packet_size: 12 + 28 + invalid_payload.len(),
        is_audio_duplicate: false,
        payload: Bytes::from(invalid_payload),
        extension: Bytes::new(),
    };

    let mut video_handler = VideoReceiver::new(
        0,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame: TilesPerFrame::new(1).unwrap(),
            ltrp_enabled: true,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    );

    video_handler
        .handle(
            &mut EventQueue::default(),
            probing_packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();
    assert_eq!(video_handler.last_probing_sequence_packet_timestamp(), 0x2000);

    video_handler
        .handle(
            &mut EventQueue::default(),
            invalid_probing_packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    assert_eq!(video_handler.packet_received(), 2);
    assert_eq!(video_handler.last_probing_sequence_packet_timestamp(), 0);
    assert_eq!(
        video_handler.last_received_invalid_probing_sequence(),
        packet_arrival_time2
    );
}

#[test]
fn media_session_is_found_for_each_tile_ssrc() {
    let tiles_per_frame = TilesPerFrame::new(4).unwrap();
    let remote_ssrc = 123;

    let video_handler = VideoReceiver::new(
        0,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame,
            ltrp_enabled: true,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    );

    for i in 0..u32::from(tiles_per_frame) {
        let packet_ssrc = remote_ssrc + i;
        let session = video_handler.media_session(packet_ssrc).unwrap();
        assert_eq!(packet_ssrc, session.remote_ssrc());
    }
}

#[test]
fn media_session_is_none_for_unknown_ssrc() {
    let tiles_per_frame = TilesPerFrame::new(4).expect("4 is a valid value for tiles per frame");
    let remote_ssrc = 123;

    let video_handler = VideoReceiver::new(
        0,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame,
            ltrp_enabled: true,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    );

    let unknown_ssrc = remote_ssrc + u32::from(tiles_per_frame) + 1;
    assert!(video_handler.media_session(unknown_ssrc).is_none());
}

#[test]
fn read_frame_slice_short_bytes() {
    let result = read_frame_slice(100, &[0x00, 0x01, 0x02], None);
    assert_eq!(result, FrameType::Error);
}

#[test]
fn read_frame_slice_imgdesc_too_short() {
    // IMGDESC header + 1 byte; total buffer is shorter than the minimum IMGDESC packet size
    let bytes = &[0xA3, 0xC0, 0xE6, 0x92, 0x00];
    let result = read_frame_slice(100, bytes, None);
    assert_eq!(result, FrameType::Error);
}

#[test]
fn read_frame_slice_imgdesc_valid() {
    // layout: 4-byte IMGDESC magic header | 32 bytes padding (advance skips 36 total from pos 0) | width 2 bytes | height 2 bytes | 55 bytes padding
    let mut bytes = vec![0xA3, 0xC0, 0xE6, 0x92];
    bytes.extend(vec![0; 32]);
    bytes.extend(640u16.to_be_bytes()); // width
    bytes.extend(480u16.to_be_bytes()); // height
    bytes.extend(vec![0; 55]); // more to make payload_length > 0x57
    let mut info_dict = ReadFrameSliceMetadata::Resolution { width: 0, height: 0 };
    let result = read_frame_slice(100, &bytes, Some(&mut info_dict));
    assert_eq!(result, FrameType::ImgDesc);
    assert_eq!(
        info_dict,
        ReadFrameSliceMetadata::Resolution {
            width: 640,
            height: 480
        }
    );
}

#[rstest::rstest]
#[case(110)]
#[case(120)]
#[case(121)]
fn read_frame_slice_error_payload_types(#[case] payload_type: u32) {
    let result = read_frame_slice(payload_type, &[0x00, 0x01, 0x02, 0x03], None);
    assert_eq!(result, FrameType::Error);
}

#[rstest::rstest]
#[case(123)]
#[case(127)]
fn read_frame_slice_slice_payload_types(#[case] payload_type: u32) {
    let result = read_frame_slice(payload_type, &[0x00, 0x01, 0x02, 0x03], None);
    assert_eq!(result, FrameType::Slice);
}

#[test]
fn read_frame_slice_hevc_fu() {
    // FU NAL: type 49, encoded as first header byte 0x62
    let bytes = &[0x62, 0x01, 0x00, 0x00]; // minimal FU
    let result = read_frame_slice(100, bytes, None);
    assert_eq!(result, FrameType::Fu);
}

#[test]
fn read_frame_slice_hevc_fu_via_byte_mask_fallback() {
    let bytes = &[0x62, 0x00, 0x00, 0x00]; // invalid for HEVC, but &0x7E ==98, so Fu
    let result = read_frame_slice(100, bytes, None);
    assert_eq!(result, FrameType::Fu);
}

#[test]
fn read_frame_slice_hevc_error_without_fu_check() {
    let bytes = &[0x00, 0x00, 0x00, 0x00]; // invalid, &0x7E !=98, so Error
    let result = read_frame_slice(100, bytes, None);
    assert_eq!(result, FrameType::Error);
}

#[rstest]
#[case::ltrp_enabled_and_format_is_compatible(true, true)]
#[case::ltrp_enabled_and_format_is_not_compatible(true, false)]
#[case::ltrp_disabled_and_format_is_compatible(false, true)]
#[case::ltrp_disabled_and_format_is_not_compatible(false, false)]
fn decoding_order_number_is_out_of_order_video_stall_starts(
    #[case] ltrp_enabled: bool,
    #[case] is_format_compatible: bool,
) {
    let tiles_per_frame = TilesPerFrame::new(4).unwrap();
    let remote_ssrc = 0x123;
    let local_ssrc: u32 = 0x456;
    let expected_decoder_order = 1000;
    let payload_type = 0x64;
    let sequence_id = 0xAABB;
    let playout_rtp_timestamp = 0x0102_0001;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH;
    let width: u16 = 1920;
    let height: u16 = 270;

    let (mut session, _) = ArdSessionBuilder::new().build();

    let expected_rtcp_packet = if ltrp_enabled && is_format_compatible {
        let mut expected_rtcp_packet = vec![0; 12];
        expected_rtcp_packet[0..4].copy_from_slice(&[0x80, 0xC0, 0x00, 0x02]);
        expected_rtcp_packet[4..8].copy_from_slice(&local_ssrc.to_be_bytes());
        expected_rtcp_packet[8..10].copy_from_slice(&width.to_be_bytes());
        expected_rtcp_packet[10..12].copy_from_slice(&height.to_be_bytes());
        expected_rtcp_packet
    } else {
        let mut expected_rtcp_packet = vec![0; 8];
        expected_rtcp_packet[0..4].copy_from_slice(&[0x80, 0xC0, 0x00, 0x01]);
        expected_rtcp_packet[4..8].copy_from_slice(&local_ssrc.to_be_bytes());
        expected_rtcp_packet
    };

    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame,
            ltrp_enabled,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_expected_decoding_order(expected_decoder_order)
    .with_is_expected_decoding_order_valid(true)
    .with_playout_rtp_timestamp(playout_rtp_timestamp)
    .with_tile_width(width)
    .with_tile_height(height)
    .with_is_format_compatible(is_format_compatible)
    .with_last_success_show_frame_handling_time(Some(OffsetDateTime::UNIX_EPOCH));

    let packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type,
        sequence_id,
        packet_timestamp: playout_rtp_timestamp - 1,
        packet_arrival_time,
        is_first_packet: false,
        network_packet_size: 12 + 28 + 6,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, false, expected_decoder_order + 1, 0x11),
        extension: Bytes::new(),
    };

    let time_before_packet_handling = OffsetDateTime::now_utc();
    video_handler
        .handle(
            &mut session.ctx_mut().event_queue,
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();
    let time_after_packet_handling = OffsetDateTime::now_utc();

    // Verify that video stall started
    let video_stall_start_time = video_handler
        .video_stall_start_time()
        .expect("Video stall start time must be set");
    assert!(
        time_before_packet_handling <= video_stall_start_time && video_stall_start_time <= time_after_packet_handling,
        "video_stall_start_time = {video_stall_start_time}, time_before_packet_handling = {time_before_packet_handling}, time_after_packet_handling = {time_after_packet_handling}"
    );
    assert_eq!(video_handler.stall_time_delta(), Duration::ZERO);
    assert_eq!(video_handler.stalls_count(), 1);

    // Verify that expected decoding order is reset
    assert!(!video_handler.is_expected_decoding_order_valid());
    assert_eq!(video_handler.refresh_frame_count(), 0);

    // Verify that correct RTCP FIR packet is sent
    let packet_bytes = get_rtcp_packet_bytes_from_session_events(session.ctx_mut().event_queue.inspect().collect());
    pretty_assertions::assert_eq!(packet_bytes, expected_rtcp_packet);
}

#[test]
fn fir_suppressed_when_other_tile_has_lower_don() {
    // When tile 0 receives a packet one DON ahead of the expected value (a one-frame gap),
    // but tile 1 is still buffering the expected DON, a FIR must not be sent. That means that
    // tile 0 sub-packets simply haven't arrived yet.

    let tiles_per_frame = TilesPerFrame::new(4).unwrap();
    let remote_ssrc: u32 = 0x100;
    let local_ssrc: u32 = 0x200;
    let expected_decoding_order: u16 = 1000;
    let playout_rtp_timestamp: u32 = 0x0102_0001;
    let payload_type = 0x64;
    let packet_arrival_time = OffsetDateTime::UNIX_EPOCH;

    let (mut session, _) = ArdSessionBuilder::new().build();

    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration {
            tiles_per_frame,
            ltrp_enabled: true,
            ..Default::default()
        },
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(MockClock::new(OffsetDateTime::UNIX_EPOCH)))
    .with_expected_decoding_order(expected_decoding_order)
    .with_is_expected_decoding_order_valid(true)
    .with_playout_rtp_timestamp(playout_rtp_timestamp)
    .with_last_success_show_frame_handling_time(Some(OffsetDateTime::UNIX_EPOCH));

    // Tile 1 receives frame 1000 (the currently expected DON).
    let tile1_expected_frame_packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc + 1,
        payload_type,
        sequence_id: 0x1000,
        packet_timestamp: playout_rtp_timestamp - 1,
        packet_arrival_time,
        is_first_packet: true,
        network_packet_size: 0,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, false, expected_decoding_order, 0xAA),
        extension: Bytes::new(),
    };
    video_handler
        .handle(
            &mut EventQueue::default(),
            tile1_expected_frame_packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // Tile 0 receives frame 1001. But the tile 0 sub-packets for frame 1000 are still in flight
    // and this is not a real sub-frame loss.
    let tile0_next_frame_packet = AvcRtpPacket {
        end_of_frame: false,
        ssrc: remote_ssrc,
        payload_type,
        sequence_id: 0x2000,
        packet_timestamp: playout_rtp_timestamp - 1,
        packet_arrival_time,
        is_first_packet: true,
        network_packet_size: 0,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, false, expected_decoding_order + 1, 0xBB),
        extension: Bytes::new(),
    };
    video_handler
        .handle(
            &mut session.ctx_mut().event_queue,
            tile0_next_frame_packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // Verify that the decoder has not been refreshed.
    assert!(video_handler.is_expected_decoding_order_valid());
    assert_eq!(video_handler.video_stall_start_time(), None);
    assert_eq!(video_handler.stalls_count(), 0);
    assert_eq!(session.ctx().event_queue.len(), 0);
}

#[test]
fn fir_sent_when_no_video_displayed_over_5_seconds() {
    // When the first frame has been shown but no subsequent frames are displayed
    // for over 5 seconds, a FIR should be sent via the `check_for_no_video_display` path.

    let remote_ssrc: u32 = 0x123;
    let local_ssrc: u32 = 0x456;
    let payload_type = 0x64;
    let sequence_id = 0xAABB;

    let base_time = OffsetDateTime::UNIX_EPOCH;
    let mock_clock = MockClock::new(base_time);

    let mut event_queue = EventQueue::default();

    let mut video_handler = VideoReceiver::new(
        local_ssrc,
        remote_ssrc,
        VideoStreamConfiguration::default(),
        Box::new(DummyVideoDecoder),
    )
    .with_clock(Box::new(mock_clock.clone()));

    // Simulate that a frame was shown at base_time.
    video_handler.simulate_frame_shown(base_time);

    // Advance clock by 6 seconds (more than the 5-second no_video_display_timeout).
    let time_after_timeout = base_time + Duration::seconds(6);
    mock_clock.update_time(time_after_timeout);

    // Send a packet to trigger the handle path which checks for no-video-display timeout.
    let packet = AvcRtpPacket {
        end_of_frame: true,
        ssrc: remote_ssrc,
        payload_type,
        sequence_id,
        packet_timestamp: 0,
        packet_arrival_time: time_after_timeout,
        is_first_packet: true,
        network_packet_size: 12 + 28 + 6,
        is_audio_duplicate: false,
        payload: build_fu_payload(true, true, 1, 0x11),
        extension: Bytes::new(),
    };

    video_handler
        .handle(
            &mut event_queue,
            packet,
            &mut Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        )
        .unwrap();

    // Verify that a FIR was sent due to no video display timeout.
    assert_eq!(video_handler.total_fir_count(), 1);

    // Verify that the RTCP FIR packet is present in the session events.
    // FIR packet format: 0x80 0xC0 length(2 bytes) local_ssrc(4 bytes)
    let mut expected_rtcp_packet = vec![0; 8];
    expected_rtcp_packet[0..4].copy_from_slice(&[0x80, 0xC0, 0x00, 0x01]);
    expected_rtcp_packet[4..8].copy_from_slice(&local_ssrc.to_be_bytes());

    let packet_bytes = get_rtcp_packet_bytes_from_session_events(event_queue.inspect().collect());
    assert_eq!(packet_bytes, expected_rtcp_packet);
}
