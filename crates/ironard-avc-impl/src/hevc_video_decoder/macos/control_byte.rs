use core::mem::MaybeUninit;
use core::ptr::NonNull;

use anyhow::{Context as _, bail};
use ironvnc_session::SessionResult;
use objc2_core_media::CMBlockBuffer;

use crate::hevc_video_decoder::macos::utils::check_status;
use crate::hevc_video_decoder::negotiation_string::HevcNegotiationString;

/// The size of the NALU length prefix.
const NALU_LEN_SIZE: usize = 4;

/// The location information of the NALU in the [`CMBlockBuffer`].
#[derive(Debug, Default)]
pub(crate) struct NaluLocation {
    /// Start offset of the NALU within the [`CMBlockBuffer`].
    pub start_offset: usize,
    /// End offset of the NALU within the [`CMBlockBuffer`] (exclusive).
    pub end_offset: usize,
}

/// Parsed state of the control byte and features.
#[derive(Debug, Default)]
pub(crate) struct ControlByte {
    /// The raw control byte value.
    control_byte: u8,

    // Each feature stores the bit position within the control byte that indicates
    // whether this feature is active. `None` means the feature is not active.
    rvra1: Option<u8>,
    vrae: Option<u8>,
    qs: Option<u8>,
    ch1: Option<u8>,
    cr: Option<u8>,
    cf: Option<u8>,
    fa: Option<u8>,
    pos: Option<u8>,
    pose: Option<u8>,
    unk_field: Option<u8>,
    hts: Option<u8>,
    eod: Option<u8>,
    rr: Option<u8>,
    qp: Option<u8>,
    sw: Option<u8>,

    /// Size in bytes of each active feature, indexes by its bit position in the control byte.
    feature_sizes: [u8; 8],
    /// Offset of each feature in the feature byte array, indexed by its bit position in the control byte.
    feature_offsets: [u8; 8],

    tile_x_offset: u16,
    tile_y_offset: u16,
    _unk: u16,

    hid_timestamp: u64,

    is_last_subframe: bool,

    /// Framebuffer width.
    framebuffer_width: u16,
    /// Framebuffer height.
    framebuffer_height: u16,
}

