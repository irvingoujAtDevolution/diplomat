use core::ops::Deref as _;
use std::sync::{LazyLock, Mutex};

use anyhow::{Context as _, bail};
use bitreader::BitReader;
use ironard_avc_pdu::{AggregationPacket, DecodingOrder, FragmentationNalu, HevcHeader, HevcNalUnitType};
use ironvnc_core::{Decode as _, ReadCursor, WriteCursor};
use tracing::{error, trace};

use super::pps::{MAX_PPS_COUNT, Pps};
use super::slice::{Slice, SliceType};
use super::sps::{MAX_SPS_COUNT, Sps};
use crate::video::video_handle::FrameType;

pub static SPS_CACHE: LazyLock<Mutex<[SpsCacheEntry; MAX_SPS_COUNT]>> =
    LazyLock::new(|| Mutex::new([SpsCacheEntry::default(); MAX_SPS_COUNT]));

pub static PPS_CACHE: LazyLock<Mutex<[PpsCacheEntry; MAX_PPS_COUNT]>> =
    LazyLock::new(|| Mutex::new([PpsCacheEntry::default(); MAX_PPS_COUNT]));

/// Result of processing a single RTP-encapsulated HEVC packet via [`rtp_process_hevc_packet`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct ProcessedHevcPacketOutcome {
    /// Decoding order extracted from the packet, or `None` when the decoding order
    /// field is not present (either globally disabled or the NAL type is filler data).
    pub decoding_order: Option<u16>,
    /// Whether this packet contains the start of a NAL unit.
    ///
    /// `true` for FU start fragments and for standalone (non-fragmented) packets.
    pub is_start: bool,
    /// Whether this packet contains the end of a NAL unit.
    ///
    /// `true` for FU end fragments and for standalone (non-fragmented) packets.
    pub is_end: bool,
}

/// Processes a single RTP payload containing an HEVC packet and appends the resulting
/// length-prefixed NAL unit data to the output buffer.
///
/// Handles three HEVC RTP packetization modes defined in [RFC 7798]:
/// - **FU (Fragmentation Unit, type 49)**: A single NAL unit split across multiple RTP packets.
///   On the start fragment, a 4-byte length prefix and a reconstructed 2-byte NAL header are written;
///   the prefix value at this point covers the reconstructed 2-byte NAL header plus the start
///   fragment's payload. Continuation and end fragments append only their raw payload bytes.
///   **The caller is responsible for patching the 4-byte length prefix after the final (end)
///   fragment has been appended**, so that it reflects the total reconstructed NAL unit size.
///   The caller should record `output.len()` immediately before calling this function for the
///   start fragment to obtain the patch offset. If a FU is both start and end (`is_start &&
///   is_end`), the reconstructed NAL unit is complete after that call and no later patching is needed.
/// - **AP (Aggregation Packet, type 48)**: Multiple NAL units aggregated in one RTP packet.
///   Each aggregated NALU is extracted and written with its own 4-byte length prefix.
/// - **Single NAL unit (all other types)**: One complete NAL unit per RTP packet.
///   Written with a 4-byte length prefix followed by the reconstructed 2-byte NAL header and payload.
///
/// # Errors
///
/// Returns an error if:
/// - The HEVC RTP header cannot be decoded (malformed or truncated input).
/// - The fragmentation NAL unit header cannot be decoded (FU packets only).
/// - The decoding order field cannot be decoded (when `is_decoding_order_present` is `true`).
/// - The aggregation packet body cannot be decoded (AP packets only).
/// - AVCC framing of the NAL unit data fails (e.g., length overflow).
///
/// [RFC 7798]: https://datatracker.ietf.org/doc/html/rfc7798
pub fn rtp_process_hevc_packet(
    cursor: &mut ReadCursor<'_>,
    is_decoding_order_present: bool,
    output: &mut Vec<u8>,
) -> Result<ProcessedHevcPacketOutcome, ironvnc_core::Error> {
    let header = HevcHeader::decode_cursor(cursor)?;

    // For FU packets the fragmentation header sits between the HEVC header
    // and the decoding order on the wire, so it must be consumed first.
    let fragmentation_nalu = if header.nal_unit_type == HevcNalUnitType::FU {
        Some(FragmentationNalu::decode_cursor(cursor)?)
    } else {
        None
    };

    // Filler data NAL units never carry a decoding order field,
    // even when `is_decoding_order_present` is true.
    let decoding_order = if is_decoding_order_present && header.nal_unit_type != HevcNalUnitType::FD {
        Some(DecodingOrder::decode_cursor(cursor)?.decoding_order)
    } else {
        None
    };

    let (is_start, is_end) = match header.nal_unit_type {
        HevcNalUnitType::FU => {
            let Some(fragmentation_nalu) = fragmentation_nalu else {
                unreachable!("fragmentation_nalu is always Some when nal_unit_type is FU");
            };

            let payload = cursor.read_remaining();
            let nalu_data_len = fragmentation_nalu.avcc_framed_length(payload.len());

            // Write the defragmented NALU data (length prefix + reconstructed header for start, raw payload otherwise).
            let write_start = output.len();
            output.resize(write_start + nalu_data_len, 0);
            let mut dst = WriteCursor::new(&mut output[write_start..]);
            if let Err(e) = fragmentation_nalu.encode_avcc_framed(header.temporal_id, payload, &mut dst) {
                output.truncate(write_start);
                return Err(e);
            }

            (fragmentation_nalu.is_start, fragmentation_nalu.is_end)
        }
        HevcNalUnitType::AP => {
            let ap = AggregationPacket::decode_cursor(cursor)?;
            let ap_len = ap.avcc_framed_length();

            let write_start = output.len();
            output.resize(write_start + ap_len, 0);
            let mut dst = WriteCursor::new(&mut output[write_start..]);
            if let Err(err) = ap.encode_avcc_framed(&mut dst) {
                output.truncate(write_start);
                return Err(err);
            }

            (true, true)
        }
        _ => {
            // Single NAL unit packet.
            let payload = cursor.read_remaining();
            let nalu_data_len = HevcHeader::avcc_framed_length(payload.len());

            let write_start = output.len();
            output.resize(write_start + nalu_data_len, 0);
            let mut dst = WriteCursor::new(&mut output[write_start..]);
            if let Err(err) = header.encode_avcc_framed(payload, &mut dst) {
                output.truncate(write_start);
                return Err(err);
            }

            (true, true)
        }
    };

    Ok(ProcessedHevcPacketOutcome {
        decoding_order,
        is_start,
        is_end,
    })
}

