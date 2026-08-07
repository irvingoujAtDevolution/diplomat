use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, ReadCursor, StaticHint, WriteCursor, cast_length, ensure_fixed_part_size,
    ensure_size, impl_pdu_pod,
};

use crate::{AVCC_LENGTH_PREFIX_SIZE, HevcHeader, HevcNalUnitType};

const FRAGMENTED_NALU_MASK: u8 = 0b0011_1111;
const START_OF_FRAGMENTED_NALU_FLAG: u8 = 0b1000_0000;
const END_OF_FRAGMENTED_NALU_FLAG: u8 = 0b0100_0000;

#[derive(Debug)]
pub struct DecodingOrderHint;

impl Hint for DecodingOrderHint {
    fn as_str(&self) -> &'static str {
        "DecodingOrder"
    }
}

/// Apple's HEVC payload which identifies decoding order of a packet.
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[derive(Debug, PartialEq, Copy, Clone)]
pub struct DecodingOrder {
    /// The decoding order of a frame.
    pub decoding_order: u16,
}

impl FindLength for DecodingOrder {
    const FIXED_PART_SIZE: usize = 2 /* decoding order field */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Decode<'_> for DecodingOrder {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let decoding_order = src.read_u16();

        Ok(DecodingOrder { decoding_order })
    }
}

impl Encode for DecodingOrder {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u16(self.decoding_order);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl StaticHint for DecodingOrder {
    const HINT: &'static dyn Hint = &DecodingOrderHint;
}

impl_pdu_pod!(DecodingOrder);

#[derive(Debug)]
pub struct FragmentationNaluHint;

impl Hint for FragmentationNaluHint {
    fn as_str(&self) -> &'static str {
        "FragmentationNalu"
    }
}

/// Apple's specific HEVC NALU type which identifies when a single NALU is split into
/// several network packets due to PDU max frame size limit.
///
/// * `is_start` and `is_end` flags indicate whether the fragment is the first or last part of the original NALU, respectively.
///   If both flags are set, it indicates that the fragment is the only part of the original NALU (i.e., the NALU is not fragmented).
/// * `fragment_nalu` identifies the type of the original NALU being fragmented.
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[derive(Debug, PartialEq, Copy, Clone)]
pub struct FragmentationNalu {
    /// Is it the first fragment of the NALU (i.e., the start bit is set).
    pub is_start: bool,
    /// Is it the last fragment of the NALU (i.e., the end bit is set).
    pub is_end: bool,
    /// The type of the fragmented NALU.
    pub fragment_nalu: HevcNalUnitType,
}

impl FindLength for FragmentationNalu {
    const FIXED_PART_SIZE: usize = 1 /* header */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Decode<'_> for FragmentationNalu {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let fragmentation_header = src.read_u8();
        let fragment_nalu = HevcNalUnitType::from_id(fragmentation_header & FRAGMENTED_NALU_MASK)?;
        let is_start = fragmentation_header & START_OF_FRAGMENTED_NALU_FLAG != 0;
        let is_end = fragmentation_header & END_OF_FRAGMENTED_NALU_FLAG != 0;

        Ok(FragmentationNalu {
            is_start,
            is_end,
            fragment_nalu,
        })
    }
}

impl Encode for FragmentationNalu {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        let mut header = self.fragment_nalu.id() & FRAGMENTED_NALU_MASK;
        if self.is_start {
            header |= START_OF_FRAGMENTED_NALU_FLAG;
        }
        if self.is_end {
            header |= END_OF_FRAGMENTED_NALU_FLAG;
        }

        dst.write_u8(header);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl StaticHint for FragmentationNalu {
    const HINT: &'static dyn Hint = &FragmentationNaluHint;
}

impl_pdu_pod!(FragmentationNalu);

impl FragmentationNalu {
    /// Returns the number of bytes that [`Self::encode_avcc_framed()`] will write.
    ///
    /// For start fragments this includes the 4-byte length prefix, the 2-byte
    /// reconstructed NAL header, and `payload_len` bytes.
    /// For continuation / end fragments it is `payload_len` alone.
    pub fn avcc_framed_length(&self, payload_len: usize) -> usize {
        if self.is_start {
            AVCC_LENGTH_PREFIX_SIZE + HevcHeader::FIXED_PART_SIZE + payload_len
        } else {
            payload_len
        }
    }

    /// Writes the defragmented NALU data into `dst`, stripping the FU-specific framing.
    ///
    /// * **Start fragment** — writes a 4-byte big-endian length prefix (covering
    ///   the reconstructed 2-byte NAL header + payload), the reconstructed NAL header
    ///   (original NAL type from [`Self::fragment_nalu`] combined with the outer
    ///   FU packet's `temporal_id`), then `payload`.
    /// * **Continuation / end fragment** — writes only `payload`. Make sure to update the length bytes
    ///   on the caller side.
    // TODO: Consider improving the continuation/end fragment API so the caller doesn't need to patch the length.
    ///
    /// Use [`Self::avcc_framed_length()`] to query the required buffer size
    /// before calling this method.
    ///
    /// # Arguments
    ///
    /// * `temporal_id` — the `temporal_id` from the outer FU packet's [`HevcHeader`].
    /// * `payload` — the raw fragment payload (bytes remaining after the FU header
    ///   and optional decoding order have been consumed).
    /// * `dst` — the destination buffer.
    // NOTE: We do not support AVCC-framed decoding of Fragmentation Unit (FU) NALUs,
    // because it is not possible to reconstruct the original FU metadata from an AVCC stream.
    // During AVCC-framed encoding of an FU NALU we lose the `is_start` / `is_end` flags. This
    // information cannot be recovered from the payload alone, which is why there is no
    // round-trip test for AVCC-framed FU encoding/decoding.
    pub fn encode_avcc_framed(&self, temporal_id: u8, payload: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.avcc_framed_length(payload.len()));

        if self.is_start {
            // 4-byte big-endian length prefix: covers the reconstructed NAL header + payload.
            let nalu_body_len = cast_length!(HevcHeader::FIXED_PART_SIZE + payload.len(), "nalu_body_len")?;

            dst.write_u32(nalu_body_len);

            // Reconstructed 2-byte HEVC NAL header: replace the FU NAL type
            // with the original fragment NAL type, preserve temporal_id.
            HevcHeader {
                nal_unit_type: self.fragment_nalu,
                temporal_id,
            }
            .encode_cursor(dst)?;
        }

        dst.write_slice(payload);

        Ok(())
    }
}
