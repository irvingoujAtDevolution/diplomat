use ironvnc_core::{
    Decode, Encode, Error, ErrorContext, FindLength, Hint, ReadCursor, StaticHint, StaticName as _, VncSlice,
    WriteCursor, cast_length, ensure_size, impl_pdu_pod,
};

use crate::AVCC_LENGTH_PREFIX_SIZE;

/// Bitmask for NAL unit types that MUST have temporal_id equal to 0.
/// Includes IRAP (Intra Random Access Point), VPS, SPS, and PPS NAL unit types.
pub const MASK_TEMP_ID_ZERO_REQUIRED: u64 = 0x183003F0000;
/// Bitmask for NAL unit types (slice types) that MUST have temporal_id greater than 0.
pub const MASK_TEMP_ID_NONZERO_REQUIRED: u64 = 0x3C;
/// Bitmask for end-of-sequence and end-of-stream NAL unit types
/// that MUST have temporal_id equal to 0.
pub const MASK_END_OF_STREAM_SPECIAL: u64 = 0x3000000000;
/// Maximum valid temporal ID value (3-bit field in HEVC NAL unit header).
pub const TEMPORAL_ID_MAX_VALUE: u8 = 6;

#[derive(Debug)]
pub struct HevcHeaderHint;

impl Hint for HevcHeaderHint {
    fn as_str(&self) -> &'static str {
        "HevcHeader"
    }
}

/// HEVC NAL unit header containing the NAL unit type and temporal ID.
///
/// Represents the header of a HEVC (H.265) NAL unit, which contains the NAL unit type
/// and temporal layer information. The `temporal_id` must be in the range 0..=6 (3 bits)
/// and must be consistent with the `nal_unit_type` according to the HEVC specification.
///
/// [ITU-T H.265]: https://www.itu.int/rec/T-REC-H.265/en
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct HevcHeader {
    pub nal_unit_type: HevcNalUnitType,
    /// INVARIANT: temporal_id must be in the range 0..=6 (3 bits)
    /// and must be consistent with nal_unit_type according to HEVC spec.
    pub temporal_id: u8,
}