#[derive(Debug, Copy, Clone, Default)]
pub struct SpsCacheEntry {
    pub log2_min_luma_coding_block_size_minus3: u32,
    pub log2_diff_max_min_luma_coding_block_size: u32,
    pub pic_width_in_luma_samples: u32,
    pub pic_height_in_luma_samples: u32,
    pub is_initialized: bool,
}

#[derive(Debug, Copy, Clone, Default)]
pub struct PpsCacheEntry {
    pub dependent_slice_segments_enabled_flag: bool,
    /// INVARIANT: `sps_id < MAX_SPS_COUNT` (i.e., in `[0, 15]`).
    pub sps_id: u8,
    pub extra_slice_header_bits: u8,
    pub is_initialized: bool,
}

#[derive(PartialEq, Debug, Eq, Hash, Clone, Copy)]
pub enum ReadFrameSliceMetadata {
    Resolution {
        width: u32,
        height: u32,
    },
    SliceInfo {
        slice_type: SliceType,
        segment_address: u32,
    },
}

/// Parses an HEVC NAL unit and returns its [`FrameType`], updating internal SPS/PPS caches as a
/// side effect.
///
/// When `metadata_out` is `Some`, the function performs deep slice parsing and writes the
/// extracted metadata into the provided reference:
/// - [`FrameType::Sps`] → [`ReadFrameSliceMetadata::Resolution`] with the decoded image dimensions.
/// - [`FrameType::Slice`] → [`ReadFrameSliceMetadata::SliceInfo`] with the slice type and segment address.
///
/// Returns [`FrameType::Error`] if the NAL unit header is malformed, the slice is a dependent
/// segment (when deep parsing is enabled), or the bitstream references an out-of-range PPS/SPS id.
/// # Panics
///
/// Panics if the internal SPS or PPS cache mutex is poisoned (i.e., a previous holder panicked
/// while holding the lock).
pub fn read_hevc_frame_slice(bytes: &[u8], metadata_out: Option<&mut ReadFrameSliceMetadata>) -> FrameType {
    let mut read_cursor = ReadCursor::new(bytes);
    let nalu_header = match HevcHeader::decode_cursor(&mut read_cursor) {
        Ok(nalu_header) => nalu_header,
        Err(err) => {
            error!(?err, "Failed to parse HEVC nalu header");
            return FrameType::Error;
        }
    };

    match nalu_header.nal_unit_type {
        HevcNalUnitType::SPS => {
            let sps = match Sps::parse(read_cursor.remaining()) {
                Ok(sps) => sps,
                Err(err) => {
                    error!(?err, "Failed to parse SPS");
                    return FrameType::Error;
                }
            };

            let (width, height) = sps.image_size();

            let mut sps_cache = SPS_CACHE.lock().expect("mutex is poisoned");
            sps_cache[usize::from(sps.seq_parameter_set_id)] = SpsCacheEntry {
                log2_min_luma_coding_block_size_minus3: sps.log2_min_luma_coding_block_size_minus3,
                log2_diff_max_min_luma_coding_block_size: sps.log2_diff_max_min_luma_coding_block_size,
                pic_width_in_luma_samples: sps.pic_width_in_luma_samples,
                pic_height_in_luma_samples: sps.pic_height_in_luma_samples,
                is_initialized: true,
            };

            if let Some(metadata) = metadata_out {
                *metadata = ReadFrameSliceMetadata::Resolution { width, height };
            }

            FrameType::Sps
        }
        HevcNalUnitType::VPS => FrameType::Vps,
        HevcNalUnitType::PPS => {
            let pps = match Pps::parse(read_cursor.remaining()) {
                Ok(pps) => pps,
                Err(err) => {
                    error!(?err, "Failed to parse PPS");
                    return FrameType::Error;
                }
            };

            let mut pps_cache = PPS_CACHE.lock().expect("mutex is poisoned");

            pps_cache[usize::from(pps.pps_id)] = PpsCacheEntry {
                dependent_slice_segments_enabled_flag: pps.dependent_slice_segments_enabled_flag,
                sps_id: pps.sps_id,
                extra_slice_header_bits: pps.extra_slice_header_bits,
                is_initialized: true,
            };

            FrameType::Pps
        }
        HevcNalUnitType::FU => FrameType::Fu,
        HevcNalUnitType::SEI_PREFIX | HevcNalUnitType::SEI_SUFFIX => FrameType::Sei,
        nalu if nalu.is_slice() => {
            let pps_cache = PPS_CACHE.lock().expect("mutex is poisoned");
            let sps_cache = SPS_CACHE.lock().expect("mutex is poisoned");

            // Doing deep parsing when the caller requests metadata to be extracted.
            let slice = match Slice::parse(
                read_cursor.remaining(),
                nalu,
                pps_cache.deref(),
                sps_cache.deref(),
                metadata_out.is_some(),
            ) {
                Ok(Some(slice)) => slice,
                Ok(None) => {
                    // Slice::parse returns None for dependent slice segments, which cannot
                    // be decoded independently. We map this to Error, the same way
                    // VideoProcessing does it.
                    trace!("Skipping dependent slice segment");
                    return FrameType::Error;
                }
                Err(err) => {
                    error!(?err, "Failed to parse HEVC {} slice", nalu.id());
                    return FrameType::Error;
                }
            };

            if let Some(metadata) = metadata_out {
                let Some(slice_type) = slice.slice_type else {
                    error!("Parsed Slice deeply, but slice_type is not present");
                    return FrameType::Error;
                };

                let Some(segment_address) = slice.segment_address else {
                    error!("Parsed Slice deeply, but segment_address is not present");
                    return FrameType::Error;
                };

                // Apple collapses P‑slices into B‑slices, for metadata reporting.
                let slice_type = if slice_type != SliceType::I {
                    SliceType::B
                } else {
                    SliceType::I
                };

                *metadata = ReadFrameSliceMetadata::SliceInfo {
                    slice_type,
                    segment_address,
                };
            }

            FrameType::Slice
        }
        _ => FrameType::Error,
    }
}