impl ControlByte {
    /// Parses the control byte from the last VCL NALU in provided `data_buffer`.
    ///
    /// # Returns
    ///
    /// Location of the last VCL NALU within `data_buffer`.
    pub(crate) fn parse_control_byte_from_buffer(
        &mut self,
        negotiation_string: &HevcNegotiationString,
        data_buffer: &CMBlockBuffer,
        total_bytes_processed: &mut usize,
        update_length_prefix: bool,
    ) -> SessionResult<NaluLocation> {
        // Find the last VCL NALU in the data buffer, which contains the control byte and feature bytes.
        let last_vcl_nalu_loc = find_last_vcl_nalu(data_buffer)?;

        // Check if we found a VCL NALU.
        if last_vcl_nalu_loc.start_offset == 0 && last_vcl_nalu_loc.end_offset == 0 {
            return Ok(last_vcl_nalu_loc);
        }

        // Read the last byte of the NALU, which is the control byte.
        let control_byte = read_single_byte(
            data_buffer,
            last_vcl_nalu_loc.end_offset - 1,
            "failed to read the control byte of VCL NALU",
        )?;

        let feature_bytes_count = self.resolve_features_from_negotiation_string(control_byte, negotiation_string);

        let nalu_len_without_control_byte = last_vcl_nalu_loc.end_offset - last_vcl_nalu_loc.start_offset - NALU_LEN_SIZE - 1 /* control byte */;
        let mut trailing_bytes_count = 0;

        // If the MSB of the control byte is set, there are trailing bytes between the feature bytes
        // and the control byte. We need to skip them by scanning the `data_buffer` backwards
        // from the control byte until we find a byte that does not have MSB set,
        // which indicates the end of the trailing bytes.
        if control_byte & 0x80 != 0 {
            // Clamp to the minimum size to avoid underflow if the NALU is malformed.
            let effective_size = nalu_len_without_control_byte.max(NALU_LEN_SIZE + 1 /* control byte */);

            // The furthest we can scan without reading past the NALU length prefix.
            let max_scan = effective_size - NALU_LEN_SIZE;
            trailing_bytes_count = 1;
            loop {
                let byte = read_single_byte(
                    data_buffer,
                    last_vcl_nalu_loc.end_offset - 1 - trailing_bytes_count,
                    "failed to read the trailing byte of NALU",
                )?;

                // Stop scanning if we encounter a non-trailing byte (MSB is not set),
                // or if we reach the maximum allowed scan budget.
                if byte & 0x80 == 0 || trailing_bytes_count >= max_scan {
                    break;
                }

                trailing_bytes_count += 1;
            }
        }

        if nalu_len_without_control_byte <= trailing_bytes_count + usize::from(feature_bytes_count) + 4 {
            bail!(
                "data buffer is malformed: the NALU payload without control byte is expected to be at least {} bytes; got {} bytes",
                trailing_bytes_count + usize::from(feature_bytes_count) + NALU_LEN_SIZE,
                nalu_len_without_control_byte
            );
        }

        let mut emulation_prevention_count = 0;
        let adjusted_nalu_end_offset = last_vcl_nalu_loc.end_offset - trailing_bytes_count;
        let scan_start_boundary = last_vcl_nalu_loc.start_offset + NALU_LEN_SIZE;

        let mut features = vec![0u8; usize::from(feature_bytes_count)];
        let mut found_features = 0;

        if 1 <= feature_bytes_count && scan_start_boundary <= adjusted_nalu_end_offset - 4 {
            let mut scan_pos = adjusted_nalu_end_offset - 5;

            // Scan backwards through the NALU payload collecting feature bytes.
            for feature_byte in features.iter_mut().rev() {
                while scan_pos >= scan_start_boundary {
                    let bytes = read_bytes::<4>(data_buffer, scan_pos + 1, "failed to read bytes of NALU")?;

                    scan_pos -= 1;

                    // Skip the emulation prevention byte.
                    if bytes[0] == 0 && bytes[1] == 0 && bytes[2] == 3 {
                        emulation_prevention_count += 1;
                        continue;
                    }

                    *feature_byte = bytes[2];
                    found_features += 1;
                    break;
                }
            }
        }

        if found_features != usize::from(feature_bytes_count) {
            bail!("data buffer is malformed: not enough feature bytes found in the NALU");
        }

        let total_bytes_scanned =
            trailing_bytes_count + usize::from(feature_bytes_count) + emulation_prevention_count + 1 /* control byte */;

        *total_bytes_processed += total_bytes_scanned;

        // If `update_length_prefix` is true, we need to update the NALU length prefix to reflect
        // the removal of the scanned bytes.
        if update_length_prefix {
            let curr_length = last_vcl_nalu_loc.end_offset - last_vcl_nalu_loc.start_offset - NALU_LEN_SIZE;
            let new_length = curr_length - total_bytes_scanned;
            let mut new_length_bytes = u32::try_from(new_length)
                .context("patched NALU length exceeds u32::MAX")?
                .to_be_bytes();
            // SAFETY: `new_length_bytes.as_mut_ptr()` is non-null.
            let new_length_bytes_non_null = unsafe { NonNull::new_unchecked(new_length_bytes.as_mut_ptr().cast()) };
            // SAFETY: `new_length_bytes_non_null` is a valid, non-null pointer to `new_length_bytes` buffer,
            // which is NALU_LEN_SIZE bytes long.
            let ret = unsafe {
                CMBlockBuffer::replace_data_bytes(
                    new_length_bytes_non_null,
                    data_buffer,
                    last_vcl_nalu_loc.start_offset,
                    NALU_LEN_SIZE,
                )
            };
            check_status(ret).context("failed to update the NALU length prefix")?;
        }

        self.apply_features(&features, control_byte & 0x7F, negotiation_string);

        Ok(last_vcl_nalu_loc)
    }