impl HevcHeader {
    fn validate(&self) -> Result<(), Error> {
        if self.temporal_id > TEMPORAL_ID_MAX_VALUE {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "temporal_id",
                reason: "encoded temporal_id in HEVC NALU header must be in the range 0..=6",
            });
        }

        if self.nal_unit_type.is_reserved() {
            return Ok(());
        }

        // Mask out IRAP/VPS/SPS/PPS NALU (required to have `temporal_id` equal to 0).
        if (1u64 << self.nal_unit_type.0) & MASK_TEMP_ID_ZERO_REQUIRED != 0 && self.temporal_id != 0 {
            return Err(Error::Other {
                context: ErrorContext::new("HEVC NALU type and `temporal_id` combination is invalid").with_reason(
                    alloc::format!(
                        "nal_unit_type {:?} must have temporal_id equal to 0",
                        self.nal_unit_type
                    ),
                ),
            });
        }

        // Mask out slice NALU types (required to have `temporal_id` greater than 0).
        if (1u64 << self.nal_unit_type.0) & MASK_TEMP_ID_NONZERO_REQUIRED != 0 && self.temporal_id == 0 {
            return Err(Error::Other {
                context: ErrorContext::new("HEVC NALU type and `temporal_id` combination is invalid").with_reason(
                    alloc::format!(
                        "nal_unit_type {:?} must have temporal_id greater than 0",
                        self.nal_unit_type
                    ),
                ),
            });
        }

        // Mask out end-of-sequence and end-of-stream NALU types (required to have `temporal_id` equal to 0).
        if (1u64 << self.nal_unit_type.0) & MASK_END_OF_STREAM_SPECIAL != 0 && self.temporal_id != 0 {
            return Err(Error::Other {
                context: ErrorContext::new("HEVC NALU type and `temporal_id` combination is invalid")
                    .with_reason("end-of-sequence and end-of-stream NAL types must have temporal_id equal to 0"),
            });
        }

        Ok(())
    }

    /// Returns the number of bytes that [`Self::encode_avcc_framed()`] will write.
    ///
    /// This includes the 4-byte AVCC length prefix, the 2-byte NAL header,
    /// and `payload_len` bytes of payload.
    pub fn avcc_framed_length(payload_len: usize) -> usize {
        AVCC_LENGTH_PREFIX_SIZE + Self::FIXED_PART_SIZE + payload_len
    }

    /// Writes a single NAL unit into `dst` in AVCC framing.
    ///
    /// Writes a 4-byte big-endian length prefix (covering the 2-byte NAL header +
    /// payload), followed by the encoded NAL header and the raw payload bytes.
    ///
    /// Use [`Self::avcc_framed_length()`] to query the required buffer size
    /// before calling this method.
    ///
    /// # Arguments
    ///
    /// * `payload` — the raw NAL unit payload (bytes remaining after the HEVC
    ///   header and optional decoding order have been consumed).
    /// * `dst` — the destination buffer.
    pub fn encode_avcc_framed(&self, payload: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: Self::avcc_framed_length(payload.len()));

        let nalu_body_len = cast_length!(Self::FIXED_PART_SIZE + payload.len(), "nalu_body_len")?;

        dst.write_u32(nalu_body_len);
        self.encode_cursor(dst)?;
        dst.write_slice(payload);

        Ok(())
    }

    /// Reads a single AVCC-framed NAL unit from `src`.
    ///
    /// Expects a 4-byte big-endian length prefix followed by the 2-byte NAL
    /// header and the raw payload bytes. Returns the decoded header and the
    /// payload slice.
    pub fn decode_avcc_framed<'a>(src: &mut ReadCursor<'a>) -> Result<(Self, VncSlice<'a>), Error> {
        ensure_size!(in: src, size: AVCC_LENGTH_PREFIX_SIZE + Self::FIXED_PART_SIZE);
        let nalu_body_len: usize = cast_length!(src.read_u32(), "nalu_body_len")?;
        ensure_size!(in: src, size: nalu_body_len);
        let Some(payload_length) = nalu_body_len.checked_sub(Self::FIXED_PART_SIZE) else {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "nalu_body_len",
                reason: "AVCC length prefix (nalu_body_len) must be at least 2 bytes to accommodate the HEVC header",
            });
        };

        let header = HevcHeader::decode_cursor(src)?;
        let payload = VncSlice::from(src.read_slice(payload_length));

        Ok((header, payload))
    }
}

impl FindLength for HevcHeader {
    const FIXED_PART_SIZE: usize = 2 /* header */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl StaticHint for HevcHeader {
    const HINT: &'static dyn Hint = &HevcHeaderHint;
}

impl<'a> Decode<'a> for HevcHeader {
    /// Parses and validates HEVC NALU header.
    ///
    /// Data is expected to be a single frame without a length prefix (AVCC)
    /// or Annex B start code (0x000001 or 0x00000001).
    fn decode_cursor(src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        ensure_size!(in: src, size: Self::FIXED_PART_SIZE);
        let byte1 = src.read_u8();
        let byte2 = src.read_u8();

        if byte1 & 0x80 != 0 {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "forbidden_bit",
                reason: "the forbidden bit must be zero in HEVC",
            });
        }

        if byte1 & 0x01 != 0 && byte2 & 0xF8 != 0 {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "nuh_layer_id",
                reason: "non-zero nuh_layer_id is not supported",
            });
        }

        let nal_unit_type = HevcNalUnitType::from_id(byte1 >> 1)?;

        // NOTE: HEVC encodes temporal_id as (actual_temporal_id + 1) to represent 0..=6
        // in the 3-bit field as values 1..=7. We decode by subtracting 1.
        let Some(temporal_id) = (byte2 & 0x07).checked_sub(1) else {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "temporal_id",
                reason: "encoded temporal_id in HEVC NALU header must not be zero",
            });
        };

        // NOTE: We don't parse HEVC's nuh_layer_id (6 bits after NALU unit type and before temporal_id)
        // since it's not used in the context of AVC and its value doesn't affect the validation rules for `temporal_id`.
        let header = HevcHeader {
            nal_unit_type,
            temporal_id,
        };

        header.validate()?;

        Ok(header)
    }
}

