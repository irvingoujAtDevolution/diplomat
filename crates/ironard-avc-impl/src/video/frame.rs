use anyhow::Context as _;
use bytes::Bytes;
use index_list::{IndexList, ListIndex};
use ironard_avc_pdu::FragmentationNalu;
use time::OffsetDateTime;
use tracing::{debug, error, warn};

use crate::media_session::AvcRtpPacket;
use crate::{SEQUENCE_ID_WRAP_AROUND_THRESHOLD, TIMESTAMP_WRAP_AROUND_THRESHOLD};

/// Represents an AVC video frame being assembled from RTP parity packets.
///
/// A frame accumulates `ParityFrame` packets in ascending circular sequence-number order
/// until it is determined to be complete by [`Frame::is_frame_complete()`].
#[derive(Debug)]
pub struct Frame {
    /// RTP payload type identifier for the video codec.
    pub payload_type: u32,
    /// RTP timestamp shared by all packets belonging to this frame.
    pub packet_timestamp: u32,
    /// Synchronization source identifier from the RTP header.
    pub ssrc: u32,
    /// Long-Term Reference (LTR) picture bitmask from the media control info.
    pub ltr_bits: u32,
    /// Camera status flags from the media control info.
    pub camera_status: u32,
    /// Arrival time of the most recently received parity packet for this frame.
    pub frame_last_arrival_time: OffsetDateTime,
    /// Whether this frame has been recovered (e.g., via Forward Error Correction).
    ///
    /// Always `false` in the current implementation because FEC is not negotiated.
    pub is_recovered: bool,
    /// Whether this frame has been scheduled for decoding/playout.
    pub is_frame_scheduled: bool,
    /// Whether this frame is an intra-coded (key) frame.
    pub is_intra_frame: bool,
    /// Whether this frame is a Long-Term Reference Picture (LTRP) frame.
    pub is_ltrp_frame: bool,
    /// Identifies if this frame is the first frame in the video stream.
    pub is_first_frame: bool,
    /// Whether this frame has been evicted from the buffer (arrived too late for playout).
    pub is_evicted: bool,
    /// Ordered list of RTP parity packets that make up this frame.
    ///
    /// INVARIANT: Parity packets are inserted in ascending circular sequence-number order
    /// (using wrapping comparison with threshold `0x8000`). The list is sorted from the
    /// smallest to the highest sequence id in the circular `u16` space.
    pub parity_list: IndexList<ParityPacket>,
    /// Expected total number of video (parity) packets for this frame.
    ///
    /// Set from `VcMediaControlInfoFaceTimeVideo.frame_info.total_packets_per_frame`.
    /// Under normal network conditions this equals `video_packets_received` once the
    /// frame is fully assembled.
    pub video_packets_expected: u16,
    /// Counts all video-packet reception events for this frame's timestamp.
    ///
    /// This counter is incremented for every incoming packet whose `packet_timestamp`
    /// matches this frame, including packets that are ultimately discarded (e.g., due
    /// to a [`Self::payload_type`] mismatch). It therefore reflects total *received* attempts
    /// rather than the number of unique parity packets stored in `parity_list`.
    /// Consequently, this value may exceed `video_packets_expected` in anomalous
    /// network conditions.
    pub media_count: u16,

    /// Decoding Order Number (DON) for this frame.
    ///
    /// Used to validate that frames are scheduled in the correct decoding order
    /// and to detect DON gaps that require a decoder refresh.
    pub decoding_order: u16,
    /// Whether [`decoding_order`](Self::decoding_order) contains a valid value.
    pub is_decoding_order_valid: bool,
    /// Whether [`Self::frame_sequence_number`] contains a valid value.
    pub is_frame_sequence_number_valid: bool,
    /// Sequence number identifying this frame within the video stream.
    pub frame_sequence_number: u16,

