use anyhow::{Context as _, bail};
use bitreader::BitReader;

use super::hevc::{read_unsigned_exp_golomb, remove_emulation_bytes};

pub const MAX_SPS_COUNT: usize = 16;

#[derive(Debug, Clone, Default)]
pub struct SubLayerOrderingInfo {
    pub max_dec_pic_buffering_minus1: u32,
    pub max_num_reorder_pics: u32,
    pub max_latency_increase_plus1: u32,
}

#[derive(Debug, Clone, Default)]
pub struct ConformanceWindow {
    pub left_offset: u32,
    pub right_offset: u32,
    pub top_offset: u32,
    pub bottom_offset: u32,
}

/// HEVC Sequence Parameter Set RBSP (`seq_parameter_set_rbsp()`).
///
/// Parsed from the SPS NAL unit body as defined in
/// [ITU-T H.265 §7.3.2.2](https://www.itu.int/rec/T-REC-H.265).
#[derive(Debug, Clone)]
pub struct Sps {
    pub vps_id: u8,
    pub max_sub_layers_minus1: u8,
    pub temporal_id_nesting_flag: bool,
    pub profile_tier_level: ProfileTierLevel,
    /// INVARIANT: `sps_id < MAX_SPS_COUNT` (i.e., in `[0, 15]`).
    pub seq_parameter_set_id: u8,
    pub chroma_format_idc: u32,
    pub separate_colour_plane_flag: bool,
    pub pic_width_in_luma_samples: u32,
    pub pic_height_in_luma_samples: u32,
    pub conformance_window_flag: bool,
    pub conformance_window: ConformanceWindow,
    pub bit_depth_luma_minus8: u32,
    pub bit_depth_chroma_minus8: u32,
    pub log2_max_pic_order_cnt_lsb_minus4: u32,
    pub sub_layer_ordering_info_present_flag: bool,
    pub sub_layer_ordering_infos: Vec<SubLayerOrderingInfo>,
    pub log2_min_luma_coding_block_size_minus3: u32,
    pub log2_diff_max_min_luma_coding_block_size: u32,
}

