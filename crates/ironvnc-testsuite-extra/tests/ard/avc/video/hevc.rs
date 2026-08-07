use ironard_avc_impl::{
    ConformanceWindow, FrameType, MAX_PPS_COUNT, MAX_SPS_COUNT, PPS_CACHE, Pps, PpsCacheEntry, ProfileTierLevel,
    ReadFrameSliceMetadata, SPS_CACHE, Slice, SliceType, Sps, SpsCacheEntry, SubLayerOrderingInfo,
    read_hevc_frame_slice, rtp_process_hevc_packet,
};
use ironard_avc_pdu::{DecodingOrder, FragmentationNalu, HevcHeader, HevcNalUnitType};
use ironvnc_core::{Encode as _, ReadCursor};

#[test]
fn parse_pps() {
    let pps = Pps::parse(&[0x22, 0xE8]).unwrap();
    assert_eq!(pps.pps_id, 3);
    assert_eq!(pps.sps_id, 1);
    assert!(pps.dependent_slice_segments_enabled_flag);
    assert!(pps.output_flag_present_flag);
    assert_eq!(pps.extra_slice_header_bits, 5);
}

#[rstest::rstest]
#[case::idr_slice(
    &[
        0xaf, 0x1d, 0x44, 0xc8, 0xf7, 0x02, 0x35, 0x7f, 0xff, 0x76, 0x39, 0xfb, 0x1c, 0x00,
        0x7f, 0x63, 0x04, 0xab, 0x28, 0x00, 0x00, 0x00, 0x19, 0xa0, 0x00, 0x01, 0x04, 0x1a, 0x90,
    ],
    20,
    SliceType::I,
    0,
    Some(false),
)]
#[case::p_slice(
    &[
        0xd0, 0x29, 0x4b, 0xe1, 0x0c, 0x63, 0x89, 0x50, 0xf9, 0x82, 0x90, 0xa2, 0xe9, 0x4d,
    ],
    1,
    SliceType::P,
    0,
    None,
)]
#[case::b_slice(
    &[
        0xe0, 0x24, 0xf5, 0x5f, 0xa2, 0xc2, 0x94, 0x98, 0x8e, 0x8c, 0x00, 0x07, 0x1c,
    ],
    0,
    SliceType::B,
    0,
    None,
)]
fn parse_slice(
    #[case] data: &[u8],
    #[case] nalu_type_id: u8,
    #[case] expected_slice_type: SliceType,
    #[case] expected_segment_address: u32,
    #[case] expected_no_output_of_prior_pics_flag: Option<bool>,
) {
    let sps_id = 3u8;
    let pps_id = 1u8;
    let mut sps_cache = [SpsCacheEntry::default(); MAX_SPS_COUNT];
    sps_cache[usize::from(sps_id)] = SpsCacheEntry {
        log2_min_luma_coding_block_size_minus3: 0,
        log2_diff_max_min_luma_coding_block_size: 3,
        pic_width_in_luma_samples: 640,
        pic_height_in_luma_samples: 360,
        is_initialized: true,
    };

    let mut pps_cache = [PpsCacheEntry::default(); MAX_PPS_COUNT];
    pps_cache[usize::from(pps_id)] = PpsCacheEntry {
        dependent_slice_segments_enabled_flag: true,
        sps_id,
        extra_slice_header_bits: 5,
        is_initialized: true,
    };

    let nalu_type = HevcNalUnitType::from_id(nalu_type_id).unwrap();

    let slice = Slice::parse(data, nalu_type, &pps_cache, &sps_cache, true)
        .unwrap()
        .unwrap();

    assert_eq!(slice.slice_type, Some(expected_slice_type));
    assert_eq!(slice.segment_address, Some(expected_segment_address));
    assert_eq!(
        slice.no_output_of_prior_pics_flag,
        expected_no_output_of_prior_pics_flag
    );
}