impl Encode for HevcHeader {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        self.validate()?;

        // Encode NAL unit type in bits [6:1], ensure forbidden bit (bit 7) is 0.
        dst.write_u8((self.nal_unit_type.0 << 1) & 0x7F);
        // Encoded `temporal_id` is stored as (temporal_id + 1) to allow representing temporal_id=0 in the range of valid u8 values.
        dst.write_u8(self.temporal_id + 1);
        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl_pdu_pod!(HevcHeader);

/// HEVC NAL Unit type identifier (0..=63).
///
/// Represents the type of a HEVC NAL unit according to the HEVC specification.
/// The NAL unit type determines the semantic content of the NAL unit.
#[derive(PartialEq, Debug, Eq, Clone, Copy, PartialOrd)]
pub struct HevcNalUnitType(u8);

impl HevcNalUnitType {
    /// Video Parameter Set.
    pub const VPS: HevcNalUnitType = HevcNalUnitType(32);
    /// Sequence Parameter Set.
    pub const SPS: HevcNalUnitType = HevcNalUnitType(33);
    /// Picture Parameter Set.
    pub const PPS: HevcNalUnitType = HevcNalUnitType(34);
    /// Filler data.
    pub const FD: HevcNalUnitType = HevcNalUnitType(38);
    /// Prefix supplemental Enhancement Information.
    pub const SEI_PREFIX: HevcNalUnitType = HevcNalUnitType(39);
    /// Suffix supplemental Enhancement Information.
    pub const SEI_SUFFIX: HevcNalUnitType = HevcNalUnitType(40);
    /// Aggregation packet.
    pub const AP: HevcNalUnitType = HevcNalUnitType(48);
    /// Fragmentation unit.
    pub const FU: HevcNalUnitType = HevcNalUnitType(49);

    /// Returns true if this NAL unit type represents a slice (coded slice types 0..=9 and 16..=21).
    pub fn is_slice(&self) -> bool {
        matches!(self.0, 0..=9 | 16..=21)
    }

    /// Returns true if this NAL unit type represents a temporal sublayer later access unit type (2..=5).
    /// According to HEVC specification, these are temporal sublayer NAL unit types.
    pub fn is_temporal_sub_layer(&self) -> bool {
        matches!(self.0, 2..=5)
    }

    /// Returns true if this NAL unit type is an IRAP (Intra Random Access Point)
    /// VCL (Video Coding Layer) NAL unit type, covering both the defined IRAP types
    /// (16..=21) and the reserved IRAP VCL types (22..=23).
    ///
    /// See [ITU-T H.265] Table 7-1 for the full NAL unit type code table.
    ///
    /// [ITU-T H.265]: https://www.itu.int/rec/T-REC-H.265/en
    pub fn is_irap_vcl(&self) -> bool {
        matches!(self.0, 16..=23)
    }

    /// Returns true if this NAL unit type is reserved (10..=15, 22..=31, 41..=47, or 50..=63).
    pub fn is_reserved(&self) -> bool {
        matches!(self.0, 10..=15 | 22..=31 | 41..=47 | 50..=63)
    }

    /// Creates a HevcNalUnitType from a numerical ID.
    ///
    /// # Arguments
    /// * `id` - The NAL unit type ID, must be in range 0..=63
    ///
    /// # Errors
    /// Returns an InvalidMessage error if the ID is outside the valid range 0..=63.
    pub fn from_id(id: u8) -> Result<Self, Error> {
        match id {
            0..=63 => Ok(HevcNalUnitType(id)),
            _ => Err(Error::InvalidMessage {
                name: "HevcNalUnitType",
                field: "nal_unit_type",
                reason: "encoded nal_unit_type in HEVC NALU header is out of range (must be in 0..=63)",
            }),
        }
    }

    /// Returns the numerical ID of this NAL unit type (0..=63).
    pub fn id(&self) -> u8 {
        self.0
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for HevcNalUnitType {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        HevcNalUnitType::from_id(u.arbitrary()?).map_err(|_| arbitrary::Error::IncorrectFormat)
    }
}
