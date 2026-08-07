use alloc::vec::Vec;

use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, StaticName as _, VncSlice, WriteCursor,
    cast_length, check_fixed_part_size, check_size, ensure_size, impl_pdu_borrowing,
};

use crate::AVCC_LENGTH_PREFIX_SIZE;

/// Size of the 2-byte big-endian per-NALU size prefix in the AP wire format.
const NALU_SIZE_PREFIX: usize = 2;

#[derive(Debug)]
pub struct AggregationPacketHint;

impl Hint for AggregationPacketHint {
    fn as_str(&self) -> &'static str {
        "AggregationPacket"
    }
}

/// HEVC Aggregation Packet (AP, NAL type 48) payload.
///
/// An AP carries multiple NAL units aggregated into a single RTP packet.
/// On the wire each NALU is preceded by a 2-byte big-endian size prefix:
///
/// ```text
/// +----------------+----------------+
/// | NALU 1 size    | NALU 1 data    |
/// +----------------+----------------+
/// | NALU 2 size    | NALU 2 data    |
/// +----------------+----------------+
/// | ...                             |
/// +----------------+----------------+
/// ```
///
/// The outer 2-byte HEVC header (with NAL type = 48) and the optional
/// decoding order field are **not** part of this structure — they are
/// consumed before this payload is decoded.
///
/// See [RFC 7798 § 4.4.2] for the full wire format specification.
///
/// [RFC 7798 § 4.4.2]: https://datatracker.ietf.org/doc/html/rfc7798#section-4.4.2
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct AggregationPacket<'a> {
    // INVARIANT: At least on NALU is present in `nalus` list.
    nalus: Vec<VncSlice<'a>>,
}

impl<'a> AggregationPacket<'a> {
    /// Creates [`Self`] from a list of raw NALUs.
    ///
    /// # Errors
    ///
    /// Returns an error in case `nalus` list is empty.
    pub fn new(nalus: Vec<VncSlice<'a>>) -> Result<AggregationPacket<'a>, Error> {
        if nalus.is_empty() {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "nalus",
                reason: "empty NALUs list",
            });
        };

        Ok(AggregationPacket { nalus })
    }

    /// The aggregated NAL units (raw NALU bytes, without the 2-byte size prefix).
    pub fn nalus(&self) -> &[VncSlice<'_>] {
        &self.nalus
    }
}

impl_pdu_borrowing!(AggregationPacket, OwnedAggregationPacket);

impl IntoOwned for AggregationPacket<'_> {
    type Owned = OwnedAggregationPacket;

    fn into_owned(self) -> Self::Owned {
        AggregationPacket {
            nalus: self.nalus.into_iter().map(VncSlice::into_owned).collect(),
        }
    }
}

impl StaticHint for AggregationPacket<'_> {
    const HINT: &'static dyn Hint = &AggregationPacketHint;
}

impl FindLength for AggregationPacket<'_> {
    const FIXED_PART_SIZE: usize = 0;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);

        while !src.is_empty() {
            check_size!(in: src, size: NALU_SIZE_PREFIX);
            let nalu_size: usize = cast_length!(src.read_u16(), "nalu_size")?;
            check_size!(in: src, size: nalu_size);
            src.advance(nalu_size);
        }

        Ok(Some(bytes.len()))
    }
}

impl<'a> Decode<'a> for AggregationPacket<'a> {
    fn decode_cursor(src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        let mut nalus = Vec::new();

        while !src.is_empty() {
            ensure_size!(in: src, size: NALU_SIZE_PREFIX);
            let nalu_size: usize = cast_length!(src.read_u16(), "nalu_size")?;

            ensure_size!(in: src, size: nalu_size);
            let nalu_data = src.read_slice(nalu_size);

            nalus.push(VncSlice::from_slice(nalu_data));
        }

        Self::new(nalus)
    }
}

impl Encode for AggregationPacket<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        for nalu in &self.nalus {
            let nalu_size: u16 = cast_length!(nalu.len(), "nalu_size")?;
            dst.write_u16(nalu_size);
            dst.write_slice(nalu);
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        self.nalus.iter().map(|nalu| NALU_SIZE_PREFIX + nalu.len()).sum()
    }
}

impl AggregationPacket<'_> {
    /// Returns the number of bytes that [`Self::encode_avcc_framed()`] will write.
    ///
    /// Each NALU is written with a 4-byte big-endian AVCC length prefix
    /// followed by the raw NALU data.
    pub fn avcc_framed_length(&self) -> usize {
        let sum = self
            .nalus
            .iter()
            .map(|nalu| AVCC_LENGTH_PREFIX_SIZE.saturating_add(nalu.len()))
            .sum();
        debug_assert_ne!(sum, usize::MAX);
        sum
    }

    /// Writes every aggregated NALU into `dst` in AVCC framing.
    ///
    /// For each NALU a 4-byte big-endian length prefix is written followed
    /// by the raw NALU bytes.
    ///
    /// Use [`Self::avcc_framed_length()`] to query the required buffer size
    /// before calling this method.
    pub fn encode_avcc_framed(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.avcc_framed_length());

        for nalu in &self.nalus {
            let nalu_len: u32 = cast_length!(nalu.len(), "nalu_len")?;
            dst.write_u32(nalu_len);
            dst.write_slice(nalu);
        }

        Ok(())
    }

    /// Reads AVCC-framed NAL units from `src` and returns an [`AggregationPacket`].
    ///
    /// Each NALU is expected to be preceded by a 4-byte big-endian length
    /// prefix followed by the raw NALU bytes.
    pub fn decode_avcc_framed<'a>(src: &mut ReadCursor<'a>) -> Result<AggregationPacket<'a>, Error> {
        let mut nalus = Vec::new();
        while !src.is_empty() {
            ensure_size!(in: src, size: AVCC_LENGTH_PREFIX_SIZE);
            let nalu_len = cast_length!(src.read_u32(), "nalu_len")?;
            ensure_size!(in: src, size: nalu_len);
            let nalu_data = src.read_slice(nalu_len);
            nalus.push(VncSlice::from_slice(nalu_data));
        }

        AggregationPacket::new(nalus)
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for AggregationPacket<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        Self::new(u.arbitrary()?).map_err(|_| arbitrary::Error::IncorrectFormat)
    }
}