impl Sps {
    /// Parses an HEVC Sequence Parameter Set RBSP from raw NAL unit payload bytes.
    ///
    /// The input `data` must be the body of an SPS NAL unit (after the 2-byte NAL header),
    /// as defined in [ITU-T H.265 §7.3.2.2].
    ///
    /// Emulation prevention bytes (0x03 after two consecutive zero bytes) are automatically
    /// stripped before parsing.
    ///
    /// # Errors
    ///
    /// Returns an error if the bitstream is truncated or contains values that cannot be
    /// represented in the expected field widths.
    ///
    /// [ITU-T H.265 §7.3.2.2]: https://www.itu.int/rec/T-REC-H.265
    // NOTE: The parsing based on Go's implementation:
    // https://github.com/eluv-io/mp4ff/blob/c6bbb3d2fa174843a15b51b8e1ccfee80a4c93da/hevc/sps.go#L308.
    pub fn parse(data: &[u8]) -> anyhow::Result<Self> {
        let data = remove_emulation_bytes(data);
        let mut bit_reader = BitReader::new(&data);

        let vps_id = bit_reader.read_u8(4).context("failed to read vps_id")?;
        let max_sub_layers_minus1 = bit_reader.read_u8(3).context("failed to read max_sub_layers_minus1")?;
        let temporal_id_nesting_flag = bit_reader
            .read_bool()
            .context("failed to read temporal_id_nesting_flag")?;

        let profile_tier_level = ProfileTierLevel::parse(&mut bit_reader, true, max_sub_layers_minus1)?;

        let seq_parameter_set_id = read_unsigned_exp_golomb(&mut bit_reader).context("failed to read sps_id")?;
        let seq_parameter_set_id: u8 = seq_parameter_set_id.try_into().context("sps_id is too large")?;
        if usize::from(seq_parameter_set_id) >= MAX_SPS_COUNT {
            bail!("invalid seq_parameter_set_id: {seq_parameter_set_id}, must be in [0, 15]");
        }
        let chroma_format_idc =
            read_unsigned_exp_golomb(&mut bit_reader).context("failed to read chroma_format_idc")?;

        let separate_colour_plane_flag = if chroma_format_idc == 3 {
            bit_reader
                .read_bool()
                .context("failed to read separate_colour_plane_flag")?
        } else {
            false
        };

        let pic_width_in_luma_samples =
            read_unsigned_exp_golomb(&mut bit_reader).context("failed to read pic_width_in_luma_samples")?;
        let pic_height_in_luma_samples =
            read_unsigned_exp_golomb(&mut bit_reader).context("failed to read pic_height_in_luma_samples")?;

        let conformance_window_flag = bit_reader
            .read_bool()
            .context("failed to read conformance_window_flag")?;

        let conformance_window = if conformance_window_flag {
            let left_offset =
                read_unsigned_exp_golomb(&mut bit_reader).context("failed to read conf_win_left_offset")?;
            let right_offset =
                read_unsigned_exp_golomb(&mut bit_reader).context("failed to read conf_win_right_offset")?;
            let top_offset = read_unsigned_exp_golomb(&mut bit_reader).context("failed to read conf_win_top_offset")?;
            let bottom_offset =
                read_unsigned_exp_golomb(&mut bit_reader).context("failed to read conf_win_bottom_offset")?;

            ConformanceWindow {
                left_offset,
                right_offset,
                top_offset,
                bottom_offset,
            }
        } else {
            ConformanceWindow::default()
        };

        let bit_depth_luma_minus8 =
            read_unsigned_exp_golomb(&mut bit_reader).context("failed to read bit_depth_luma_minus8")?;
        let bit_depth_chroma_minus8 =
            read_unsigned_exp_golomb(&mut bit_reader).context("failed to read bit_depth_chroma_minus8")?;
        let log2_max_pic_order_cnt_lsb_minus4 =
            read_unsigned_exp_golomb(&mut bit_reader).context("failed to read log2_max_pic_order_cnt_lsb_minus4")?;

        let sub_layer_ordering_info_present_flag = bit_reader
            .read_bool()
            .context("failed to read sub_layer_ordering_info_present_flag")?;

        let start_value = if sub_layer_ordering_info_present_flag {
            0
        } else {
            max_sub_layers_minus1
        };

        let sub_layer_ordering_info_count = usize::from(max_sub_layers_minus1 + 1 - start_value);
        let mut sub_layer_ordering_infos = Vec::with_capacity(sub_layer_ordering_info_count);
        for _ in 0..sub_layer_ordering_info_count {
            let max_dec_pic_buffering_minus1 =
                read_unsigned_exp_golomb(&mut bit_reader).context("failed to read max_dec_pic_buffering_minus1")?;
            let max_num_reorder_pics =
                read_unsigned_exp_golomb(&mut bit_reader).context("failed to read max_num_reorder_pics")?;
            let max_latency_increase_plus1 =
                read_unsigned_exp_golomb(&mut bit_reader).context("failed to read max_latency_increase_plus1")?;
            sub_layer_ordering_infos.push(SubLayerOrderingInfo {
                max_dec_pic_buffering_minus1,
                max_num_reorder_pics,
                max_latency_increase_plus1,
            });
        }

        let log2_min_luma_coding_block_size_minus3 = read_unsigned_exp_golomb(&mut bit_reader)
            .context("failed to read log2_min_luma_coding_block_size_minus3")?;
        let log2_diff_max_min_luma_coding_block_size = read_unsigned_exp_golomb(&mut bit_reader)
            .context("failed to read log2_diff_max_min_luma_coding_block_size")?;

        Ok(Sps {
            vps_id,
            max_sub_layers_minus1,
            temporal_id_nesting_flag,
            profile_tier_level,
            seq_parameter_set_id,
            chroma_format_idc,
            separate_colour_plane_flag,
            pic_width_in_luma_samples,
            pic_height_in_luma_samples,
            conformance_window_flag,
            conformance_window,
            bit_depth_luma_minus8,
            bit_depth_chroma_minus8,
            log2_max_pic_order_cnt_lsb_minus4,
            sub_layer_ordering_info_present_flag,
            sub_layer_ordering_infos,
            log2_min_luma_coding_block_size_minus3,
            log2_diff_max_min_luma_coding_block_size,
        })
    }