#[test]
fn read_hevc_slice_shallow_slice_parsing() {
    let sps_data = [
        0x42, 0x01, 0x01, 0x04, 0x08, 0x00, 0x00, 0x03, 0x00, 0xbe, 0x08, 0x00, 0x00, 0x03, 0x00, 0x00, 0x99, 0x90,
        0x00, 0x2d, 0x04, 0x03, 0xa2, 0xc4, 0x02, 0x1d, 0xc8, 0xa4, 0x11, 0x5c, 0xfe, 0x27, 0xe1, 0x7f, 0x42, 0xfa,
        0xc6, 0xf5, 0xc3, 0xfa, 0xe8, 0x23, 0xd7, 0x50, 0x4e, 0xae, 0xac, 0x2b, 0x57, 0x57, 0x05, 0xea, 0xea, 0xe8,
        0x33, 0x57, 0x57, 0x50, 0x6e, 0xae, 0xae, 0xa8, 0x3b, 0x57, 0x57, 0x55, 0x07, 0xea, 0xea, 0xea, 0xa8, 0x10,
        0xd5, 0xd5, 0xd5, 0x54, 0xa6, 0xe1, 0x81, 0xa0, 0x20, 0x10,
    ];
    let frame_type = read_hevc_frame_slice(&sps_data, None);
    assert_eq!(frame_type, FrameType::Sps);

    let pps_data = [0x44, 0x01, 0xc0, 0x72, 0xf0, 0x5b, 0x24];
    let frame_type = read_hevc_frame_slice(&pps_data, None);
    assert_eq!(frame_type, FrameType::Pps);

    let slice = [
        0x02, 0x01, 0x5f, 0x48, 0xd0, 0xf8, 0x02, 0x1b, 0x54, 0x44, 0x4a, 0x90, 0x22, 0x0e, 0x01, 0x00, 0x0f, 0xe7,
        0x44, 0x17, 0x63, 0xc9, 0x30, 0xee, 0xcc, 0xaa, 0xaa, 0x86, 0x67, 0xf2, 0xd9, 0xc3, 0x50, 0x00, 0x00, 0x03,
        0x00, 0x0d, 0x18, 0xb9, 0xd1, 0xc0, 0x00, 0x00, 0x03, 0x00, 0x4f, 0xc0, 0xad, 0xf8, 0x00, 0x00, 0x03, 0x00,
        0x06, 0xc4, 0x87, 0x00, 0x00, 0x03, 0x00, 0x00, 0x92, 0x80, 0x00, 0x00, 0x03, 0x00, 0x00, 0x05, 0x5c, 0x00,
        0x00, 0x03, 0x00, 0x00, 0x2e, 0xa0, 0x00, 0x00, 0x03, 0x00, 0x01, 0x39, 0x00, 0x00, 0x03, 0x00, 0x06, 0xe4,
        0x00, 0x00, 0x03, 0x00, 0x21, 0x60, 0x00, 0x00, 0x03, 0x00, 0x75, 0x40, 0x00, 0x00, 0x03, 0x01, 0x5f, 0x00,
        0x00, 0x04, 0x64, 0x00, 0x00, 0x0a, 0x38, 0x00, 0x00, 0x17, 0x50, 0x00, 0x00, 0x03, 0x00, 0x35, 0xa0, 0x00,
        0x3a, 0x00, 0x22,
    ];
    // Don't request metadata so no metadata extraction happens.
    let frame_type = read_hevc_frame_slice(&slice, None);
    assert_eq!(frame_type, FrameType::Slice);

    let sps_cache = SPS_CACHE.lock().unwrap();
    let sps_cache_entry = sps_cache[0];
    assert!(sps_cache_entry.is_initialized);
    assert_eq!(sps_cache_entry.log2_min_luma_coding_block_size_minus3, 0);
    assert_eq!(sps_cache_entry.log2_diff_max_min_luma_coding_block_size, 2);
    assert_eq!(sps_cache_entry.pic_width_in_luma_samples, 2880);
    assert_eq!(sps_cache_entry.pic_height_in_luma_samples, 464);

    let pps_cache = PPS_CACHE.lock().unwrap();
    let pps_cache_entry = pps_cache[0];
    assert!(pps_cache_entry.is_initialized);
    assert_eq!(pps_cache_entry.sps_id, 0);
    assert_eq!(pps_cache_entry.extra_slice_header_bits, 0);
    assert!(!pps_cache_entry.dependent_slice_segments_enabled_flag);
}

// Test data sourced from:
// https://github.com/eluv-io/mp4ff/blob/c6bbb3d2fa174843a15b51b8e1ccfee80a4c93da/hevc/sps_test.go#L10-L379
//
// Each payload is the SPS NAL unit body *without* the 2-byte HEVC NAL unit header (`42 01`) and RBSP bytes.

/// Main profile, 960×540, conformance window cropping.
fn sps_nalu_case() -> (&'static [u8], Sps, (u32, u32)) {
    let payload: &[u8] = &[
        0x01, 0x02, 0x20, 0x00, 0x00, 0x00, 0xb0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7b, 0xa0, 0x07, 0x82, 0x00, 0x88,
        0x7d, 0xb6, 0x71, 0x8b, 0x92, 0x44, 0x80, 0x53, 0x88, 0x88, 0x92, 0xcf, 0x24, 0xa6, 0x92, 0x72, 0xc9, 0x12,
        0x49, 0x22, 0xdc, 0x91, 0xaa, 0x48, 0xfc, 0xa2, 0x23, 0xff, 0x00, 0x01, 0x00, 0x01, 0x6a, 0x02, 0x02, 0x02,
        0x01,
    ];
    let expected = Sps {
        vps_id: 0,
        max_sub_layers_minus1: 0,
        temporal_id_nesting_flag: true,
        profile_tier_level: ProfileTierLevel {
            general_profile_space: 0,
            general_tier_flag: false,
            general_profile_idc: 2,
            general_profile_compatibility_flags: 536_870_912,
            general_constraint_indicator_flags: 193514046488576,
            general_level_idc: 123,
            sub_layers: vec![],
        },
        seq_parameter_set_id: 0,
        chroma_format_idc: 1,
        separate_colour_plane_flag: false,
        pic_width_in_luma_samples: 960,
        pic_height_in_luma_samples: 544,
        conformance_window_flag: true,
        conformance_window: ConformanceWindow {
            left_offset: 0,
            right_offset: 0,
            top_offset: 0,
            bottom_offset: 2,
        },
        bit_depth_luma_minus8: 2,
        bit_depth_chroma_minus8: 2,
        log2_max_pic_order_cnt_lsb_minus4: 6,
        sub_layer_ordering_info_present_flag: false,
        sub_layer_ordering_infos: vec![SubLayerOrderingInfo {
            max_dec_pic_buffering_minus1: 5,
            max_num_reorder_pics: 4,
            max_latency_increase_plus1: 0,
        }],
        log2_min_luma_coding_block_size_minus3: 0,
        log2_diff_max_min_luma_coding_block_size: 3,
    };
    (payload, expected, (960, 540))
}