    /// Applies the features provided in `features` buffer.
    fn apply_features(&mut self, features: &[u8], control_byte: u8, negotiation_string: &HevcNegotiationString) {
        // TODO: Consider removing the `self` state reset and re-population (first population was done in self.parse_control_byte_from_buffer).
        // The logic is duplicated in VideoProcessing, we do the same.
        // Research whether we can avoid populating this structure a second time.

        // Reset the `self` state to Default.
        let _ = core::mem::take(self);
        self.control_byte = control_byte;

        let _ = self.resolve_features_from_negotiation_string(self.control_byte, negotiation_string);

        // NOTE: We intentionally skip the control byte MSB (bit 7) validation that VideoProcessing performs here.
        // Bit 7 of the control byte is unset before calling this method in `parse_control_byte_from_buffer`.
        //
        // TODO: If this method is reused from another call site in the future, verify that
        //       the caller also clears the MSB, or add the check here.

        if let Some(pos) = self.pos {
            let pos_feature_offset = usize::from(self.feature_offsets[usize::from(pos)]);
            self.tile_x_offset = 16 * u16::from(features[pos_feature_offset]);
            self.tile_y_offset = 16 * u16::from(features[pos_feature_offset + 1]);
            self._unk = u16::from(features[pos_feature_offset + 2]);
        }

        if let Some(pose) = self.pose {
            let pose_feature_offset = usize::from(self.feature_offsets[usize::from(pose)]);
            self.tile_x_offset = u16::from_be_bytes([features[pose_feature_offset], features[pose_feature_offset + 1]]);
            self.tile_y_offset =
                u16::from_be_bytes([features[pose_feature_offset + 2], features[pose_feature_offset + 3]]);
            self._unk = u16::from_be_bytes([features[pose_feature_offset + 4], features[pose_feature_offset + 5]]);
        }

        if let Some(hts) = self.hts {
            let hts_feature_offset = usize::from(self.feature_offsets[usize::from(hts)]);
            self.hid_timestamp = u64::from_be_bytes(
                features[hts_feature_offset..][..8]
                    .try_into()
                    .expect("slice length is guaranteed to be exactly 8"),
            );
        }

        if let Some(eod) = self.eod {
            self.is_last_subframe = (self.control_byte >> eod) & 1 != 0;
        }

        // Extract the `RR` feature (framebuffer dimensions) if it's set.
        if let Some(rr) = self.rr {
            let frame_dimensions_feature_offset = usize::from(self.feature_offsets[usize::from(rr)]);
            self.framebuffer_width = u16::from_be_bytes([
                features[frame_dimensions_feature_offset],
                features[frame_dimensions_feature_offset + 1],
            ]);
            self.framebuffer_height = u16::from_be_bytes([
                features[frame_dimensions_feature_offset + 2],
                features[frame_dimensions_feature_offset + 3],
            ]);
        }

        // TODO: VideoProcessing extracts more features here.
    }