    /// Frame sequence number of the immediately preceding frame in the buffer.
    pub prev_frame_sequence_number: u16,
    /// Whether [`Self::prev_frame_sequence_number`] contains a valid value.
    pub is_prev_frame_sequence_number_valid: bool,
    /// Whether sequence of frames has been marked as complete (all expected packets received).
    ///
    pub is_complete: bool,
    /// Timestamp when this frame started being tracked as evicted, or `None`
    /// if eviction tracking has not begun.
    pub start_of_tracking_evicted_frames: Option<OffsetDateTime>,

    /// Whether this frame was inserted out of timestamp order in the frame list.
    pub is_out_of_order: bool,
}

impl Frame {
    /// Returns the sequence number of the first parity packet in the list,
    /// or `None` if the parity list is empty.
    ///
    /// Frames are expected to contain at least one parity packet, but this invariant is
    /// hard to enforce (requires significant refactoring).
    pub fn sequence_number(&self) -> Option<u16> {
        self.parity_list.get_first().map(|first| first.sequence_number)
    }

    /// Returns `true` if this frame contains a contiguous, complete sequence of
    /// parity packets terminating in an `end_of_frame` marker.
    ///
    /// # Parameters
    /// - `highest_sequence_number_out`: If `Some`, the pointed-to `u16` is updated
    ///   to the highest (in circular u16 space) sequence number encountered during
    ///   traversal. If `None`, this tracking is skipped.
    pub fn is_frame_complete(&self, mut highest_sequence_number_out: Option<&mut u16>) -> bool {
        let Some(first_parity_packet) = self.parity_list.get_first() else {
            return false;
        };

        if !first_parity_packet.is_start {
            return false;
        }

        let mut parity_packet = first_parity_packet;
        let mut current_parity_packet_index = self.parity_list.first_index();
        loop {
            // INVARIANT:
            // * `parity_packet` is a valid packet already inserted in the parity list,
            // with a sequence number >= the first packet's sequence number (circular).
            // * All packets from `first_parity_packet` up to and including `parity_packet`
            // form a contiguous sequence where consecutive gaps are <= 2.
            // * If `highest_sequence_number_out` is `Some`, the pointed-to value reflects
            // the highest sequence number encountered so far in circular u16 space.
            if let Some(ref mut sequence_number_out) = highest_sequence_number_out {
                let sequence_number = parity_packet.sequence_number;
                let sequence_number_diff = sequence_number.wrapping_sub(**sequence_number_out);
                if sequence_number_diff < SEQUENCE_ID_WRAP_AROUND_THRESHOLD {
                    **sequence_number_out = sequence_number;
                }
            }

            if parity_packet.end_of_frame {
                return true;
            }

            current_parity_packet_index = self.parity_list.next_index(current_parity_packet_index);
            let Some(next_parity_packet) = self.parity_list.get(current_parity_packet_index) else {
                return false;
            };

            let before_seq = parity_packet.sequence_number;
            let after_seq = next_parity_packet.sequence_number;
            // Explicitly matching AVConference logic of tolerating 1 single frame missing.
            let gap = after_seq.wrapping_sub(before_seq);
            if 2 < gap {
                error!(?before_seq, ?after_seq, "Missing middle frames");
                return false;
            }

            parity_packet = next_parity_packet;
        }
    }