/// HDR10 profile, 3840×2160, no conformance window.
fn sps_nalu_hdr10_case() -> (&'static [u8], Sps, (u32, u32)) {
    let payload: &[u8] = &[
        0x01, 0x02, 0x20, 0x00, 0x00, 0x00, 0xb0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x9c, 0xa0, 0x01, 0xe0, 0x20, 0x02,
        0x1c, 0x4d, 0x88, 0x15, 0xee, 0x45, 0x95, 0x60, 0x2d, 0x42, 0x44, 0x02, 0x40, 0x20,
    ];
    let expected = Sps {
        vps_id: 0,
        max_sub_layers_minus1: 0,
        temporal_id_nesting_flag: true,
        profile_tier_level: ProfileTierLevel {
            general_profile_space: 0,
            general_tier_flag: false,
            general_profile_idc: 2,
            general_profile_compatibility_flags: 536_870_912,
            general_constraint_indicator_flags: 193514046488576,
            general_level_idc: 156,
            sub_layers: vec![],
        },
        seq_parameter_set_id: 0,
        chroma_format_idc: 1,
        separate_colour_plane_flag: false,
        pic_width_in_luma_samples: 3840,
        pic_height_in_luma_samples: 2160,
        conformance_window_flag: false,
        conformance_window: ConformanceWindow {
            left_offset: 0,
            right_offset: 0,
            top_offset: 0,
            bottom_offset: 0,
        },
        bit_depth_luma_minus8: 2,
        bit_depth_chroma_minus8: 2,
        log2_max_pic_order_cnt_lsb_minus4: 7,
        sub_layer_ordering_info_present_flag: false,
        sub_layer_ordering_infos: vec![SubLayerOrderingInfo {
            max_dec_pic_buffering_minus1: 4,
            max_num_reorder_pics: 2,
            max_latency_increase_plus1: 0,
        }],
        log2_min_luma_coding_block_size_minus3: 0,
        log2_diff_max_min_luma_coding_block_size: 2,
    };
    (payload, expected, (3840, 2160))
}

/// HRD parameters case, 3840×2160 with conformance window cropping.
fn sps_nalu_hrd_case() -> (&'static [u8], Sps, (u32, u32)) {
    let payload: &[u8] = &[
        0x01, 0x01, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x96, 0xa0, 0x01, 0xe0, 0x20, 0x02,
        0x20, 0x7c, 0x4e, 0x5a, 0xd2, 0x90, 0x96, 0x4b, 0x8c, 0x04, 0x04, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00,
        0x65, 0x80, 0x17, 0x79, 0x44, 0x00, 0x01, 0x4f, 0xb1, 0x00, 0x00, 0x04, 0xc4, 0xb3, 0xc4, 0x00,
    ];
    let expected = Sps {
        vps_id: 0,
        max_sub_layers_minus1: 0,
        temporal_id_nesting_flag: true,
        profile_tier_level: ProfileTierLevel {
            general_profile_space: 0,
            general_tier_flag: false,
            general_profile_idc: 1,
            general_profile_compatibility_flags: 1_073_741_824,
            general_constraint_indicator_flags: 0,
            general_level_idc: 150,
            sub_layers: vec![],
        },
        seq_parameter_set_id: 0,
        chroma_format_idc: 1,
        separate_colour_plane_flag: false,
        pic_width_in_luma_samples: 3840,
        pic_height_in_luma_samples: 2176,
        conformance_window_flag: true,
        conformance_window: ConformanceWindow {
            left_offset: 0,
            right_offset: 0,
            top_offset: 0,
            bottom_offset: 8,
        },
        bit_depth_luma_minus8: 0,
        bit_depth_chroma_minus8: 0,
        log2_max_pic_order_cnt_lsb_minus4: 4,
        sub_layer_ordering_info_present_flag: true,
        sub_layer_ordering_infos: vec![SubLayerOrderingInfo {
            max_dec_pic_buffering_minus1: 1,
            max_num_reorder_pics: 0,
            max_latency_increase_plus1: 0,
        }],
        log2_min_luma_coding_block_size_minus3: 1,
        log2_diff_max_min_luma_coding_block_size: 1,
    };
    (payload, expected, (3840, 2160))
}