pub(super) fn read_unsigned_exp_golomb(bit_reader: &mut BitReader<'_>) -> anyhow::Result<u32> {
    let mut leading_zero_bits = 0u8;
    while !bit_reader.read_bool()? {
        leading_zero_bits = leading_zero_bits
            .checked_add(1u8)
            .context("exp-Golomb contains too many zero bits")?;
    }

    if 31 < leading_zero_bits {
        bail!("exp-Golomb code too large: {leading_zero_bits} leading zeros");
    }

    let res = (1 << leading_zero_bits) - 1;
    let info_bits = bit_reader.read_u32(leading_zero_bits)?;
    Ok(info_bits + res)
}

/// Removes the emulation prevention byte (0x03) that follows two consecutive zero bytes.
/// The encoder inserts this byte to prevent false detection of a new NAL unit start code.
/// See ITU-T H.265 section 7.4.3.1 for the full emulation prevention specification.
pub(super) fn remove_emulation_bytes(data: &[u8]) -> Vec<u8> {
    // TODO: We could make a read wrapper on top of BitReader to not allocate.
    let mut data_new = Vec::with_capacity(data.len());
    for (i, byte) in data.iter().enumerate() {
        if *byte == 3 && i >= 2 && data[i - 1] == 0 && data[i - 2] == 0 && data.get(i + 1).is_none_or(|&next| next <= 3)
        {
            continue;
        }
        data_new.push(*byte);
    }

    data_new
}