    /// Inserts `packet` into this frame's [`Frame::parity_list`] in ascending
    /// circular sequence-number order.
    ///
    /// # Parameters
    /// - `packet`: The incoming RTP parity packet to insert.
    /// - `decoding_order`: The Decoding Order Number (DON) carried by this packet.
    ///   If `None`, the DON is not presented in the stream.
    /// - `fragmentation_nalu`: Optional FU-A fragmentation header.
    ///   If `None`, the packet is treated as a complete, non-fragmented NAL unit.
    pub fn insert_parity_packet(
        &mut self,
        packet: AvcRtpPacket,
        decoding_order: Option<u16>,
        fragmentation_nalu: Option<FragmentationNalu>,
    ) -> anyhow::Result<()> {
        self.is_first_frame = self.is_first_frame || packet.is_first_packet;
        if packet.packet_arrival_time > self.frame_last_arrival_time {
            self.frame_last_arrival_time = packet.packet_arrival_time;
        }

        if let Some(decoding_order) = decoding_order {
            self.update_decoding_order(decoding_order);
        }

        let mut new_frame_insert_after_index = self.parity_list.first_index();
        if let Some(head_parity_frame) = self.parity_list.get(new_frame_insert_after_index) {
            let mut parity_sequence_number = head_parity_frame.sequence_number;
            let packet_sequence_number = packet.sequence_id;
            // We need to calculate the difference between sequence numbers with wrap around,
            // because sequence numbers are u16 and can wrap around.
            let wrap_around_diff = parity_sequence_number.wrapping_sub(packet_sequence_number);

            if wrap_around_diff >= SEQUENCE_ID_WRAP_AROUND_THRESHOLD {
                loop {
                    let next_index = self.parity_list.next_index(new_frame_insert_after_index);
                    let Some(parity_frame) = self.parity_list.get_mut(next_index) else {
                        break;
                    };

                    // We need to calculate the difference between sequence numbers with wrap around,
                    // because sequence numbers are u16 and can wrap around.
                    let wrap_around_diff = parity_frame.sequence_number.wrapping_sub(packet_sequence_number);
                    if parity_frame.sequence_number != packet_sequence_number
                        && wrap_around_diff < SEQUENCE_ID_WRAP_AROUND_THRESHOLD
                    {
                        break;
                    }

                    parity_sequence_number = parity_frame.sequence_number;
                    new_frame_insert_after_index = next_index;
                }
            } else if parity_sequence_number != packet_sequence_number {
                // New parity packet has lower sequence number than the head.
                // The new packet has to be new head.
                new_frame_insert_after_index = ListIndex::new();
            }

            if parity_sequence_number == packet_sequence_number {
                let parity_frame = self
                    .parity_list
                    .get_mut(new_frame_insert_after_index)
                    .context("parity frame index out of order")?;

                warn!(sequence_number=?packet_sequence_number, "Duplicate parity packet");
                parity_frame.num_times_received += 1;
                return Ok(());
            }
        }

        let (is_start, is_end) = fragmentation_nalu
            .map(|fragmentation_nalu| (fragmentation_nalu.is_start, fragmentation_nalu.is_end))
            .unwrap_or((true, true));

        let parity_frame = ParityPacket {
            sequence_number: packet.sequence_id,
            packet_timestamp: packet.packet_timestamp,
            is_start,
            is_end,
            end_of_frame: packet.end_of_frame,
            packet_arrival_time: packet.packet_arrival_time,
            num_times_received: 1,
            rtp_payload: packet.payload,
        };

        if new_frame_insert_after_index.is_none() {
            self.parity_list.insert_first(parity_frame);
        } else {
            self.parity_list
                .insert_after(new_frame_insert_after_index, parity_frame);
        }

        Ok(())
    }

    pub(crate) fn update_decoding_order(&mut self, decoding_order: u16) {
        if self.is_decoding_order_valid {
            if self.decoding_order != decoding_order {
                warn!(previous=?self.decoding_order, new=?decoding_order,
                    "Decoding order is different within a frame");
            }
        } else {
            self.is_decoding_order_valid = true;
        }

        self.decoding_order = decoding_order;
    }