#[rstest::rstest]
#[case::main_profile_960x540(sps_nalu_case())]
#[case::hdr10_3840x2160(sps_nalu_hdr10_case())]
#[case::hrd_3840x2160(sps_nalu_hrd_case())]
fn parse_sps(#[case] (payload, expected, expected_image_size): (&[u8], Sps, (u32, u32))) {
    let sps = Sps::parse(payload).expect("SPS parsing must succeed");
    assert_eq!(sps.vps_id, expected.vps_id);
    assert_eq!(sps.max_sub_layers_minus1, expected.max_sub_layers_minus1);
    assert_eq!(sps.temporal_id_nesting_flag, expected.temporal_id_nesting_flag);

    // ProfileTierLevel
    let ptl = &sps.profile_tier_level;
    let exp_ptl = &expected.profile_tier_level;
    assert_eq!(ptl.general_profile_space, exp_ptl.general_profile_space);
    assert_eq!(ptl.general_tier_flag, exp_ptl.general_tier_flag);
    assert_eq!(ptl.general_profile_idc, exp_ptl.general_profile_idc);
    assert_eq!(
        ptl.general_profile_compatibility_flags,
        exp_ptl.general_profile_compatibility_flags,
    );
    assert_eq!(
        ptl.general_constraint_indicator_flags,
        exp_ptl.general_constraint_indicator_flags,
    );

    assert_eq!(ptl.general_level_idc, exp_ptl.general_level_idc);
    assert_eq!(ptl.sub_layers.len(), exp_ptl.sub_layers.len());

    assert_eq!(sps.seq_parameter_set_id, expected.seq_parameter_set_id);
    assert_eq!(sps.chroma_format_idc, expected.chroma_format_idc);
    assert_eq!(sps.separate_colour_plane_flag, expected.separate_colour_plane_flag);
    assert_eq!(sps.pic_width_in_luma_samples, expected.pic_width_in_luma_samples);
    assert_eq!(sps.pic_height_in_luma_samples, expected.pic_height_in_luma_samples);
    assert_eq!(sps.conformance_window_flag, expected.conformance_window_flag);
    assert_eq!(
        sps.conformance_window.left_offset,
        expected.conformance_window.left_offset,
    );
    assert_eq!(
        sps.conformance_window.right_offset,
        expected.conformance_window.right_offset,
    );
    assert_eq!(
        sps.conformance_window.top_offset,
        expected.conformance_window.top_offset,
    );
    assert_eq!(
        sps.conformance_window.bottom_offset,
        expected.conformance_window.bottom_offset,
    );
    assert_eq!(sps.bit_depth_luma_minus8, expected.bit_depth_luma_minus8);
    assert_eq!(sps.bit_depth_chroma_minus8, expected.bit_depth_chroma_minus8);
    assert_eq!(
        sps.log2_max_pic_order_cnt_lsb_minus4,
        expected.log2_max_pic_order_cnt_lsb_minus4,
    );
    assert_eq!(
        sps.sub_layer_ordering_info_present_flag,
        expected.sub_layer_ordering_info_present_flag,
    );
    assert_eq!(
        sps.sub_layer_ordering_infos.len(),
        expected.sub_layer_ordering_infos.len(),
    );
    for (got, exp) in sps
        .sub_layer_ordering_infos
        .iter()
        .zip(expected.sub_layer_ordering_infos.iter())
    {
        assert_eq!(got.max_dec_pic_buffering_minus1, exp.max_dec_pic_buffering_minus1);
        assert_eq!(got.max_num_reorder_pics, exp.max_num_reorder_pics);
        assert_eq!(got.max_latency_increase_plus1, exp.max_latency_increase_plus1);
    }
    assert_eq!(
        sps.log2_min_luma_coding_block_size_minus3,
        expected.log2_min_luma_coding_block_size_minus3,
    );
    assert_eq!(
        sps.log2_diff_max_min_luma_coding_block_size,
        expected.log2_diff_max_min_luma_coding_block_size,
    );
    assert_eq!(sps.image_size(), expected_image_size);
}

#[test]
fn read_hevc_slice_sps() {
    let mut info_dict = ReadFrameSliceMetadata::Resolution { width: 0, height: 0 };
    let sps = [
        0x42, 0x01, 0x01, 0x04, 0x08, 0x00, 0x00, 0x03, 0x00, 0xbe, 0x08, 0x00, 0x00, 0x03, 0x00, 0x00, 0x99, 0x90,
        0x00, 0x3c, 0x04, 0x01, 0x10, 0xb1, 0x00, 0x87, 0x72, 0x29, 0x04, 0x57, 0x3f, 0x09, 0xe8, 0x5f, 0x50, 0xba,
        0xb1, 0xb5, 0x70, 0xfa, 0xba, 0x08, 0xd5, 0xd4, 0x13, 0xab, 0xaa, 0x0a, 0xd5, 0xd5, 0x41, 0x7a, 0xba, 0xaa,
        0x0c, 0xd5, 0xd5, 0x54, 0x1b, 0xab, 0xaa, 0xaa, 0x0e, 0xd5, 0xd5, 0x55, 0x41, 0xfa, 0xba, 0xaa, 0xaa, 0x04,
        0x35, 0x75, 0x55, 0x55, 0x29, 0xb8, 0x60, 0x68, 0x08, 0x04,
    ];
    let frame_type = read_hevc_frame_slice(&sps, Some(&mut info_dict));
    assert_eq!(frame_type, FrameType::Sps);
    let ReadFrameSliceMetadata::Resolution { width, height } = info_dict else {
        panic!("Expected resolution metadata to be extracted from SPS");
    };
    assert_eq!(width, 0xF00);
    assert_eq!(height, 0x220);
}

