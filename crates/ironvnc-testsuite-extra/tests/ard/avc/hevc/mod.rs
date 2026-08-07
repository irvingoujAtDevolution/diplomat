use std::fs;
use std::path::Path;

use anyhow::Context as _;
use bytes::BytesMut;
use ironard_avc_impl::{FrameContext, HevcVideoDecoder, VideoDecoderConfig, create_hevc_video_decoder};
use ironard_avc_pdu::{HevcHeader, HevcNalUnitType, TilesPerFrame};
use ironvnc_core::{Decode as _, ReadCursor};
use ironvnc_graphics::{COLOR_DARK, Framebuffer, PixelLayout, RGB8};
use ironvnc_session::SessionResult;
use time::Duration;

#[derive(Debug, Clone)]
struct NaluParser {
    vps: Vec<u8>,
    sps: Vec<u8>,
    pps: Vec<u8>,
    data_slices: Vec<Vec<u8>>,
}

impl NaluParser {
    /// Parses the NALUs and prepares it for the video decoder.
    fn parse_nalus(nalus: Vec<BytesMut>) -> SessionResult<Self> {
        let mut vps = Vec::new();
        let mut sps = Vec::new();
        let mut pps = Vec::new();
        let mut data_slices = Vec::new();

        for nalu in nalus {
            let hevc_header = HevcHeader::decode(&nalu).context("failed to parse HEVC header")?;
            match hevc_header.nal_unit_type {
                // VPS/SPS/PPS are stored as-is, including their 2-byte HEVC NAL unit header.
                HevcNalUnitType::VPS => vps = nalu.to_vec(),
                HevcNalUnitType::SPS => sps = nalu.to_vec(),
                HevcNalUnitType::PPS => pps = nalu.to_vec(),
                HevcNalUnitType::SEI_PREFIX | HevcNalUnitType::SEI_SUFFIX => {} // Ignore SEI metadata NAL units.
                id if id.is_slice() => {
                    // Slice NAL units are prefixed with a 4-byte big-endian length field (HVCC format),
                    // as required by the `VTDecompressionSession`.
                    // The 2-byte HEVC NAL unit header is kept intact as part of the payload.
                    let data_len = u32::try_from(nalu.len()).context("NALU length is bigger than u32::MAX")?;
                    data_slices.push(data_len.to_be_bytes().to_vec());
                    data_slices.push(nalu.to_vec());
                }
                _ => {} // Ignore
            }
        }

        Ok(Self {
            vps,
            sps,
            pps,
            data_slices,
        })
    }
}

fn from_bytes_to_pixels(bytes: &[u8]) -> Vec<RGB8> {
    bytes
        .chunks(3)
        .map(|bytes| RGB8::new(bytes[0], bytes[1], bytes[2]))
        .collect()
}

fn assert_framebuffer_with_expected_pixels<P: AsRef<Path>>(
    framebuffer: &Framebuffer,
    width: usize,
    expected_pixels_file_path: P,
) {
    let expected_pixels_file = fs::read(expected_pixels_file_path).expect("failed to read the file content");
    let expected_pixels = from_bytes_to_pixels(&expected_pixels_file);
    let pixels = framebuffer.to_rgb_image();
    for (expected, actual) in expected_pixels.chunks(width).zip(pixels.rows()) {
        assert_eq!(expected, actual);
    }
}

fn read_length_prefixed_nalus(file_path: &str) -> Vec<BytesMut> {
    let file_content = fs::read(file_path).expect("failed to read the file content");
    let mut src = ReadCursor::new(&file_content);

    let mut nalus = Vec::new();

    while !src.is_empty() {
        let len = src.read_u32();
        nalus.push(BytesMut::from(src.read_slice(
            usize::try_from(len).expect("NALU length is bigger than usize::MAX"),
        )));
    }

    nalus
}

fn decode_and_present_frame(
    file_path: &str,
    presentation_timestamp: u32,
    frame_ctx: FrameContext,
    decoder: &mut impl HevcVideoDecoder,
    framebuffer: &mut Framebuffer,
) -> bool {
    let nalus = read_length_prefixed_nalus(file_path);
    let mut nalu_parser = NaluParser::parse_nalus(nalus).expect("failed to parse NALUs");
    decoder.new_format_sps_pps(nalu_parser.vps, nalu_parser.sps, nalu_parser.pps);
    let sample_buffer = decoder
        .create_sample_buffer(
            &mut nalu_parser.data_slices,
            Duration::seconds(i64::from(presentation_timestamp)),
        )
        .unwrap();

    let frame = decoder
        .decode(sample_buffer, frame_ctx)
        .expect("failed to decode the frame");
    if let Some(frame_data) = frame.frame_data {
        frame_data.draw(framebuffer).unwrap();
        true
    } else {
        false
    }
}

