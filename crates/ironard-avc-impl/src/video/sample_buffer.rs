use time::{Duration, OffsetDateTime};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ReferenceFrameForLtrp {
    Timestamp(u32),
    DecodingOrder(u16),
}

/// A byte range within the logical frame payload byte stream (`frame_payload`).
///
/// Represents `[offset, offset + length)` across the concatenated chunks.
/// An empty range (length == 0) indicates absence of the corresponding data.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct PayloadRange {
    /// Byte offset into the logical (flattened) frame payload.
    pub offset: usize,
    /// Number of bytes.
    pub length: usize,
}

/// Tracks which kind of intra-frame reference data has been received so far.
///
/// The video packet buffer uses this to decide whether the decoder has enough
/// context to start (or resume) decoding:
///
/// * [`Sps`](Self::Sps) — an SPS (Sequence Parameter Set) NAL unit was seen,
///   providing codec-level parameters.
/// * [`ImgDesc`](Self::ImgDesc) — an image descriptor was seen (set after the
///   first frame following an SPS is assembled), meaning the decoder has full
///   picture-level metadata.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum HasReceivedIntraFrame {
    /// An image descriptor has been received (post-SPS).
    ImgDesc,
    /// A Sequence Parameter Set NAL unit has been received.
    Sps { width: u32, height: u32 },
}

/// A fully assembled HEVC video frame sample buffer, produced by [`VideoPacketBuffer`]
/// after reassembling RTP packet fragments into a complete frame.
///
/// This struct is the primary output of the frame assembly pipeline and carries all data
/// needed by the downstream video decoder.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoReceiverSampleBuffer {
    /// The raw, complete frame payload shards in AVCC format.
    pub frame_payload: Vec<Vec<u8>>,
    /// The whole length of frame payload shards.
    pub frame_payload_length: usize,
    /// Serialized image descriptor metadata range within `frame_payload`.
    ///
    /// Points to bytes prefixed with [`IMG_DESC_MAGIC_START`].
    ///
    /// [`IMG_DESC_MAGIC_START`]: crate::video::video_handle::IMG_DESC_MAGIC_START
    pub img_desc: PayloadRange,
    /// Video Parameter Set (VPS) NAL unit byte range within `frame_payload`.
    ///
    /// See [ITU-T H.265] for the VPS syntax.
    ///
    /// [ITU-T H.265]: https://www.itu.int/rec/T-REC-H.265
    pub vps: PayloadRange,
    /// Picture Parameter Set (PPS) NAL unit byte range within `frame_payload`.
    ///
    /// See [ITU-T H.265] for the PPS syntax.
    ///
    /// [ITU-T H.265]: https://www.itu.int/rec/T-REC-H.265
    pub pps: PayloadRange,
    /// Sequence Parameter Set (SPS) NAL unit byte range within `frame_payload`.
    ///
    /// See [ITU-T H.265] for the SPS syntax.
    ///
    /// [ITU-T H.265]: https://www.itu.int/rec/T-REC-H.265
    pub sps: PayloadRange,
    /// Byte range within `frame_payload` covering the slice data region.
    ///
    /// Starts at the AVCC length-prefix of the first slice NAL unit and spans
    /// `total_accumulated_slice_bytes` (the sum of each slice's AVCC-framed size,
    /// including 4-byte length prefixes).
    ///
    /// **Note:** Assumes that ARD AVC peers emit parameter-set NALUs only as a
    /// prefix/suffix around slice NALUs, never interleaved between them.  A
    /// non-conforming stream may cause this range to include non-slice bytes; the
    /// downstream decoder is responsible for rejecting such payloads.
    pub slice_data: PayloadRange,

    /// RTP payload type identifier for the video codec of this frame.
    pub payload_type: u32,
    /// RTP timestamp of this frame (in media clock ticks).
    pub timestamp: u32,
    /// Indicates which intra-frame reference data the buffer had received at
    /// the time this frame was assembled, or `None` if no intra-frame data
    /// has been seen yet.
    pub has_received_intra_frame: Option<HasReceivedIntraFrame>,
    /// Decoding Order Number (DON) assigned to this frame.
    pub frame_decoding_order: u16,
    /// Whether [`frame_decoding_order`](Self::frame_decoding_order) carries a
    /// valid value (i.e. the sender signaled decoding order information).
    pub is_frame_decoding_order_valid: bool,
    /// Sender-assigned frame sequence number used for loss detection and
    /// bursty-loss statistics.
    pub frame_sequence_number: u16,
    /// Whether [`frame_sequence_number`](Self::frame_sequence_number) carries a
    /// valid value.
    pub is_frame_sequence_number_valid: bool,
    /// `true` when at least one packet of this frame arrived out of RTP
    /// sequence-number order.
    pub is_out_of_order_packet: bool,
    /// `true` when this is the very first frame assembled by the buffer after
    /// initialization.
    pub is_first_frame: bool,
    /// Local wall-clock time when the last RTP packet belonging to this frame
    /// was received.
    pub frame_last_arrival_time: OffsetDateTime,
    /// `true` when this frame is an intra (IDR / LTRP) refresh frame that can
    /// be used as a decoder recovery point.
    pub is_refresh_frame: bool,
    /// Tile index identifying which spatial tile of the frame this sample belongs to.
    /// Only meaningful when `tiles_per_frame >= 2`; set to `0` for single-tile configurations.
    pub tile_id: u8,
    /// Wall-clock presentation time of this frame in seconds, computed from the RTP
    /// timestamp and the RTP clock rate, accounting for 32-bit timestamp rollover.
    pub video_frame_time: Duration,
    /// Long-Term Reference Picture (LTRP) reference frame identifier for this sample,
    /// or `None` if LTRP is disabled or no reference frame applies.
    pub reference_frame_for_ltr: Option<ReferenceFrameForLtrp>,

    pub presentation_time: Duration,
}