#[test]
fn read_hevc_slice_pps() {
    let pps = [0x44, 0x01, 0xc0, 0x72, 0xf0, 0x5b, 0x24];
    let frame_type = read_hevc_frame_slice(&pps, None);
    assert_eq!(frame_type, FrameType::Pps);
}

#[test]
fn read_hevc_slice_slice() {
    let mut info_dict = ReadFrameSliceMetadata::Resolution { width: 0, height: 0 };
    let slice = [
        0x02, 0x01, 0xd0, 0xd6, 0x02, 0x1a, 0xb8, 0x82, 0x08, 0x20, 0x82, 0x08, 0x20, 0x82, 0x18, 0x81, 0xdb, 0x08,
        0x88, 0x24, 0xd7, 0x6d, 0x60, 0x1a, 0x7b, 0x24, 0x8e, 0xe1, 0x24, 0x16, 0x14, 0x1a, 0x13, 0x05, 0x05, 0x80,
        0x25, 0xae, 0xe5, 0x44, 0x00, 0x00, 0x03, 0x00, 0x00, 0x24, 0x46, 0xfc, 0x72, 0x56, 0xc3, 0x22, 0x00, 0x25,
        0x95, 0x4c, 0x59, 0xae, 0x88, 0x0e, 0x40, 0x6a, 0x70, 0x9a, 0x45, 0xfa, 0x5b, 0x7e, 0xad, 0x67, 0x7c, 0x21,
        0xdb, 0xaf, 0x93, 0x30, 0x00, 0x00, 0x03, 0x00, 0xf6, 0xc8, 0xef, 0xf2, 0x68, 0x32, 0x90, 0x70, 0x48, 0xa7,
        0x11, 0x33, 0xe9, 0xa9, 0x85, 0x74, 0xaa, 0xf9, 0x3e, 0xec, 0x91, 0xa8, 0x41, 0x41, 0xa4, 0x6c, 0xcb, 0x4a,
        0xcf, 0x42, 0xae, 0x6e, 0x15, 0x24, 0x5f, 0x77, 0x41, 0x66, 0x1f, 0xa8, 0x08, 0x87, 0xd0, 0xef, 0x40, 0x70,
        0xff, 0xbf, 0x34, 0xd5, 0x38, 0x3e, 0x5b, 0xd2, 0xf8, 0x30, 0x06, 0xe8, 0x4c, 0x7c, 0x40, 0x29, 0x29, 0x90,
        0x80, 0x8a, 0xc7, 0xe2, 0x57, 0x18, 0xea, 0x90, 0xc0, 0x76, 0xa1, 0xc8, 0xc7, 0xfc, 0x2c, 0xba, 0x01, 0x60,
        0xc3, 0xd8, 0x68, 0x94, 0x13, 0xbe, 0xaa, 0x63, 0xf8, 0x5d, 0x6a, 0x7c, 0x71, 0x16, 0x8d, 0x2c, 0x50, 0x88,
        0xc4, 0x8c, 0x98, 0xd1, 0xa6, 0xf9, 0x56, 0x25, 0xac, 0xff, 0x18, 0xce, 0xe0, 0xd7, 0x0d, 0xbf, 0x6a, 0x49,
        0x72, 0x93, 0x7c, 0x47, 0xcf, 0xd8, 0x8e, 0x9f, 0x1d, 0x51, 0xeb, 0x51, 0x12, 0x45, 0xe8, 0x52, 0x7e, 0x2e,
        0x11, 0xe4, 0x54, 0x16, 0x35, 0x8f, 0xb1, 0x09, 0xdf, 0x40, 0x17, 0xbb, 0xa0, 0x2c, 0x22, 0xde, 0x59, 0xba,
        0x71, 0x34, 0xf8, 0x76, 0x12, 0x6c, 0x9a, 0x02, 0xcd, 0x94, 0x2e, 0x60, 0x71, 0x0b, 0xad, 0x25, 0xfe, 0xe7,
        0x63, 0x02, 0xa6, 0xbb, 0xef, 0xfb, 0xf2, 0xe5, 0x9b, 0x9d, 0xd4, 0xf5, 0x4b, 0x83, 0x5f, 0x1e, 0x76, 0x72,
        0x64, 0xe0, 0xdc, 0xe0, 0xcc, 0xcf, 0xae, 0x03, 0x47, 0x9b, 0x71, 0xba, 0xfe, 0xc1, 0xd3, 0x61, 0xe1, 0xd9,
        0xfb, 0xa3, 0xc0, 0x00, 0x00, 0x03, 0x00, 0x06, 0x92, 0x09, 0x67, 0xd0, 0xc1, 0xd5, 0xf1, 0xcf, 0xc7, 0x7f,
        0x13, 0x6f, 0x49, 0x31, 0xbe, 0xb7, 0xe6, 0x54, 0x81, 0x1e, 0x10, 0x90, 0xb6, 0xc7, 0x21, 0x29, 0x84, 0xf6,
        0xda, 0xc2, 0x87, 0x49, 0x71, 0xc2, 0xa9, 0xc8, 0x8d, 0xc5, 0xfc, 0x5f, 0xa6, 0x9d, 0x69, 0x2c, 0x61, 0x84,
        0x0d, 0x4a, 0x83, 0x99, 0xd4, 0x88, 0x16, 0x0b, 0xb5, 0xd5, 0x9d, 0x95, 0xa7, 0x28, 0x74, 0x6b, 0xe8, 0x8c,
        0xa2, 0x87, 0xbe, 0x10, 0xee, 0x9a, 0x82, 0x06, 0x0d, 0xa0, 0xfc, 0x16, 0x5e, 0x02, 0x5f, 0x10, 0x0f, 0x18,
        0x04, 0xba, 0x65, 0x1f, 0x45, 0xe4, 0x1f, 0xd2, 0x67, 0x7b, 0x57, 0x86, 0xf5, 0x92, 0xe2, 0x96, 0x5b, 0x8c,
        0x3c, 0x23, 0x60, 0x87,
    ];
    let frame_type = read_hevc_frame_slice(&slice, Some(&mut info_dict));
    assert_eq!(frame_type, FrameType::Slice);
    let ReadFrameSliceMetadata::SliceInfo {
        slice_type,
        segment_address,
    } = info_dict
    else {
        panic!("Expected slice metadata to be extracted from slice");
    };
    assert_eq!(slice_type, SliceType::B);
    assert_eq!(segment_address, 0);
}