#[test]
fn hevc_test_desktop() {
    // Tests the HEVC decoder with two real-world frames: an IDR frame (key frame) and a P-frame (predicted frame).
    // The frames were captured from an actual Screen Sharing session.

    let width = 800;
    let height = 600;
    let tiles_per_frame = TilesPerFrame::new(4).unwrap();
    let feature_string = "XR:8/5,5/8;LF:-1;AR:8/5,5/8;HTS:2;FLS;POS:5;EOD:1;RR:3".into();

    let mut framebuffer = Framebuffer::new(usize::from(width), usize::from(height), PixelLayout::Bgra, COLOR_DARK);
    let config = VideoDecoderConfig {
        tiles_per_frame,
        feature_string,
        target_surface_width: width,
        target_surface_height: height,
        pixel_layout: PixelLayout::Bgra,
    };
    let mut decoder = create_hevc_video_decoder(config).unwrap();

    assert!(!decode_and_present_frame(
        "test_data/avc/hevc/test_desktop/frame_1/tile_0.bin",
        1,
        FrameContext {
            rtp_timestamp: 1,
            frame_sequence_number: 0,
            frame_decoding_order: 0,
            tile_id: 0,
            stream_token: 0,
            show_frame: true,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: true,
            reference_frame_for_ltr: None,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        },
        &mut decoder,
        &mut framebuffer,
    ));
    assert!(!decode_and_present_frame(
        "test_data/avc/hevc/test_desktop/frame_1/tile_1.bin",
        1,
        FrameContext {
            rtp_timestamp: 2,
            frame_sequence_number: 1,
            frame_decoding_order: 1,
            tile_id: 1,
            stream_token: 0,
            show_frame: true,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: true,
            reference_frame_for_ltr: None,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        },
        &mut decoder,
        &mut framebuffer,
    ));
    assert!(!decode_and_present_frame(
        "test_data/avc/hevc/test_desktop/frame_1/tile_2.bin",
        1,
        FrameContext {
            rtp_timestamp: 3,
            frame_sequence_number: 2,
            frame_decoding_order: 2,
            tile_id: 2,
            stream_token: 0,
            show_frame: true,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: true,
            reference_frame_for_ltr: None,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        },
        &mut decoder,
        &mut framebuffer,
    ));
    assert!(decode_and_present_frame(
        "test_data/avc/hevc/test_desktop/frame_1/tile_3.bin",
        1,
        FrameContext {
            rtp_timestamp: 4,
            frame_sequence_number: 3,
            frame_decoding_order: 3,
            tile_id: 3,
            stream_token: 0,
            show_frame: true,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: true,
            reference_frame_for_ltr: None,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        },
        &mut decoder,
        &mut framebuffer,
    ));
    assert_framebuffer_with_expected_pixels(
        &framebuffer,
        usize::from(width),
        "test_data/avc/hevc/test_desktop/decoded_frame_1.bin",
    );

    assert!(!decode_and_present_frame(
        "test_data/avc/hevc/test_desktop/frame_2/tile_0.bin",
        2,
        FrameContext {
            rtp_timestamp: 5,
            frame_sequence_number: 4,
            frame_decoding_order: 4,
            tile_id: 0,
            stream_token: 0,
            show_frame: true,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: true,
            reference_frame_for_ltr: None,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        },
        &mut decoder,
        &mut framebuffer,
    ));
    assert!(!decode_and_present_frame(
        "test_data/avc/hevc/test_desktop/frame_2/tile_1.bin",
        2,
        FrameContext {
            rtp_timestamp: 6,
            frame_sequence_number: 5,
            frame_decoding_order: 5,
            tile_id: 1,
            stream_token: 0,
            show_frame: true,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: true,
            reference_frame_for_ltr: None,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        },
        &mut decoder,
        &mut framebuffer,
    ));
    assert!(!decode_and_present_frame(
        "test_data/avc/hevc/test_desktop/frame_2/tile_2.bin",
        2,
        FrameContext {
            rtp_timestamp: 7,
            frame_sequence_number: 6,
            frame_decoding_order: 6,
            tile_id: 2,
            stream_token: 0,
            show_frame: true,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: true,
            reference_frame_for_ltr: None,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        },
        &mut decoder,
        &mut framebuffer,
    ));
    assert!(decode_and_present_frame(
        "test_data/avc/hevc/test_desktop/frame_2/tile_3.bin",
        2,
        FrameContext {
            rtp_timestamp: 8,
            frame_sequence_number: 7,
            frame_decoding_order: 7,
            tile_id: 3,
            stream_token: 0,
            show_frame: true,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: true,
            reference_frame_for_ltr: None,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        },
        &mut decoder,
        &mut framebuffer,
    ));
    assert_framebuffer_with_expected_pixels(
        &framebuffer,
        usize::from(width),
        "test_data/avc/hevc/test_desktop/decoded_frame_2.bin",
    );
}