    /// Resolves the active feature layout from `control_byte` and `negotiation_string`.
    ///
    /// # Returns
    ///
    /// The number of feature bytes.
    fn resolve_features_from_negotiation_string(
        &mut self,
        control_byte: u8,
        negotiation_string: &HevcNegotiationString,
    ) -> u8 {
        if let Some(rvra1) = negotiation_string.rvra1()
            && ((control_byte >> rvra1) & 1) != 0
        {
            self.rvra1 = Some(rvra1);
            self.feature_sizes[usize::from(rvra1)] = 2;
        }
        if let Some(vrae) = negotiation_string.vrae()
            && ((control_byte >> vrae) & 1) != 0
        {
            self.vrae = Some(vrae);
            self.feature_sizes[usize::from(vrae)] = 4;
        }
        if let Some(qs) = negotiation_string.qs()
            && ((control_byte >> qs) & 1) != 0
        {
            self.qs = Some(qs);
            self.feature_sizes[usize::from(qs)] = 1;
        }
        if let Some(ch1) = negotiation_string.ch1()
            && ((control_byte >> ch1) & 1) != 0
        {
            self.ch1 = Some(ch1);
            self.feature_sizes[usize::from(ch1)] = 2;
        }
        if let Some(cr) = negotiation_string.cr()
            && ((control_byte >> cr) & 1) != 0
        {
            self.cr = Some(cr);
            self.feature_sizes[usize::from(cr)] = 4;
        }
        if let Some(cf) = negotiation_string.cf() {
            self.cf = Some(cf);
        }
        if let Some(fa) = negotiation_string.fa()
            && ((control_byte >> fa) & 1) != 0
        {
            self.fa = Some(fa);
            self.feature_sizes[usize::from(fa)] = 4;
        }
        if let Some(pos) = negotiation_string.pos()
            && ((control_byte >> pos) & 1) != 0
        {
            self.pos = Some(pos);
            self.feature_sizes[usize::from(pos)] = 3;
        }
        if let Some(pose) = negotiation_string.pose()
            && ((control_byte >> pose) & 1) != 0
        {
            self.pose = Some(pose);
            self.feature_sizes[usize::from(pose)] = 6;
        }
        if let Some(unk_field_69) = negotiation_string.unk_field_69()
            && ((control_byte >> unk_field_69) & 1) != 0
        {
            self.unk_field = Some(unk_field_69);
            self.feature_sizes[usize::from(unk_field_69)] = 1;
        }
        if let Some(hts) = negotiation_string.hts()
            && ((control_byte >> hts) & 1) != 0
        {
            self.hts = Some(hts);
            self.feature_sizes[usize::from(hts)] = 8;
        }
        if let Some(eod) = negotiation_string.eod() {
            self.eod = Some(eod);
        }
        if let Some(rr) = negotiation_string.rr()
            && ((control_byte >> rr) & 1) != 0
        {
            self.rr = Some(rr);
            self.feature_sizes[usize::from(rr)] = 4;
        }
        if let Some(qp) = negotiation_string.qp()
            && ((control_byte >> qp) & 1) != 0
        {
            self.qp = Some(qp);
            self.feature_sizes[usize::from(qp)] = 1;
        }
        if let Some(sw) = negotiation_string.sw()
            && ((control_byte >> sw) & 1) != 0
        {
            self.sw = Some(sw);
            self.feature_sizes[usize::from(sw)] = 8;
        }

        // Build `feature_offsets` as a prefix sum of `feature_sizes`.
        self.feature_offsets[0] = 0;
        for i in 1..8 {
            self.feature_offsets[i] = self.feature_offsets[i - 1] + self.feature_sizes[i - 1];
        }

        // `feature_offsets[7]` equals the total number of feature bytes
        // (bit 7 is the trailing-bytes flag and is never assigned a feature).
        self.feature_offsets[7]
    }

    pub(crate) fn is_rr_active(&self) -> bool {
        self.rr.is_some()
    }

    pub(crate) fn is_eod_active(&self) -> bool {
        self.eod.is_some()
    }

    pub(crate) fn is_hts_active(&self) -> bool {
        self.hts.is_some()
    }

    pub(crate) fn tile_x_offset(&self) -> u16 {
        self.tile_x_offset
    }

    pub(crate) fn tile_y_offset(&self) -> u16 {
        self.tile_y_offset
    }

    pub(crate) fn hid_timestamp(&self) -> u64 {
        self.hid_timestamp
    }

    pub(crate) fn is_last_subframe(&self) -> bool {
        self.is_last_subframe
    }

    pub(crate) fn framebuffer_width(&self) -> u16 {
        self.framebuffer_width
    }

    pub(crate) fn framebuffer_height(&self) -> u16 {
        self.framebuffer_height
    }
}