#[test]
fn read_hevc_slice_slice_non_zero_segment_address() {
    let sps_data = [
        0x42, 0x01, 0x01, 0x02, 0x20, 0x00, 0x00, 0x00, 0xb0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7b, 0xa0, 0x07, 0x82,
        0x00, 0x88, 0x7d, 0xb6, 0x71, 0x8b, 0x92, 0x44, 0x80, 0x53, 0x88, 0x88, 0x92, 0xcf, 0x24, 0xa6, 0x92, 0x72,
        0xc9, 0x12, 0x49, 0x22, 0xdc, 0x91, 0xaa, 0x48, 0xfc, 0xa2, 0x23, 0xff, 0x00, 0x01, 0x00, 0x01, 0x6a, 0x02,
        0x02, 0x02, 0x01,
    ];
    let frame_type = read_hevc_frame_slice(&sps_data, None);
    assert_eq!(frame_type, FrameType::Sps);

    // Read PPS to populate cache
    let pps_data = [0x44, 0x01, 0xC0, 0x50];
    let frame_type = read_hevc_frame_slice(&pps_data, None);
    assert_eq!(frame_type, FrameType::Pps);

    let mut info_dict = ReadFrameSliceMetadata::Resolution { width: 0, height: 0 };
    let slice = [0x02, 0x01, 0x41, 0x57];
    let frame_type = read_hevc_frame_slice(&slice, Some(&mut info_dict));
    assert_eq!(frame_type, FrameType::Slice);
    let ReadFrameSliceMetadata::SliceInfo {
        slice_type,
        segment_address,
    } = info_dict
    else {
        panic!("Expected slice metadata to be extracted from slice");
    };
    assert_eq!(slice_type, SliceType::B);
    assert_eq!(segment_address, 5);
}

#[rstest::rstest]
#[case::invalid_nalu(&[0x00], FrameType::Error)] // too short
#[case::vps(&[0x40, 0x01], FrameType::Vps)] // VPS type 32
#[case::sei_prefix(&[0x4F, 0x01], FrameType::Sei)] // SEI_PREFIX type 39
#[case::sei_suffix(&[0x50, 0x01], FrameType::Sei)] // SEI_SUFFIX type 40
#[case::fu(&[0x62, 0x01], FrameType::Fu)] // FU type 49
#[case::reserved(&[0x3F, 0x01], FrameType::Error)] // Reserved type 31
fn read_hevc_slice(#[case] bytes: &[u8], #[case] expected: FrameType) {
    let ft = read_hevc_frame_slice(bytes, None);
    assert_eq!(ft, expected);
}