    /// Computes the actual picture dimensions by subtracting the conformance window
    /// cropping offsets scaled by the chroma sub-sampling factors.
    pub fn image_size(&self) -> (u32, u32) {
        let (sub_width_c, sub_height_c): (u32, u32) = match self.chroma_format_idc {
            1 => (2, 2), // 4:2:0
            2 => (2, 1), // 4:2:2
            _ => (1, 1),
        };

        let conformance_window_width_scaled = sub_width_c.saturating_mul(
            self.conformance_window
                .left_offset
                .saturating_add(self.conformance_window.right_offset),
        );

        let conformance_window_height_scaled = sub_height_c.saturating_mul(
            self.conformance_window
                .top_offset
                .saturating_add(self.conformance_window.bottom_offset),
        );

        let width = self
            .pic_width_in_luma_samples
            .saturating_sub(conformance_window_width_scaled);
        let height = self
            .pic_height_in_luma_samples
            .saturating_sub(conformance_window_height_scaled);

        (width, height)
    }
}

#[derive(Debug, Clone, Default)]
pub struct SubLayer {
    pub profile_present: bool,
    pub level_present: bool,
    pub profile_space: u8,
    pub tier_flag: bool,
    pub profile_idc: u8,
    pub profile_compatibility_flags: u32,
    pub constraint_flags: u64,
    pub level_idc: u8,
}

#[derive(Debug, Clone, Default)]
pub struct ProfileTierLevel {
    pub general_profile_space: u8,
    pub general_tier_flag: bool,
    pub general_profile_idc: u8,
    pub general_profile_compatibility_flags: u32,
    pub general_constraint_indicator_flags: u64,
    pub general_level_idc: u8,
    pub sub_layers: Vec<SubLayer>,
}

impl ProfileTierLevel {
    /// Parses the HEVC `profile_tier_level` syntax element (ITU-T H.265 §7.3.3),
    /// advancing the bit reader past all its fields.
    fn parse(
        bit_reader: &mut BitReader<'_>,
        profile_present_flag: bool,
        max_sub_layers_minus1: u8,
    ) -> anyhow::Result<ProfileTierLevel> {
        let mut ptl = ProfileTierLevel::default();

        if profile_present_flag {
            ptl.general_profile_space = bit_reader.read_u8(2).context("failed to read general_profile_space")?;
            ptl.general_tier_flag = bit_reader.read_bool().context("failed to read general_tier_flag")?;
            ptl.general_profile_idc = bit_reader.read_u8(5).context("failed to read general_profile_idc")?;
            ptl.general_profile_compatibility_flags = bit_reader
                .read_u32(32)
                .context("failed to read general_profile_compatibility_flags")?;
            ptl.general_constraint_indicator_flags = bit_reader
                .read_u64(48)
                .context("failed to read general_constraint_indicator_flags")?;
        }

        ptl.general_level_idc = bit_reader.read_u8(8).context("failed to read general_level_idc")?;

        if max_sub_layers_minus1 == 0 {
            return Ok(ptl);
        }

        let mut sub_layers: Vec<SubLayer> = vec![Default::default(); usize::from(max_sub_layers_minus1)];
        for sub_layer in sub_layers.iter_mut() {
            sub_layer.profile_present = bit_reader
                .read_bool()
                .context("failed to read sub_layer_profile_present_flag")?;
            sub_layer.level_present = bit_reader
                .read_bool()
                .context("failed to read sub_layer_level_present_flag")?;
        }

        if max_sub_layers_minus1 < 8 {
            let nr_reserved_zero_bits = u64::from(2 * (8 - max_sub_layers_minus1));
            bit_reader
                .skip(nr_reserved_zero_bits)
                .with_context(|| format!("failed to skip {nr_reserved_zero_bits} reserved zero bits"))?;
        }

        for sub_layer in &mut sub_layers {
            if sub_layer.profile_present {
                sub_layer.profile_space = bit_reader
                    .read_u8(2)
                    .context("failed to read sub_layer_profile_space")?;
                sub_layer.tier_flag = bit_reader.read_bool().context("failed to read sub_layer_tier_flag")?;
                sub_layer.profile_idc = bit_reader.read_u8(5).context("failed to read sub_layer_profile_idc")?;
                sub_layer.profile_compatibility_flags = bit_reader
                    .read_u32(32)
                    .context("failed to read sub_layer_profile_compatibility_flags")?;

                sub_layer.constraint_flags = bit_reader
                    .read_u64(48)
                    .context("failed to read sub_layer_constraint_flags")?;
            }
            if sub_layer.level_present {
                sub_layer.level_idc = bit_reader.read_u8(8).context("failed to read sub_layer_level_idc")?;
            }
        }

        ptl.sub_layers = sub_layers;

        Ok(ptl)
    }
}