/// Scans through the NALUs in `data_buffer` to find the last VCL NALU, returning its location information.
fn find_last_vcl_nalu(data_buffer: &CMBlockBuffer) -> SessionResult<NaluLocation> {
    // Obtain the data length and validate it.
    //
    // SAFETY: FFI call with no outstanding preconditions.
    let data_length = unsafe { data_buffer.data_length() };
    if data_length < NALU_LEN_SIZE {
        bail!(
            "data buffer is too small to contain NALU length, expected at least {} bytes, got {}",
            NALU_LEN_SIZE,
            data_length
        );
    }

    let mut last_vcl_nalu_loc = NaluLocation::default();

    let mut offset = 0;

    // Iterate through the NALUs in the buffer, identify VCL NALUs,
    // and keep track of the last VCL NALU encountered.
    loop {
        let nalu_len_prefix = read_bytes::<4>(data_buffer, offset, "failed to read the NALU length prefix")?;

        // Parse the NALU length from accessed bytes.
        let nalu_len = u32::from_be_bytes([
            nalu_len_prefix[0],
            nalu_len_prefix[1],
            nalu_len_prefix[2],
            nalu_len_prefix[3],
        ]);
        let nalu_len = usize::try_from(nalu_len).expect("NALU length exceeds usize::MAX");

        // Read the first byte of HEVC NALU header.
        let nalu_header_first_byte = read_single_byte(
            data_buffer,
            offset + NALU_LEN_SIZE,
            "failed to read the first byte of the NALU header",
        )?;

        // Check whether this NALU is a VCL NALU.
        //
        // In HEVC, the NALU type is encoded in bits 1 to 6 of the first byte of the NALU header.
        // VCL NALU types are in the range from 0 to 31 (inclusive), so bit 6 (0x40) is not set.
        if (nalu_header_first_byte & 0x40) == 0 {
            last_vcl_nalu_loc.start_offset = offset;
            last_vcl_nalu_loc.end_offset = offset + nalu_len + NALU_LEN_SIZE;
        }

        // If there are no more NALUs, exit the loop.
        if data_length <= nalu_len + offset + 8 {
            break;
        }

        offset += NALU_LEN_SIZE + nalu_len;
    }

    Ok(last_vcl_nalu_loc)
}

/// Reads exactly `LEN` bytes from `data_buffer` starting at `offset`, returning them as an owned array.
fn read_bytes<const LEN: usize>(
    data_buffer: &CMBlockBuffer,
    offset: usize,
    err_msg: &'static str,
) -> SessionResult<[u8; LEN]> {
    // Temporary buffer used by `access_data_bytes`. If the requested range spans multiple
    // non-contiguous memory blocks, the data is copied into this buffer.
    let mut temp_buf = [0u8; LEN];
    // SAFETY: `temp_buf.as_mut_ptr()` obtains a non-null pointer.
    let temp_buf_non_null = unsafe { NonNull::new_unchecked(temp_buf.as_mut_ptr().cast()) };

    let mut bytes_ptr = MaybeUninit::uninit();
    // SAFETY: `bytes_ptr.as_mut_ptr()` obtains a non-null pointer.
    let bytes_ptr_non_null = unsafe { NonNull::new_unchecked(bytes_ptr.as_mut_ptr()) };

    // SAFETY:
    // - `temp_buf_non_null` is a valid, non-null pointer to a `temp_buf`.
    // - `temp_buf` is large enough to hold `LEN` bytes.
    // - `bytes_ptr_non_null` is a valid, non-null pointer.
    let ret = unsafe { data_buffer.access_data_bytes(offset, LEN, temp_buf_non_null, bytes_ptr_non_null) };
    check_status(ret).context(err_msg)?;

    // SAFETY: `bytes_ptr` is initialized by the successful `data_buffer.access_data_bytes` call.
    let bytes_ptr = unsafe { bytes_ptr.assume_init() }.cast::<u8>();

    // Copy the `LEN` bytes from the accessed `bytes_ptr` to the `out` buffer.
    let mut out = [0u8; LEN];
    // SAFETY:
    // - `bytes_ptr` is valid for reads of `LEN` bytes.
    // - `out.as_mut_ptr` is a valid pointer to the `out` buffer that can hold `LEN` bytes.
    // - The memory region beginning at `bytes_ptr` with a size of `LEN` bytes does not overlap with the `out` buffer.
    unsafe { core::ptr::copy_nonoverlapping(bytes_ptr, out.as_mut_ptr(), LEN) };
    Ok(out)
}

/// Reads a single byte from `data_buffer` at `offset`.
fn read_single_byte(data_buffer: &CMBlockBuffer, offset: usize, err_msg: &'static str) -> SessionResult<u8> {
    read_bytes::<1>(data_buffer, offset, err_msg).map(|arr| arr[0])
}