/// Helper: builds a wire-format RTP payload for a single NAL unit packet.
fn build_single_nalu_payload(
    nal_unit_type: HevcNalUnitType,
    temporal_id: u8,
    decoding_order: Option<u16>,
    payload: &[u8],
) -> Vec<u8> {
    let header = HevcHeader {
        nal_unit_type,
        temporal_id,
    };
    let mut buf = header.encode_vec().unwrap();
    if let Some(d) = decoding_order {
        buf.extend(DecodingOrder { decoding_order: d }.encode_vec().unwrap());
    }
    buf.extend_from_slice(payload);
    buf
}

/// Helper: builds a wire-format RTP payload for an FU packet.
fn build_fu_payload(
    temporal_id: u8,
    is_start: bool,
    is_end: bool,
    fragment_nalu: HevcNalUnitType,
    decoding_order: Option<u16>,
    payload: &[u8],
) -> Vec<u8> {
    let header = HevcHeader {
        nal_unit_type: HevcNalUnitType::FU,
        temporal_id,
    };
    let fu = FragmentationNalu {
        is_start,
        is_end,
        fragment_nalu,
    };
    let mut buf = header.encode_vec().unwrap();
    buf.extend(fu.encode_vec().unwrap());
    if let Some(decoding_order) = decoding_order {
        buf.extend(DecodingOrder { decoding_order }.encode_vec().unwrap());
    }
    buf.extend_from_slice(payload);
    buf
}

/// Helper: builds a wire-format RTP payload for an AP packet.
fn build_ap_payload(temporal_id: u8, decoding_order: Option<u16>, nalus: &[&[u8]]) -> Vec<u8> {
    let header = HevcHeader {
        nal_unit_type: HevcNalUnitType::AP,
        temporal_id,
    };
    let mut buf = header.encode_vec().unwrap();
    if let Some(decoding_order) = decoding_order {
        buf.extend(DecodingOrder { decoding_order }.encode_vec().unwrap());
    }
    for nalu in nalus {
        let nalu_len: u16 = nalu.len().try_into().unwrap();
        buf.extend(nalu_len.to_be_bytes());
        buf.extend_from_slice(nalu);
    }
    buf
}

#[test]
fn single_nalu_without_decoding_order() {
    let payload = &[0xAA, 0xBB, 0xCC];
    let wire = build_single_nalu_payload(HevcNalUnitType::VPS, 0, None, payload);

    let mut output = Vec::new();
    let mut cursor = ReadCursor::new(&wire);
    let outcome = rtp_process_hevc_packet(&mut cursor, false, &mut output).unwrap();

    assert!(outcome.is_start);
    assert!(outcome.is_end);
    assert_eq!(outcome.decoding_order, None);

    // Output should be: 4-byte length + 2-byte header + payload
    assert_eq!(output.len(), 4 + 2 + payload.len());
    // Length prefix should cover header + payload
    let len = u32::from_be_bytes(output[0..4].try_into().unwrap());
    let len: usize = len.try_into().unwrap();
    assert_eq!(len, 2 + payload.len());
}

#[test]
fn single_nalu_with_decoding_order() {
    let payload = &[0x01, 0x02];
    let wire = build_single_nalu_payload(HevcNalUnitType::VPS, 0, Some(42), payload);

    let mut output = Vec::new();
    let mut cursor = ReadCursor::new(&wire);
    let outcome = rtp_process_hevc_packet(&mut cursor, true, &mut output).unwrap();

    assert!(outcome.is_start);
    assert!(outcome.is_end);
    assert_eq!(outcome.decoding_order, Some(42));
    assert_eq!(output.len(), 4 + 2 + payload.len());
}

#[test]
fn single_nalu_filler_data_skips_decoding_order() {
    let payload = &[0xFF];
    let wire = build_single_nalu_payload(HevcNalUnitType::FD, 0, None, payload);

    let mut output = Vec::new();
    let mut cursor = ReadCursor::new(&wire);
    let outcome = rtp_process_hevc_packet(&mut cursor, true, &mut output).unwrap();

    // FD type should not read decoding order even when is_decoding_order_present=true
    assert_eq!(outcome.decoding_order, None);
    assert!(outcome.is_start);
    assert!(outcome.is_end);
}

#[test]
fn fu_start_fragment() {
    let payload = &[0xDE, 0xAD];
    let wire = build_fu_payload(0, true, false, HevcNalUnitType::SPS, Some(7), payload);

    let mut output = Vec::new();
    let mut cursor = ReadCursor::new(&wire);
    let outcome = rtp_process_hevc_packet(&mut cursor, true, &mut output).unwrap();

    assert!(outcome.is_start);
    assert!(!outcome.is_end);
    assert_eq!(outcome.decoding_order, Some(7));

    // Start fragment: 4-byte length prefix + 2-byte reconstructed header + payload
    assert_eq!(output.len(), 4 + 2 + payload.len());
    let len = u32::from_be_bytes(output[0..4].try_into().unwrap());
    let len: usize = len.try_into().unwrap();
    assert_eq!(len, 2 + payload.len());
}