#[test]
fn hevc_test_ffmpeg_frames() {
    // Tests the HEVC decoder with two frames: an IDR frame (key frame) and a P-frame (predicted frame).
    // The frames were generated by FFmpeg.

    let width = 64;
    let height = 64;
    let tiles_per_frame = TilesPerFrame::new(1).unwrap();
    let feature_string = "XR:8/5,5/8;LF:-1;AR:8/5,5/8;EOD:1".into();

    let mut framebuffer = Framebuffer::new(usize::from(width), usize::from(height), PixelLayout::Bgra, COLOR_DARK);

    let config = VideoDecoderConfig {
        tiles_per_frame,
        feature_string,
        target_surface_width: width,
        target_surface_height: height,
        pixel_layout: PixelLayout::Bgra,
    };

    let mut decoder = create_hevc_video_decoder(config).unwrap();

    assert!(decode_and_present_frame(
        "test_data/avc/hevc/ffmpeg/frame_1/tile_0.bin",
        1,
        FrameContext {
            rtp_timestamp: 1,
            frame_sequence_number: 0,
            frame_decoding_order: 0,
            tile_id: 0,
            stream_token: 0,
            show_frame: true,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: true,
            reference_frame_for_ltr: None,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        },
        &mut decoder,
        &mut framebuffer,
    ));
    assert_framebuffer_with_expected_pixels(
        &framebuffer,
        usize::from(width),
        "test_data/avc/hevc/ffmpeg/decoded_frame_1.bin",
    );

    assert!(decode_and_present_frame(
        "test_data/avc/hevc/ffmpeg/frame_2/tile_0.bin",
        2,
        FrameContext {
            rtp_timestamp: 2,
            frame_sequence_number: 1,
            frame_decoding_order: 1,
            tile_id: 0,
            stream_token: 0,
            show_frame: true,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: true,
            reference_frame_for_ltr: None,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        },
        &mut decoder,
        &mut framebuffer,
    ));
    assert_framebuffer_with_expected_pixels(
        &framebuffer,
        usize::from(width),
        "test_data/avc/hevc/ffmpeg/decoded_frame_2.bin",
    );
}

// Tests the HEVC decoder with downscaling: the encoded resolution (64x64) is larger than the
// target framebuffer resolution (32x32). The decoder scales the decoded frame down
// to match the framebuffer dimensions.
#[test]
fn hevc_test_ffmpeg_frames_downscaled() {
    let target_width = 32;
    let target_height = 32;
    let tiles_per_frame = TilesPerFrame::new(1).unwrap();
    let feature_string = "XR:8/5,5/8;LF:-1;AR:8/5,5/8;EOD:1".into();

    let mut framebuffer = Framebuffer::new(
        usize::from(target_width),
        usize::from(target_height),
        PixelLayout::Bgra,
        COLOR_DARK,
    );

    let config = VideoDecoderConfig {
        tiles_per_frame,
        feature_string,
        target_surface_width: target_width,
        target_surface_height: target_height,
        pixel_layout: PixelLayout::Bgra,
    };
    let mut decoder = create_hevc_video_decoder(config).unwrap();

    assert!(decode_and_present_frame(
        "test_data/avc/hevc/ffmpeg/frame_1/tile_0.bin",
        1,
        FrameContext {
            rtp_timestamp: 1,
            frame_sequence_number: 0,
            frame_decoding_order: 0,
            tile_id: 0,
            stream_token: 0,
            show_frame: true,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: true,
            reference_frame_for_ltr: None,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        },
        &mut decoder,
        &mut framebuffer,
    ));
    assert_framebuffer_with_expected_pixels(
        &framebuffer,
        usize::from(target_width),
        "test_data/avc/hevc/ffmpeg/decoded_frame_1_downscaled_32x32.bin",
    );

    assert!(decode_and_present_frame(
        "test_data/avc/hevc/ffmpeg/frame_2/tile_0.bin",
        2,
        FrameContext {
            rtp_timestamp: 2,
            frame_sequence_number: 1,
            frame_decoding_order: 1,
            tile_id: 0,
            stream_token: 0,
            show_frame: true,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: true,
            reference_frame_for_ltr: None,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        },
        &mut decoder,
        &mut framebuffer,
    ));
    assert_framebuffer_with_expected_pixels(
        &framebuffer,
        usize::from(target_width),
        "test_data/avc/hevc/ffmpeg/decoded_frame_2_downscaled_32x32.bin",
    );
}
