use anyhow::{Context as _, bail};
use bitreader::BitReader;
use ironard_avc_pdu::HevcNalUnitType;

use super::hevc::{PpsCacheEntry, SpsCacheEntry, read_unsigned_exp_golomb, remove_emulation_bytes};
use crate::video::pps::MAX_PPS_COUNT;
use crate::video::sps::MAX_SPS_COUNT;

#[derive(Debug, PartialEq, Eq, Hash, Clone, Copy)]
pub enum SliceType {
    B,
    P,
    I,
}

#[derive(Debug)]
pub struct Slice {
    pub slice_type: Option<SliceType>,
    pub no_output_of_prior_pics_flag: Option<bool>,
    pub segment_address: Option<u32>,
}

impl Slice {
    /// Parses an HEVC slice segment header from the raw NAL unit body (without the 2-byte NAL header).
    ///
    /// Returns `Ok(Some(slice))` on success, or `Ok(None)` when `deep_parsing` is `true` and the slice
    /// is a dependent slice segment that cannot be decoded independently.
    ///
    /// When `deep_parsing` is `false`, only the PPS/SPS lookup and `no_output_of_prior_pics_flag`
    /// are extracted; `slice_type` and `segment_address` will be `None`. When `true`, the full
    /// slice header is parsed to extract the slice type and segment address.
    ///
    /// # Errors
    ///
    /// Returns an error if the bitstream is malformed or references an invalid PPS/SPS id.
    // NOTE: The parsing based on Go's implementation - https://github.com/eluv-io/mp4ff/blob/c6bbb3d2fa174843a15b51b8e1ccfee80a4c93da/hevc/slice.go#L111.
    pub fn parse(
        data: &[u8],
        nalu_type: HevcNalUnitType,
        pps_map: &[PpsCacheEntry; MAX_PPS_COUNT],
        sps_map: &[SpsCacheEntry; MAX_SPS_COUNT],
        deep_parsing: bool,
    ) -> anyhow::Result<Option<Self>> {
        let data = remove_emulation_bytes(data);
        let mut bit_reader = BitReader::new(&data);

        let first_slice_segment_in_pic_flag = bit_reader
            .read_bool()
            .context("failed to read FirstSliceSegmentInPicFlag")?;

        let no_output_of_prior_pics_flag = if nalu_type.is_irap_vcl() {
            Some(
                bit_reader
                    .read_bool()
                    .context("failed to read NoOutputOfPriorPicsFlag")?,
            )
        } else {
            None
        };

        let pps_id = read_unsigned_exp_golomb(&mut bit_reader).context("failed to read PicParameterSetId")?;
        let pps_id: u8 = pps_id.try_into().context("pps_id too large")?;
        // NOTE: AVConference doesn't verify that cache is default or has been initialized
        // (via `is_initialized` flag in a cache entry), so we don't do it either.
        let Some(pps_cache) = pps_map.get(usize::from(pps_id)) else {
            bail!("invalid pps_id: {pps_id}, must be in [0, 63]");
        };
        let Some(sps_cache) = sps_map.get(usize::from(pps_cache.sps_id)) else {
            bail!("invalid sps_id: {}, must be in [0, 15]", pps_cache.sps_id);
        };

        if !deep_parsing {
            return Ok(Some(Self {
                slice_type: None,
                no_output_of_prior_pics_flag,
                segment_address: None,
            }));
        }

        let segment_address = if !first_slice_segment_in_pic_flag {
            let independent_slice_segment = if pps_cache.dependent_slice_segments_enabled_flag {
                !bit_reader
                    .read_bool()
                    .context("failed to read DependentSliceSegmentFlag")?
            } else {
                true
            };

            // A dependent slice segment is a special kind of slice that does not contain a full slice header
            // and cannot be decoded independently.
            // We bail out parsing the slice if we encounter a dependent slice segment,
            // the same way VideoProcessing does it.
            if !independent_slice_segment {
                return Ok(None);
            }

            let shift_amount = sps_cache
                .log2_min_luma_coding_block_size_minus3
                .checked_add(3)
                .and_then(|s| s.checked_add(sps_cache.log2_diff_max_min_luma_coding_block_size))
                .context("shift_amount overflow: SPS log2 block size fields are out of range")?;
            let ctb_size_y = 1u32
                .checked_shl(shift_amount)
                .context("ctb_size_y shift overflow: SPS log2 block size fields are out of range")?;

            let pic_size_ctbs_y = sps_cache
                .pic_width_in_luma_samples
                .div_ceil(ctb_size_y)
                .saturating_mul(sps_cache.pic_height_in_luma_samples.div_ceil(ctb_size_y));

            let bits_count = ceil_log2(pic_size_ctbs_y);
            bit_reader
                .read_u32(bits_count)
                .context("failed to read SliceSegmentAddress")?
        } else {
            0
        };

        if pps_cache.extra_slice_header_bits != 0 {
            bit_reader
                .skip(u64::from(pps_cache.extra_slice_header_bits))
                .context("failed to read ExtraSliceHeaderBits")?;
        }

        let slice_type = match read_unsigned_exp_golomb(&mut bit_reader).context("failed to read slice type")? {
            0 => SliceType::B,
            1 => SliceType::P,
            2 => SliceType::I,
            value => bail!("unknown slice type: {}", value),
        };

        Ok(Some(Self {
            slice_type: Some(slice_type),
            no_output_of_prior_pics_flag,
            segment_address: Some(segment_address),
        }))
    }
}

/// Returns number of bits needed to encode `n` value (`Ceil(Log2(n))`).
fn ceil_log2(n: u32) -> u8 {
    if n <= 1 {
        return 0;
    }
    #[expect(
        clippy::as_conversions,
        reason = "the value result can't be bigger than 32, so overflow is not possible"
    )]
    {
        (u32::BITS - (n - 1).leading_zeros()) as u8
    }
}