#[test]
fn fu_continuation_fragment() {
    let payload = &[0xCA, 0xFE];
    let wire = build_fu_payload(0, false, false, HevcNalUnitType::SPS, Some(7), payload);

    let mut output = Vec::new();
    let mut cursor = ReadCursor::new(&wire);
    let outcome = rtp_process_hevc_packet(&mut cursor, true, &mut output).unwrap();

    assert!(!outcome.is_start);
    assert!(!outcome.is_end);
    assert_eq!(outcome.decoding_order, Some(7));

    // Continuation fragment: only raw payload, no length prefix or header
    assert_eq!(output.len(), payload.len());
    assert_eq!(&output, payload);
}

#[test]
fn fu_end_fragment() {
    let payload = &[0xBE, 0xEF];
    let wire = build_fu_payload(0, false, true, HevcNalUnitType::SPS, Some(7), payload);

    let mut output = Vec::new();
    let mut cursor = ReadCursor::new(&wire);
    let outcome = rtp_process_hevc_packet(&mut cursor, true, &mut output).unwrap();

    assert!(!outcome.is_start);
    assert!(outcome.is_end);
    assert_eq!(outcome.decoding_order, Some(7));

    // End fragment: only raw payload
    assert_eq!(output.len(), payload.len());
    assert_eq!(&output, payload);
}

#[test]
fn fu_without_decoding_order() {
    let payload = &[0x11];
    let wire = build_fu_payload(0, true, true, HevcNalUnitType::SPS, None, payload);

    let mut output = Vec::new();
    let mut cursor = ReadCursor::new(&wire);
    let outcome = rtp_process_hevc_packet(&mut cursor, false, &mut output).unwrap();

    assert!(outcome.is_start);
    assert!(outcome.is_end);
    assert_eq!(outcome.decoding_order, None);
}

#[test]
fn ap_packet_without_decoding_order() {
    let nalu1 = &[0xAA, 0xBB];
    let nalu2 = &[0xCC, 0xDD, 0xEE];
    let wire = build_ap_payload(1, None, &[nalu1, nalu2]);

    let mut output = Vec::new();
    let mut cursor = ReadCursor::new(&wire);
    let outcome = rtp_process_hevc_packet(&mut cursor, false, &mut output).unwrap();

    assert!(outcome.is_start);
    assert!(outcome.is_end);
    assert_eq!(outcome.decoding_order, None);

    // AP AVCC output: for each NALU, 4-byte length prefix + NALU data
    let expected_len = (4 + nalu1.len()) + (4 + nalu2.len());
    assert_eq!(output.len(), expected_len);

    // Verify first NALU
    let len1 = u32::from_be_bytes(output[0..4].try_into().unwrap());
    let len1: usize = len1.try_into().unwrap();
    assert_eq!(len1, nalu1.len());
    assert_eq!(&output[4..][..len1], nalu1);

    // Verify second NALU
    let off = 4 + len1;
    let len2 = u32::from_be_bytes(output[off..off + 4].try_into().unwrap());
    let len2: usize = len2.try_into().unwrap();
    assert_eq!(len2, nalu2.len());
    assert_eq!(&output[off + 4..][..len2], nalu2);
}

#[test]
fn ap_packet_with_decoding_order() {
    let nalu1 = &[0x01];
    let wire = build_ap_payload(1, Some(100), &[nalu1]);

    let mut output = Vec::new();
    let mut cursor = ReadCursor::new(&wire);
    let outcome = rtp_process_hevc_packet(&mut cursor, true, &mut output).unwrap();

    assert!(outcome.is_start);
    assert!(outcome.is_end);
    assert_eq!(outcome.decoding_order, Some(100));

    assert_eq!(output.len(), 4 + nalu1.len());
}

#[test]
fn output_appends_to_existing_buffer() {
    let payload = &[0x01];
    let wire = build_single_nalu_payload(HevcNalUnitType::VPS, 0, None, payload);

    let mut output = vec![0xFF; 3]; // pre-existing data
    let mut cursor = ReadCursor::new(&wire);
    rtp_process_hevc_packet(&mut cursor, false, &mut output).unwrap();

    // Pre-existing data should be preserved
    assert_eq!(&output[..3], &[0xFF, 0xFF, 0xFF]);
    assert_eq!(output.len(), 3 + 4 + 2 + payload.len());
}

#[test]
fn fu_start_reconstructs_correct_nal_header() {
    let payload = &[0x01, 0x02, 0x03];
    let temporal_id = 0u8;
    let wire = build_fu_payload(temporal_id, true, false, HevcNalUnitType::SPS, None, payload);

    let mut output = Vec::new();
    let mut cursor = ReadCursor::new(&wire);
    rtp_process_hevc_packet(&mut cursor, false, &mut output).unwrap();

    // Verify reconstructed header bytes (after 4-byte length prefix)
    // byte1: (nal_unit_type << 1) & 0x7F = (33 << 1) & 0x7F = 66 = 0x42
    // byte2: temporal_id + 1 = 1
    assert_eq!(output[4], 0x42); // SPS NAL type encoded
    assert_eq!(output[5], temporal_id + 1);
    // Payload follows
    assert_eq!(&output[6..], payload);
}