impl Default for VideoReceiverSampleBuffer {
    fn default() -> Self {
        Self {
            frame_payload: Vec::new(),
            frame_payload_length: 0,
            img_desc: PayloadRange::default(),
            vps: PayloadRange::default(),
            pps: PayloadRange::default(),
            sps: PayloadRange::default(),
            slice_data: PayloadRange::default(),
            payload_type: 0,
            timestamp: 0,
            has_received_intra_frame: None,
            frame_decoding_order: 0,
            is_frame_decoding_order_valid: false,
            frame_sequence_number: 0,
            is_frame_sequence_number_valid: false,
            is_out_of_order_packet: false,
            is_first_frame: false,
            frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
            is_refresh_frame: false,
            tile_id: 0,
            video_frame_time: Duration::ZERO,
            reference_frame_for_ltr: None,
            presentation_time: Duration::ZERO,
        }
    }
}

impl PayloadRange {
    /// Creates a new range.
    pub fn new(offset: usize, length: usize) -> Self {
        Self { offset, length }
    }

    /// Returns `true` if this range is empty (length == 0).
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }
}

impl VideoReceiverSampleBuffer {
    /// Extracts the bytes described by `range` from `frame_payload`, copying them into a new `Vec<u8>`.
    ///
    /// Returns an empty Some(`Vec`) if the range is empty.
    /// Returns `None` if the range extends beyond `frame_payload`.
    pub fn extract_payload(&self, range: PayloadRange) -> Option<Vec<u8>> {
        if range.is_empty() {
            return Some(Vec::new());
        }

        let payload_length = self
            .frame_payload
            .iter()
            .try_fold(0usize, |length, chunk| length.checked_add(chunk.len()))?;
        let end = range.offset.checked_add(range.length)?;
        if end > payload_length {
            return None;
        }

        let mut out = Vec::with_capacity(range.length);
        let mut remaining = range.length;
        let mut offset = range.offset;

        for chunk in &self.frame_payload {
            if chunk.is_empty() {
                continue;
            }

            if offset >= chunk.len() {
                offset -= chunk.len();
                continue;
            }

            let available = &chunk[offset..];
            let to_copy = remaining.min(available.len());
            out.extend_from_slice(&available[..to_copy]);
            remaining -= to_copy;
            offset = 0;

            if remaining == 0 {
                break;
            }
        }

        if remaining == 0 { Some(out) } else { None }
    }
}