    /// Scans the assembled parity list for gaps in RTP sequence numbers and emits
    /// a `warn!` event listing every missing sequence number.
    ///
    /// Only emits a warning when at least one gap is detected (`missing_count > 0`).
    /// Should be called only in the error path, after frame assembly has failed.
    pub(crate) fn log_missing_sequence_numbers(&self) {
        const MAX_LOGGED_MISSING: usize = 20;

        let mut logged = 0usize;
        let mut missing_count = 0;
        let mut missing_list = String::new();
        let Some(first_parity_packet) = self.parity_list.get_first() else {
            return;
        };

        let mut last_seq = first_parity_packet.sequence_number;
        for parity_packet in self.parity_list.iter().skip(1) {
            let expected_next = last_seq.wrapping_add(1);
            let current_seq = parity_packet.sequence_number;

            let gap = current_seq.wrapping_sub(expected_next);
            if 0 < gap && gap < SEQUENCE_ID_WRAP_AROUND_THRESHOLD {
                let mut seq = expected_next;
                while seq != current_seq {
                    missing_count += 1;

                    match logged {
                        value if value < MAX_LOGGED_MISSING => {
                            if !missing_list.is_empty() {
                                missing_list.push(' ');
                            }
                            missing_list.push_str(&format!("({})", seq));
                            logged += 1;
                        }
                        MAX_LOGGED_MISSING => {
                            missing_list.push_str(" ...");
                            logged += 1;
                        }
                        _ => {}
                    };

                    seq = seq.wrapping_add(1);
                }
            }

            last_seq = parity_packet.sequence_number;
        }

        if 0 < missing_count {
            warn!(missing_media_packets_count=?missing_count, media_count=?self.parity_list.len(),
                frame_sequence_number=?self.frame_sequence_number,
                ssrc=self.ssrc,
                "Error in assembly, missing packets: {missing_list}");
        }
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            payload_type: 0,
            packet_timestamp: 0,
            ssrc: 0,
            ltr_bits: 0,
            camera_status: 0,
            frame_last_arrival_time: OffsetDateTime::UNIX_EPOCH,
            is_recovered: false,
            is_frame_scheduled: false,
            is_intra_frame: false,
            is_ltrp_frame: false,
            is_first_frame: false,
            is_evicted: false,
            parity_list: IndexList::new(),

            video_packets_expected: 0,
            media_count: 0,

            decoding_order: 0,
            is_decoding_order_valid: false,
            is_frame_sequence_number_valid: false,
            frame_sequence_number: 0,

            prev_frame_sequence_number: 0,
            is_prev_frame_sequence_number_valid: false,
            is_complete: false,

            start_of_tracking_evicted_frames: None,

            is_out_of_order: false,
        }
    }
}

/// A single RTP parity packet within a video frame.
#[derive(Debug, PartialEq, Eq)]
pub struct ParityPacket {
    /// RTP sequence number of this packet.
    pub sequence_number: u16,
    /// RTP timestamp of this packet (should match the parent frame's timestamp).
    pub packet_timestamp: u32,
    /// Whether this packet contains the start of a fragmented NAL unit.
    ///
    /// Both [`Self::is_start`] and [`Self::is_end`] are set to `true` for a standalone
    /// (non-fragmented) packet.
    pub is_start: bool,
    /// Whether this packet contains the end of a fragmented NAL unit.
    ///
    /// Both [`Self::is_start`] and [`Self::is_end`] are set to `true` for a standalone
    /// (non-fragmented) packet.
    pub is_end: bool,
    /// Whether this packet is the last packet of the frame (frame boundary marker).
    pub end_of_frame: bool,
    /// Local arrival time when this packet was received.
    pub packet_arrival_time: OffsetDateTime,
    /// Number of times this packet has been received (detects duplicates).
    pub num_times_received: usize,
    /// Raw RTP payload bytes carried by this packet.
    pub rtp_payload: Bytes,
}

impl Default for ParityPacket {
    fn default() -> Self {
        ParityPacket {
            sequence_number: 0,
            packet_timestamp: 0,
            is_start: false,
            is_end: false,
            end_of_frame: false,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            num_times_received: 0,
            rtp_payload: Default::default(),
        }
    }
}

