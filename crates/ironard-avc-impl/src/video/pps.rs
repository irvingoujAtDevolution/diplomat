use anyhow::{Context as _, bail};
use bitreader::BitReader;

use crate::video::sps::MAX_SPS_COUNT;

pub const MAX_PPS_COUNT: usize = 64;

use super::hevc::{read_unsigned_exp_golomb, remove_emulation_bytes};

/// HEVC Picture Parameter Set RBSP (`pic_parameter_set_rbsp()`).
///
/// Parsed from the PPS NAL unit body as defined in
/// [ITU-T H.265 §7.3.2.3](https://www.itu.int/rec/T-REC-H.265).
#[derive(Debug)]
pub struct Pps {
    /// INVARIANT: `pps_id < MAX_PPS_COUNT` (i.e., in `[0, 63]`).
    pub pps_id: u8,
    /// INVARIANT: `sps_id < MAX_SPS_COUNT` (i.e., in `[0, 15]`).
    pub sps_id: u8,
    pub dependent_slice_segments_enabled_flag: bool,
    pub output_flag_present_flag: bool,
    pub extra_slice_header_bits: u8,
}

impl Pps {
    /// Parses the HEVC PPS RBSP syntax from raw NALU body bytes.
    ///
    /// Follows the HEVC PPS RBSP syntax defined in ITU-T H.265 §7.3.2.3.
    /// Reference Go implementation: <https://github.com/eluv-io/mp4ff/blob/c6bbb3d2fa174843a15b51b8e1ccfee80a4c93da/hevc/pps.go>
    pub fn parse(data: &[u8]) -> anyhow::Result<Self> {
        let data = remove_emulation_bytes(data);

        let mut bit_reader = BitReader::new(&data);

        let pps_id = read_unsigned_exp_golomb(&mut bit_reader).context("failed to read pps_id")?;
        let pps_id: u8 = pps_id.try_into().context("pps_id is too large")?;
        if usize::from(pps_id) >= MAX_PPS_COUNT {
            bail!("invalid pps_id: {pps_id}, must be in [0, 63]");
        }

        let sps_id = read_unsigned_exp_golomb(&mut bit_reader).context("failed to read sps_id")?;
        let sps_id: u8 = sps_id.try_into().context("sps_id is too large")?;
        if usize::from(sps_id) >= MAX_SPS_COUNT {
            bail!("invalid sps_id: {sps_id}, must be in [0, 15]");
        }
        let dependent_slice_segments_enabled_flag = bit_reader
            .read_bool()
            .context("failed to read dependent_slice_segments_enabled_flag")?;
        let output_flag_present_flag = bit_reader
            .read_bool()
            .context("failed to read output_flag_present_flag")?;
        let extra_slice_header_bits = bit_reader
            .read_u8(3)
            .context("failed to read extra_slice_header_bits")?;

        Ok(Pps {
            pps_id,
            sps_id,
            dependent_slice_segments_enabled_flag,
            output_flag_present_flag,
            extra_slice_header_bits,
        })
    }
}