pub(crate) fn update_previous_frame_sequence_number(
    frame_list: &mut IndexList<Frame>,
    frame_index: ListIndex,
    is_new_frame_out_of_order: bool,
) -> anyhow::Result<()> {
    let (new_frame_sequence_number, new_frame_is_frame_sequence_number_valid) = {
        let new_frame = frame_list.get_mut(frame_index).context("frame index out of order")?;
        (
            new_frame.frame_sequence_number,
            new_frame.is_frame_sequence_number_valid,
        )
    };

    if is_new_frame_out_of_order
        && let Some(frame_after_new_frame) = frame_list.get_mut(frame_list.next_index(frame_index))
    {
        frame_after_new_frame.prev_frame_sequence_number = new_frame_sequence_number;
        frame_after_new_frame.is_prev_frame_sequence_number_valid = new_frame_is_frame_sequence_number_valid;
    }

    let frame_before_new_frame_index = frame_list.prev_index(frame_index);
    if let Some((frame_before_new_frame_sequence_number, frame_before_new_frame_is_frame_sequence_number_valid)) =
        frame_list
            .get(frame_before_new_frame_index)
            .map(|frame_before_new_frame| {
                (
                    frame_before_new_frame.frame_sequence_number,
                    frame_before_new_frame.is_frame_sequence_number_valid,
                )
            })
    {
        let new_frame = frame_list
            .get_mut(frame_index)
            .context("frame index out of order when updating previous frame sequence number")?;

        new_frame.prev_frame_sequence_number = frame_before_new_frame_sequence_number;
        new_frame.is_prev_frame_sequence_number_valid = frame_before_new_frame_is_frame_sequence_number_valid;
    }

    let new_frame_prev_sequence_number = frame_list
        .get(frame_index)
        .map(|new_frame| new_frame.prev_frame_sequence_number)
        .context("frame index out of order when getting previous frame sequence number")?;

    let (frame_after_new_frame_sequence_number, frame_after_new_frame_previous_sequence_number) = frame_list
        .get(frame_list.next_index(frame_index))
        .map(|frame_after_new_frame| {
            (
                frame_after_new_frame.frame_sequence_number,
                frame_after_new_frame.prev_frame_sequence_number,
            )
        })
        .unwrap_or_default();

    debug!(
        ?is_new_frame_out_of_order,
        new_frame.sequence_number=?new_frame_sequence_number,
        new_frame.prev_sequence_number=?new_frame_prev_sequence_number,
        new_frame.next.sequence_number=?frame_after_new_frame_sequence_number,
        new_frame.next.prev_sequence_number=?frame_after_new_frame_previous_sequence_number,
        "Updated previous frame sequence number for a new frame"
    );

    Ok(())
}

/// Inserts a [`Frame`] into an ordered frame list, maintaining ascending RTP
/// timestamp order.
///
/// The frame is placed after the last existing frame whose timestamp is less
/// than or equal to the new frame's timestamp (accounting for 32-bit
/// wraparound). If the new frame's timestamp is older than the list head, it
/// is inserted at the front.
///
/// After insertion, the `prev_frame_sequence_number` links of the surrounding
/// frames are updated via [`update_previous_frame_sequence_number`].
pub fn add_frame_to_buffer_in_order(frames_list: &mut IndexList<Frame>, frame: Frame) -> anyhow::Result<()> {
    let mut inserted_frame_index_after = ListIndex::new();
    let mut is_new_frame_out_of_order = false;

    if let Some(head) = frames_list.get_first() {
        let packet_timestamp = frame.packet_timestamp;
        let mut index = frames_list.first_index();
        let head_timestamp = head.packet_timestamp;

        let timestamp_wrap_around_diff = head_timestamp.wrapping_sub(packet_timestamp);
        if packet_timestamp == head_timestamp || timestamp_wrap_around_diff >= TIMESTAMP_WRAP_AROUND_THRESHOLD {
            loop {
                let next_index = frames_list.next_index(index);
                let Some(next_frame) = frames_list.get(next_index) else {
                    break;
                };

                let timestamp_wrap_around_diff = next_frame.packet_timestamp.wrapping_sub(packet_timestamp);
                if frame.packet_timestamp != next_frame.packet_timestamp
                    && timestamp_wrap_around_diff < TIMESTAMP_WRAP_AROUND_THRESHOLD
                {
                    is_new_frame_out_of_order = true;
                    break;
                }

                index = next_index;
            }

            inserted_frame_index_after = index;
        } else {
            is_new_frame_out_of_order = true;
        }
    }

    let frame_insert_position = if inserted_frame_index_after.is_none() {
        frames_list.insert_first(frame)
    } else {
        frames_list.insert_after(inserted_frame_index_after, frame)
    };

    update_previous_frame_sequence_number(frames_list, frame_insert_position, is_new_frame_out_of_order)
}
