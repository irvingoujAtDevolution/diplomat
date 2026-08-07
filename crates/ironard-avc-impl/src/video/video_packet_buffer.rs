use core::ops::Not as _;
use std::borrow::Cow;

use anyhow::Context as _;
use index_list::{IndexList, ListIndex};
use ironard_avc_pdu::{AVCC_LENGTH_PREFIX_SIZE, FragmentationNalu, VcMediaControlInfoFaceTimeVideo};
use ironvnc_core::ReadCursor;
use time::{Duration, OffsetDateTime};
use tracing::{debug, error, trace, warn};

use super::frame::{Frame, update_previous_frame_sequence_number};
use super::hevc::{ProcessedHevcPacketOutcome, ReadFrameSliceMetadata, rtp_process_hevc_packet};
use super::sample_buffer::{HasReceivedIntraFrame, PayloadRange, ReferenceFrameForLtrp, VideoReceiverSampleBuffer};
use super::slice::SliceType;
use crate::clock::{Clock, SystemClock};
use crate::media_session::AvcRtpPacket;
use crate::video::bursty_loss_stats::BurstyLossStatistics;
use crate::video::frame::{ParityPacket, add_frame_to_buffer_in_order};
use crate::video::key_frame_request_reason::KeyFrameRequestReason;
use crate::video::video_handle::{FrameType, read_frame_slice};
use crate::{DECODING_ORDER_WRAP_AROUND_THRESHOLD, SEQUENCE_ID_WRAP_AROUND_THRESHOLD, TIMESTAMP_WRAP_AROUND_THRESHOLD};

/// Max amount of slices allowed to present in a single frame.
const MAX_SLICES: usize = 8;

const LATE_FRAME_DELAY_HIST_BUCKET_RANGES: [u32; 24] = [
    0, 2, 4, 6, 8, 0xA, 0xF, 0x14, 0x1E, 0x28, 0x32, 0x3C, 0x46, 0x50, 0x5A, 0x64, 0x96, 0xC8, 0xFA, 0x12C, 0x15E,
    0x190, 0x1C2, 0x1F4,
];
const LATE_FRAME_DELAY_HIST_ACTIVE_BUCKETS_COUNT: usize = 22;

pub const BURSTY_STATISTICS_MASK: u16 = 0x7F;

const BURSTY_LOSS_STATISTICS_HISTORY_SIZE: usize = 128;

/// Size of each dimension of the video loss histograms.
///
/// AVConference uses a 102x102 histogram, but both row and column indices are capped at 102 (inclusive),
/// which can lead to out-of-bounds access (valid indices range is [0..=101]).
/// We increase the size to 103 to safely support indexing in the range [0..=102].
const LOSS_HISTOGRAM_SIZE: usize = 103;

const MIN_FRAME_AGE_FOR_LOSS_STATS: Duration = Duration::milliseconds(250);

type LossHistogram2D = [[u16; LOSS_HISTOGRAM_SIZE]; LOSS_HISTOGRAM_SIZE];

#[derive(Debug, Default)]
pub struct FrameDecodingOrderCtx {
    pub packet_timestamp: u32,
    pub decoding_order: u16,
    pub is_decoding_order_valid: bool,
}

/// Metadata result of [`VideoPacketBuffer::get_next_frame()`].
///
/// Contains the assembled sample buffer (when assembly succeeded) together with
/// metadata that the caller needs for Long-Term Reference Picture (LTRP)
/// signaling, decoder-refresh decisions, and camera status reporting.
#[derive(Debug, Default)]
pub struct GetNextFrameResult {
    /// If [`VideoPacketBuffer::get_next_frame()`] returns false
    /// (the frame could not be fully assembled), this carries the reason.
    /// Used by the caller to decide whether to request an intra-refresh from
    /// the sender.
    pub refresh_reason: Option<KeyFrameRequestReason>,
    /// `true` when assembling frames from the incomplete
    /// (evicted) frame list rather than the primary frame list.
    /// This value can be set to true if [`VideoPacketBuffer::get_next_frame()`] returns false.
    pub assembling_past_incomplete_frame: bool,
    /// Identifies the reference frame — either by RTP timestamp or
    /// by decoding order number, depending on the session configuration.
    /// Can be present only when [`VideoPacketBuffer::get_next_frame`] succeeded.
    pub reference_frame_for_ltrp: Option<ReferenceFrameForLtrp>,
    /// Camera status word copied from the assembled frame.
    /// Can be present only when [`VideoPacketBuffer::get_next_frame`] succeeded.
    pub camera_status: u32,
    /// The assembled video sample buffer ready for decoding, or `None` when
    /// the frame was dequeued but assembly failed (see [`refresh_reason`](Self::refresh_reason)).
    /// Value is present only when [`VideoPacketBuffer::get_next_frame()`] succeeded.
    pub sample_buffer: Option<VideoReceiverSampleBuffer>,
    /// When `true`, the caller should send a FIR (Full Intra Request).
    /// This value can be set to true if [`VideoPacketBuffer::get_next_frame()`] returns false.
    pub picture_loss: bool,
}

// TODO: Support enqueue failed frames to jitter buffer.
pub struct VideoPacketBuffer {
    #[expect(dead_code, reason = "TO BE USED")]
    first_seq_number: u16,
    #[expect(dead_code, reason = "TO BE USED")]
    first_timestamp: u32,
    /// Sorted list of frames ordered by RTP timestamp (ascending).
    ///
    /// New frames are inserted after the last frame with a smaller timestamp.
    frames_list: IndexList<Frame>,

    /// Local time when the most recent packet was processed by the buffer.
    last_time_packet_processed: OffsetDateTime,
    /// Local time when the most recent frame was assembled for decoding.
    last_assembled_frame_time: OffsetDateTime,
    /// RTP timestamp of the most recently assembled frame.
    ///
    /// A packet is considered evicted (late) when its timestamp equals this
    /// value, or when wrapping subtraction indicates it is older
    /// (i.e. `packet_timestamp.wrapping_sub(last_assembled_timestamp) >= 0x8000_0000`).
    last_assembled_timestamp: u32,

    last_assembled_not_evicted_frame_timestamp: u32,
    /// Frame sequence number of the most recently assembled frame.
    last_assembled_frame_sequence_number: u16,
    /// RTP sequence number of the most recently assembled parity packet.
    last_assembled_sequence_number: u16,

    last_assembled_incomplete_frame_time: OffsetDateTime,
    /// Determines whether to collect evicted(late) frames.
    /// AVConference seems to have this option always disabled.
    should_schedule_past_incomplete_frame: bool,

    /// RTP timestamp of the last playout point, used to estimate local arrival
    /// times for evicted frames.
    last_playout_rtp_timestamp: u32,

    /// Per-frame ring buffer of bursty packet loss statistics, indexed by
    /// `frame_sequence_number & BURSTY_STATISTICS_MASK`.
    bursty_loss_statistics: [BurstyLossStatistics; BURSTY_LOSS_STATISTICS_HISTORY_SIZE],
    /// Cached snapshot of the bursty loss statistics for the frame with the highest packet loss,
    /// stored for deferred processing.
    cached_bursty_loss_statistics: BurstyLossStatistics,

    /// Whether Decoding Order Numbers (DON) are present in the stream.
    ///
    /// When `true`, the buffer validates DON consistency during parity packet
    /// insertion and frame scheduling.
    is_decoding_order_present: bool,

    /// RTP clock rate (in Hz) used to convert RTP timestamp differences to
    /// seconds (i.e. `rtp_diff / deferred_assembly_offset` → seconds).
    ///
    /// Defaults to [`RTP_CLOCK_RATE`] (24 kHz).
    deferred_assembly_offset: f64,

    /// Running count of evicted (late) frames that have been successfully
    /// scheduled for decoding.
    late_frames_scheduled_count: usize,

    /// Number of frames currently being tracked as evicted (arrived too late
    /// for playout).
    evicted_frames_tracked_count: u32,

    /// Histogram of recovery delays for evicted frames, bucketed by
    /// [`LATE_FRAME_DELAY_HIST_BUCKET_RANGES`] thresholds.
    ///
    /// NOTE: AVConference keeps only 22 buckets, although
    /// `LATE_FRAME_DELAY_HIST_BUCKET_RANGES` defines 24 boundary values.
    late_frame_delay_hist: [usize; LATE_FRAME_DELAY_HIST_ACTIVE_BUCKETS_COUNT],
    /// Sum of all recovery delays (in milliseconds) across evicted frames
    /// that were successfully assembled late.
    accumulated_recovery_delay: Duration,
    /// Maximum observed recovery delay (in milliseconds) among all evicted
    /// frames that were successfully assembled.
    max_recovery_delay: Duration,
    /// Number of evicted frames that were successfully recovered (assembled
    /// after being marked late).
    evicted_frames_recovered_count: u32,
    /// Running average of recovery delay for evicted frames:
    /// `accumulated_recovery_delay / evicted_frames_recovered_count`.
    average_late_packet_delay_for_evicted_frames: Duration,
    /// Fraction of tracked evicted frames that were recovered:
    /// `evicted_frames_recovered_count / evicted_frames_tracked_count`.
    perc_of_evicted_frames_recover: f64,

    /// Evicted (late) frames. They don't appear unless [`Self::should_schedule_past_incomplete_frame`]
    /// is enabled.
    incompleted_frames_list: IndexList<Frame>,
    /// Whether the incomplete frames list has been flushed during past
    /// incomplete frame scheduling.
    is_incomplete_frames_too_old: bool,
    /// RTP sequence number of the previously scheduled parity packet, used to
    /// verify continuity when scheduling the next frame.
    prev_seq_number: u16,

    /// Source of the current UTC date and time.
    clock: Box<dyn Clock>,
    /// 2D histogram of video packet loss per frame, indexed as `[frame_size][packets_lost]`.
    video_loss_histogram: LossHistogram2D,

    /// Minimum age a frame's statistics entry must have before it is considered eligible for
    /// processing by [`Self::process_frame_stats`].
    ///
    /// Defaults to [MIN_FRAME_AGE_FOR_LOSS_STATS].
    min_frame_age_for_loss_stats: Duration,
    /// Number of frames that failed to assemble (any [`KeyFrameRequestReason`]).
    bad_frames_count: usize,

    /// Current frame width in pixels, updated when an IMGDESC or SPS is received.
    frame_width: u32,
    /// Current frame height in pixels, updated when an IMGDESC or SPS is received.
    frame_height: u32,
    /// Tracks whether an intra-frame description has been received and its source.
    /// `None` until the first IMGDESC or SPS arrives; frames are rejected until set.
    has_received_intra_frame: Option<HasReceivedIntraFrame>,

    /// Cached slice segment addresses from the most recent frame that established
    /// the slice layout. Subsequent frames are checked against this to detect
    /// layout changes (unless [`Self::ignore_slice_mismatch`] is set).
    slices_cache_array: Vec<u32>,
    /// When `true`, slice layout mismatches between frames are tolerated instead
    /// of triggering [`KeyFrameRequestReason::SlicesDontMatchWithoutNewImageDescription`].
    ignore_slice_mismatch: bool,

    /// Set to `true` when the decoder state is considered unreliable (e.g. after
    /// packet loss without a refresh frame). While set, non-refresh evicted frames
    /// are rejected with [`KeyFrameRequestReason::DecoderRequested`].
    is_decoder_out_of_sync: bool,

    /// Set to `true` by [`assemble_frame_impl`] when an evicted (incomplete) frame is
    /// successfully assembled while `should_schedule_past_incomplete_frame` is active.
    /// Consumed in [`get_next_frame_impl`] to trigger the merge of remaining
    /// `incompleted_frames_list` entries back into `frames_list`, after which it is
    /// cleared to `false`.
    assembled_incomplete_frame: bool,

    /// The error reason from the most recent failed frame assembly attempt,
    /// used for diagnostics.
    last_frame_assembly_error: Option<KeyFrameRequestReason>,

    /// Total number of frame assembly attempts (successful + failed).
    frame_assemble_attempts: usize,
    /// Number of frame assembly attempts that failed.
    failed_frame_assemble_count: usize,
    /// Number of frame assembly attempts that succeeded.
    successful_frame_assemble_count: usize,
    /// Secondary success counter (mirrors [`Self::successful_frame_assemble_count`]).
    /// Kept for parity with AVConference's internal bookkeeping.
    // TODO: Research how it's used.
    successful_frame_assemble_count2: usize,

    seen_intra_frame: bool,
    intra_frames_received_count: usize,

    pixel_count_threshold_for_dynamic_video_jitter_buffer_mode: u32,
}

impl VideoPacketBuffer {
    pub fn new(
        time_now: OffsetDateTime,
        is_decoding_order_present: bool,
        deferred_assembly_offset: f64,
        first_packet: &AvcRtpPacket,
    ) -> Self {
        VideoPacketBuffer {
            first_seq_number: first_packet.sequence_id,
            first_timestamp: first_packet.packet_timestamp,
            frames_list: IndexList::new(),
            last_time_packet_processed: time_now,
            last_assembled_frame_time: time_now,
            // NOTE: RTP timestamps are known to be able to overflow, so this logic is sound.
            last_assembled_timestamp: first_packet.packet_timestamp.wrapping_sub(1),
            last_assembled_not_evicted_frame_timestamp: 0,
            last_assembled_frame_sequence_number: 0,
            last_assembled_sequence_number: 0,
            last_assembled_incomplete_frame_time: OffsetDateTime::UNIX_EPOCH,
            should_schedule_past_incomplete_frame: false,

            last_playout_rtp_timestamp: 0,
            bursty_loss_statistics: [Default::default(); BURSTY_LOSS_STATISTICS_HISTORY_SIZE],
            cached_bursty_loss_statistics: Default::default(),
            is_decoding_order_present,
            deferred_assembly_offset,
            late_frames_scheduled_count: 0,
            evicted_frames_tracked_count: 0,

            late_frame_delay_hist: [0; LATE_FRAME_DELAY_HIST_ACTIVE_BUCKETS_COUNT],
            accumulated_recovery_delay: Duration::default(),
            max_recovery_delay: Duration::default(),
            evicted_frames_recovered_count: 0,
            average_late_packet_delay_for_evicted_frames: Duration::default(),
            perc_of_evicted_frames_recover: 0.0,
            incompleted_frames_list: Default::default(),
            is_incomplete_frames_too_old: false,
            // NOTE: RTP sequence numbers are known to be able to overflow, so this logic is sound.
            prev_seq_number: first_packet.sequence_id.wrapping_sub(1),
            clock: Box::new(SystemClock),
            video_loss_histogram: [[0; LOSS_HISTOGRAM_SIZE]; LOSS_HISTOGRAM_SIZE],
            min_frame_age_for_loss_stats: MIN_FRAME_AGE_FOR_LOSS_STATS,
            bad_frames_count: 0,
            frame_width: 0,
            frame_height: 0,
            has_received_intra_frame: None,
            slices_cache_array: vec![],
            ignore_slice_mismatch: false,
            is_decoder_out_of_sync: false,
            last_frame_assembly_error: None,
            frame_assemble_attempts: 0,
            failed_frame_assemble_count: 0,
            successful_frame_assemble_count: 0,
            successful_frame_assemble_count2: 0,
            seen_intra_frame: false,
            intra_frames_received_count: 0,
            assembled_incomplete_frame: false,
            pixel_count_threshold_for_dynamic_video_jitter_buffer_mode: 0,
        }
    }

    #[must_use]
    pub fn with_clock(mut self, clock: Box<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    pub fn add_packet(
        &mut self,
        packet: AvcRtpPacket,
        decoding_order: u16,
        fragmentation_nalu: Option<FragmentationNalu>,
        control_info: VcMediaControlInfoFaceTimeVideo,
    ) -> anyhow::Result<()> {
        let time_now = self.clock.now_utc();
        self.last_time_packet_processed = time_now;
        let frame_sequence_number = control_info
            .frame_info
            .as_ref()
            .map_or(0, |frame_info| frame_info.frame_sequence_number);

        let decoding_order = if self.is_decoding_order_present {
            Some(decoding_order)
        } else {
            None
        };

        let timestamp_diff = packet.packet_timestamp.wrapping_sub(self.last_assembled_timestamp);
        let mut is_out_of_order = timestamp_diff >= TIMESTAMP_WRAP_AROUND_THRESHOLD;
        let is_evicted = is_out_of_order || packet.packet_timestamp == self.last_assembled_timestamp;

        if self.should_schedule_past_incomplete_frame {
            is_out_of_order = false;
        }

        // Borrow checker workaround to modify self and incompleted_frames_list/frames_list at the same time.
        let mut frames_list = if is_evicted {
            core::mem::take(&mut self.incompleted_frames_list)
        } else {
            core::mem::take(&mut self.frames_list)
        };

        let status = self.add_packet_impl(
            &mut frames_list,
            packet,
            is_evicted,
            is_out_of_order,
            decoding_order,
            fragmentation_nalu,
            control_info,
            time_now,
        );

        if is_evicted {
            self.incompleted_frames_list = frames_list;
        } else {
            self.frames_list = frames_list;
        }

        self.correct_frame_stats(frame_sequence_number);

        status
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "function has one call site, so it's fine to have many arguments"
    )]
    fn add_packet_impl(
        &mut self,
        frames_list: &mut IndexList<Frame>,
        packet: AvcRtpPacket,
        is_evicted: bool,
        is_out_of_order: bool,
        decoding_order: Option<u16>,
        fragmentation_nalu: Option<FragmentationNalu>,
        control_info: VcMediaControlInfoFaceTimeVideo,
        time_now: OffsetDateTime,
    ) -> anyhow::Result<()> {
        let packet_timestamp = packet.packet_timestamp;
        let (video_packets_expected, frame_sequence_number) =
            control_info.frame_info.as_ref().map_or((0, 0), |frame_info| {
                (frame_info.total_packets_per_frame, frame_info.frame_sequence_number)
            });

        let is_frame_sequence_number_valid = control_info.frame_info.is_some();

        trace!(?frame_sequence_number, ?is_frame_sequence_number_valid,
            sequence_id=?packet.sequence_id, timestamp=?packet.packet_timestamp, "Add a packet");

        if is_out_of_order {
            warn!(?self.last_assembled_timestamp, ?packet_timestamp, "Received a packet out of order");
        }

        if is_evicted {
            let sequence_number = if is_frame_sequence_number_valid {
                frame_sequence_number
            } else {
                packet.sequence_id
            };

            let last_sequence_number = if is_frame_sequence_number_valid {
                &self.last_assembled_frame_sequence_number
            } else {
                &self.last_assembled_sequence_number
            };
            let should_handle_evicted_frame = self.should_schedule_past_incomplete_frame
                && sequence_number.wrapping_sub(*last_sequence_number) < SEQUENCE_ID_WRAP_AROUND_THRESHOLD;
            if !should_handle_evicted_frame {
                if packet_timestamp == self.last_assembled_timestamp {
                    #[expect(
                        clippy::as_conversions,
                        reason = "time_now is always bigger than self.last_assembled_frame_time"
                    )]
                    let primary_offset = (time_now - self.last_assembled_frame_time).whole_seconds() as u32;
                    let primary_offset = f64::from(primary_offset);
                    // NOTE: `assemble_diff` will be always zero, because this block is executed only when
                    // packet_timestamp == self.last_assembled_timestamp. We do the same as AVConference does,
                    // although this block is also executed in case of FEC packet in AVConference, but we don't have it
                    // in ARD AVC session.
                    let assemble_diff = self.last_assembled_timestamp - packet_timestamp;
                    let late_time = primary_offset + (f64::from(assemble_diff) / self.deferred_assembly_offset);
                    debug!(frame_timestamp=?packet_timestamp, last_assembled_timestamp=?self.last_assembled_timestamp, ?sequence_number,?frame_sequence_number,
                    "Discarding packet that arrived {late_time}s late");
                }

                return Ok(());
            }

            // Explicitly call `correct_frame_stats` although it's also called in `add_packet`.
            // AVConference does it this way.
            self.correct_frame_stats(frame_sequence_number);
        }

        let mut new_frame_insert_after_index = ListIndex::new();
        let mut is_new_frame_out_of_order = true;
        if let Some(head) = frames_list.get_first() {
            let mut prev_frame_timestamp = head.packet_timestamp;
            new_frame_insert_after_index = frames_list.first_index();

            let timestamp_wrap_around_diff = prev_frame_timestamp.wrapping_sub(packet_timestamp);
            if timestamp_wrap_around_diff >= TIMESTAMP_WRAP_AROUND_THRESHOLD {
                loop {
                    let next_index = frames_list.next_index(new_frame_insert_after_index);
                    let Some(next_frame) = frames_list.get(next_index) else {
                        break;
                    };
                    prev_frame_timestamp = next_frame.packet_timestamp;

                    let timestamp_wrap_around_diff = prev_frame_timestamp.wrapping_sub(packet_timestamp);
                    if timestamp_wrap_around_diff < TIMESTAMP_WRAP_AROUND_THRESHOLD {
                        // Detect if it's parity frame, not a standalone one.
                        if prev_frame_timestamp == packet_timestamp {
                            new_frame_insert_after_index = next_index;
                        }

                        break;
                    }
                    new_frame_insert_after_index = next_index;
                }
            } else if prev_frame_timestamp != packet_timestamp {
                // New frame has lower NTP timestamp than head frame.
                // The new frame has to be new head.
                new_frame_insert_after_index = ListIndex::new();
            }

            if prev_frame_timestamp == packet_timestamp {
                let frame = frames_list
                    .get_mut(new_frame_insert_after_index)
                    .context("frame index out of order")?;

                frame.media_count += 1;

                // AVConference explicitly updates `frame.camera_status` when it's not zero.
                // It can be a non-zero value in case, we received base frame,
                // and now handle a parity packet of the frame.
                if frame.camera_status != 0 {
                    frame.camera_status |= u32::from(control_info.camera_status);
                }

                frame.is_evicted = is_evicted;
                frame.is_out_of_order = is_out_of_order;
                let result = if frame.payload_type == packet.payload_type {
                    frame.insert_parity_packet(packet, decoding_order, fragmentation_nalu)
                } else {
                    warn!(
                        "Discarding packet: {}, frame: {}. Packet payload disagree, first {}, then {}",
                        packet.sequence_id, packet.packet_timestamp, frame.payload_type, packet.payload_type
                    );
                    Ok(())
                };
                return result;
            }
        } else {
            is_new_frame_out_of_order = false;
        };

        let new_frame = Frame {
            payload_type: packet.payload_type,
            packet_timestamp: packet.packet_timestamp,
            ssrc: packet.ssrc,
            ltr_bits: u32::from(control_info.ltr_bits),
            camera_status: u32::from(control_info.camera_status),
            frame_last_arrival_time: packet.packet_arrival_time,
            is_evicted,
            parity_list: IndexList::new(),
            video_packets_expected,
            is_frame_sequence_number_valid,
            frame_sequence_number,
            is_out_of_order,
            media_count: 1,
            ..Default::default()
        };

        let new_frame_index = self
            .insert_new_frame(
                frames_list,
                new_frame_insert_after_index,
                new_frame,
                is_new_frame_out_of_order,
                time_now,
            )
            .context("failed to insert new frame")?;

        let frame = frames_list
            .get_mut(new_frame_index)
            .expect("frame was just successfully inserted into list, so the frame index is valid");

        frame
            .insert_parity_packet(packet, decoding_order, fragmentation_nalu)
            .context("failed to insert parity packet")?;

        Ok(())
    }

    fn insert_new_frame(
        &mut self,
        frames_list: &mut IndexList<Frame>,
        new_frame_insert_after_index: ListIndex,
        mut new_frame: Frame,
        is_new_frame_out_of_order: bool,
        time_now: OffsetDateTime,
    ) -> anyhow::Result<ListIndex> {
        if new_frame.is_evicted {
            let seconds_offset = (f64::from(self.last_playout_rtp_timestamp) - f64::from(new_frame.packet_timestamp))
                / self.deferred_assembly_offset;
            let packet_local_time = time_now - Duration::seconds_f64(seconds_offset);
            self.start_tracking_evicted_frame_stats(&mut new_frame, packet_local_time);
        }

        let inserted_frame_index = if new_frame_insert_after_index.is_none() {
            frames_list.insert_first(new_frame)
        } else {
            frames_list.insert_after(new_frame_insert_after_index, new_frame)
        };

        update_previous_frame_sequence_number(frames_list, inserted_frame_index, is_new_frame_out_of_order)
            .context("failed to update previous frame sequence number after an inserted frame")?;

        Ok(inserted_frame_index)
    }

    pub fn correct_frame_stats(&mut self, frame_sequence_number: u16) {
        let frame_index = usize::from(frame_sequence_number & BURSTY_STATISTICS_MASK);
        let burst_loss_stat = &mut self.bursty_loss_statistics[frame_index];

        if burst_loss_stat.frame_sequence_number == Some(frame_sequence_number) {
            burst_loss_stat.max_video_packets_lost_per_frame =
                burst_loss_stat.max_video_packets_lost_per_frame.saturating_sub(1);

            debug!(?frame_sequence_number, ?frame_index,
                max_video_packets_lost_per_frame=?burst_loss_stat.max_video_packets_lost_per_frame,
                "Correct frame loss");
        }
    }

    /// Scans the bursty-loss statistics ring buffer, updates the video loss histograms and
    /// saves the entry with the highest loss ratio in [`Self::cached_bursty_loss_statistics`].
    pub fn process_frame_stats(&mut self, last_assembled_frame_time: OffsetDateTime) {
        const MIN_ELIGIBLE_FRAME_AGE_LOWER_BOUND: Duration = Duration::milliseconds(50);
        const MIN_ELIGIBLE_FRAME_AGE_UPPER_BOUND: Duration = Duration::milliseconds(750);
        const MULTIPLIER: f64 = 1.2;

        let mut max_loss_frame_stats = BurstyLossStatistics::default();
        let mut max_loss_frame_loss_ratio = 0.0;
        let mut max_loss_frame_index = None;

        let min_eligible_frame_age = self
            .min_frame_age_for_loss_stats
            .clamp(MIN_ELIGIBLE_FRAME_AGE_LOWER_BOUND, MIN_ELIGIBLE_FRAME_AGE_UPPER_BOUND)
            * MULTIPLIER;

        for (i, burst_lost_stat) in self.bursty_loss_statistics.iter_mut().enumerate() {
            let is_eligible = burst_lost_stat.size != 0
                && !burst_lost_stat.is_processed()
                && burst_lost_stat.packet_timestamp <= self.last_playout_rtp_timestamp
                && last_assembled_frame_time - burst_lost_stat.packet_arrival_time > min_eligible_frame_age;

            if !is_eligible {
                continue;
            }

            let max_video_packets_lost_per_frame = burst_lost_stat.max_video_packets_lost_per_frame;
            let loss_ratio = f64::from(max_video_packets_lost_per_frame) / f64::from(burst_lost_stat.size);

            if max_loss_frame_loss_ratio <= loss_ratio {
                #[expect(
                    clippy::as_conversions,
                    reason = "`LOSS_HISTOGRAM_SIZE - 1` is 102, which fits into u16"
                )]
                let video_row = burst_lost_stat.size.min((LOSS_HISTOGRAM_SIZE - 1) as u16);
                let video_col = usize::from(max_video_packets_lost_per_frame.min(video_row));
                let video_row = usize::from(video_row);

                self.video_loss_histogram[video_row][video_col] =
                    self.video_loss_histogram[video_row][video_col].saturating_add(1);

                // AVConference copies all fields except `array`.
                max_loss_frame_stats = BurstyLossStatistics {
                    history: [Default::default(); 128],
                    ..*burst_lost_stat
                };

                max_loss_frame_loss_ratio = loss_ratio;
                max_loss_frame_index = Some(i);
            }

            burst_lost_stat.mark_as_processed();
        }

        if let Some(max_loss_frame_index) = max_loss_frame_index {
            debug!(
                max_loss_frame_index,
                frame_sequence_number = max_loss_frame_stats.frame_sequence_number,
                playout_rtp_timestamp = self.last_playout_rtp_timestamp,
                rtp_timestamp = max_loss_frame_stats.packet_timestamp,
                frame_size = max_loss_frame_stats.size,
                video_packets_lost_per_frame = max_loss_frame_stats.max_video_packets_lost_per_frame,
                loss_ratio = max_loss_frame_loss_ratio,
                arrival_time = ?max_loss_frame_stats.packet_arrival_time,
                "FEC Feedback computed"
            );

            self.cached_bursty_loss_statistics = max_loss_frame_stats;
        }
    }

    fn update_max_frame_bursty_loss_statistics(
        &mut self,
        frame_index: usize,
        video_packets_expected: u16,
        video_packet_received: u16,
        frame_sequence_number: u16,
        packet_timestamp: u32,
        frame_last_arrival_time: OffsetDateTime,
    ) {
        let bursty_loss_statistics = &mut self.bursty_loss_statistics[frame_index];

        let mut video_packet_lost = i32::from(video_packets_expected) - i32::from(video_packet_received);
        if video_packet_lost < 0 {
            warn!("Received more video packets than expected");

            video_packet_lost = 0;
        }

        let max_video_packets_lost_per_frame = u16::try_from(video_packet_lost).unwrap_or(u16::MAX);

        *bursty_loss_statistics = BurstyLossStatistics {
            frame_sequence_number: Some(frame_sequence_number),
            packet_timestamp,
            size: video_packets_expected,
            max_video_packets_lost_per_frame,
            loss: 0,
            is_recovered: false,
            packet_arrival_time: frame_last_arrival_time,
            ..*bursty_loss_statistics
        };

        debug!(
            ?frame_sequence_number,
            size = bursty_loss_statistics.size,
            ?max_video_packets_lost_per_frame,
            ?video_packet_lost,
            ?video_packets_expected,
            ?video_packet_received,
            "Update max frame bursty loss statistics"
        );
    }

    fn start_tracking_evicted_frame_stats(&mut self, frame: &mut Frame, packet_local_time: OffsetDateTime) {
        if frame.start_of_tracking_evicted_frames.is_none() {
            self.evicted_frames_tracked_count += 1;
            frame.start_of_tracking_evicted_frames = Some(packet_local_time);

            warn!(at=?packet_local_time, "Starting to track late frame");
        } else {
            warn!(tracking_start=?frame.start_of_tracking_evicted_frames, "Already tracking frame");
        }
    }

    pub fn first_unscheduled_frame_decoding_order_ctx(&self) -> Option<FrameDecodingOrderCtx> {
        for frame in &self.frames_list {
            if frame.is_frame_scheduled {
                continue;
            }

            return Some(FrameDecodingOrderCtx {
                packet_timestamp: frame.packet_timestamp,
                decoding_order: frame.decoding_order,
                is_decoding_order_valid: frame.is_decoding_order_valid,
            });
        }

        None
    }

    pub fn schedule_past_incomplete_frame(
        &mut self,
        timestamp: u32,
        playout_rtp_timestamp: u32,
        is_expect_decoding_order_valid: bool,
        expected_decoding_order: u16,
    ) -> Option<u32> {
        let incomplete_frame = self.incompleted_frames_list.get_first()?;

        let diff_time = (self.last_time_packet_processed - incomplete_frame.frame_last_arrival_time).as_seconds_f32();
        let ntp_time_diff = (f64::from(playout_rtp_timestamp) - f64::from(timestamp)) / self.deferred_assembly_offset;

        if diff_time >= 0.5 && ntp_time_diff >= 0.5 {
            self.is_incomplete_frames_too_old = true;
            let frame_sequence_at_head = incomplete_frame.frame_sequence_number;
            let frame_sequence_at_tail = self
                .incompleted_frames_list
                .get_last()
                .map(|frame| frame.frame_sequence_number)
                .unwrap_or(frame_sequence_at_head);

            debug!(
                ?timestamp,
                ?playout_rtp_timestamp,
                ?frame_sequence_at_head,
                ?frame_sequence_at_tail,
                ?diff_time,
                "Flushing incomplete frames frame buffer"
            );

            self.incompleted_frames_list = IndexList::default();
        } else if self.should_schedule_past_incomplete_frame {
            return self.schedule_past_incomplete_frame_inner_loop(
                playout_rtp_timestamp,
                is_expect_decoding_order_valid,
                expected_decoding_order,
            );
        }

        None
    }

    /// Iterates over the incomplete (evicted) frames list and schedules
    /// the first relevant frame for decoding.
    ///
    /// # Returns
    ///
    /// The timestamp of the scheduled frame, or `None` if no frame could be scheduled.
    fn schedule_past_incomplete_frame_inner_loop(
        &mut self,
        playout_rtp_timestamp: u32,
        is_expect_decoding_order_valid: bool,
        expected_decoding_order: u16,
    ) -> Option<u32> {
        let mut frame_index = self.incompleted_frames_list.first_index();

        // Borrow checker workaround: take the list so that `&mut Frame` and `&mut self`
        // can be held simultaneously when calling `schedule_single_frame`.
        let mut incompleted_frames_list = core::mem::take(&mut self.incompleted_frames_list);

        while incompleted_frames_list.get(frame_index).is_some() {
            // Remove stale frames (those trailing behind the last assembled position)
            // and advance to the first still-relevant frame.
            // `None` is returned only when the list is exhausted (all frames were removed), so
            // `self.incompleted_frames_list` does not need to be assigned back in that case.
            frame_index = self.remove_stale_incomplete_frames(frame_index, &mut incompleted_frames_list)?;

            let frame = incompleted_frames_list
                .get_mut(frame_index)
                .expect("frame_index is valid after stale removal");

            // AVConference unconditionally reads the sequence number from the first parity packet,
            // assuming it always exists. We guard against an empty list. If `sequence_number()`
            // returns `None`, we break the loop and return `None`.
            let expected_seq = Some(self.last_assembled_sequence_number.wrapping_add(1));
            if frame.sequence_number() != expected_seq {
                break;
            }

            let frame_sequence_number = frame.frame_sequence_number;
            let prev_frame_sequence_number = frame.prev_frame_sequence_number;

            let scheduling_result = if !frame.is_frame_scheduled {
                self.schedule_single_frame(
                    frame,
                    playout_rtp_timestamp,
                    is_expect_decoding_order_valid,
                    expected_decoding_order,
                )
            } else {
                None
            };

            if let Some(timestamp) = scheduling_result {
                debug!(
                    late_frames_scheduled_count = self.late_frames_scheduled_count,
                    ?playout_rtp_timestamp,
                    ?frame_sequence_number,
                    ?prev_frame_sequence_number,
                    "Late frame scheduled"
                );
                self.late_frames_scheduled_count += 1;
                self.prev_seq_number = self.last_assembled_sequence_number;
                self.incompleted_frames_list = incompleted_frames_list;
                return Some(timestamp);
            }

            frame_index = incompleted_frames_list.next_index(frame_index);
        }

        self.incompleted_frames_list = incompleted_frames_list;

        None
    }

    /// Walks the incomplete frames list forward from `frame_index`, discarding
    /// every frame whose sequence number has already been surpassed by the last
    /// successfully assembled frame.
    ///
    /// # Returns
    ///
    /// The index of the first relevant frame, or `None` when the incomplete frames list
    /// becomes exhausted.
    fn remove_stale_incomplete_frames(
        &mut self,
        mut frame_index: ListIndex,
        incompleted_frames_list: &mut IndexList<Frame>,
    ) -> Option<ListIndex> {
        loop {
            let frame = incompleted_frames_list.get(frame_index)?;

            let (seq, last_assembled) = if frame.is_frame_sequence_number_valid {
                (
                    Some(frame.frame_sequence_number),
                    self.last_assembled_frame_sequence_number,
                )
            } else {
                // AVConference unconditionally reads the sequence number from the first parity
                // packet, assuming it always exists. We guard against an empty parity list by
                // returning `None` for `seq`. Such frames are discarded below.
                let seq = frame.sequence_number();
                if seq.is_none() {
                    warn!("Frame has an empty parity packet list; treating it as stale");
                }
                (seq, self.last_assembled_sequence_number)
            };

            if let Some(seq) = seq {
                // A wrapping subtraction result below `SEQUENCE_ID_WRAP_AROUND_THRESHOLD` (0x8000)
                // means `seq` is ahead of (or equal to) `last_assembled`, so the frame is relevant.
                if seq.wrapping_sub(last_assembled) < SEQUENCE_ID_WRAP_AROUND_THRESHOLD {
                    return Some(frame_index);
                }
            }

            // Frame is stale or has no valid sequence number - discard it and move to the next one.
            let next_index = incompleted_frames_list.next_index(frame_index);
            incompleted_frames_list.remove(frame_index);
            frame_index = next_index;
        }
    }

    /// Schedules a frame for future decoding.
    ///
    /// Returns the frame timestamp if the frame is scheduled, otherwise returns `None`.
    pub fn schedule_future_frame(
        &mut self,
        timestamp: u32,
        playout_rtp_timestamp: u32,
        is_expect_decoding_order_valid: bool,
        expected_decoding_order: u16,
        last_packet_arrival_time: OffsetDateTime,
    ) -> Option<u32> {
        // Borrow checker workaround to modify self and frames_list at the same time.
        let mut frames_list = core::mem::take(&mut self.frames_list);

        let out = self.schedule_future_frame_impl(
            timestamp,
            playout_rtp_timestamp,
            is_expect_decoding_order_valid,
            expected_decoding_order,
            last_packet_arrival_time,
            &mut frames_list,
        );

        self.frames_list = frames_list;
        out
    }

    fn schedule_future_frame_impl(
        &mut self,
        timestamp: u32,
        playout_rtp_timestamp: u32,
        is_expect_decoding_order_valid: bool,
        expected_decoding_order: u16,
        last_packet_arrival_time: OffsetDateTime,
        frames_list: &mut IndexList<Frame>,
    ) -> Option<u32> {
        self.last_playout_rtp_timestamp = playout_rtp_timestamp;

        let mut current_frame_index = frames_list.first_index();
        while let Some(frame) = frames_list.get_mut(current_frame_index) {
            frame.is_evicted = false;
            let packet_timestamp = frame.packet_timestamp;

            // Check if the frame timestamp matches the target OR is ahead of it (using
            // wrapping arithmetic). When the frame is at or beyond the target, we stop
            // iterating — only scheduling the exact match if it hasn't been scheduled yet.
            if timestamp == packet_timestamp
                || timestamp.wrapping_sub(packet_timestamp) >= TIMESTAMP_WRAP_AROUND_THRESHOLD
            {
                if timestamp == packet_timestamp && !frame.is_frame_scheduled {
                    return self.schedule_single_frame(
                        frame,
                        playout_rtp_timestamp,
                        is_expect_decoding_order_valid,
                        expected_decoding_order,
                    );
                }
                // Frame is already scheduled or is ahead of target — stop iterating.
                break;
            }

            if !frame.is_frame_scheduled {
                let status = self.schedule_single_frame(
                    frame,
                    playout_rtp_timestamp,
                    is_expect_decoding_order_valid,
                    expected_decoding_order,
                );

                if status.is_some() {
                    return status;
                }

                let ntp_time_diff = playout_rtp_timestamp.wrapping_sub(frame.packet_timestamp);
                if playout_rtp_timestamp != 0 && ntp_time_diff >= TIMESTAMP_WRAP_AROUND_THRESHOLD {
                    debug!(?playout_rtp_timestamp,
                            frame_timestamp=?frame.packet_timestamp,
                            frame_sequence_number=?frame.frame_sequence_number,
                            previous_frame_sequence_number=?frame.prev_frame_sequence_number,
                            ?ntp_time_diff,
                    "Frame timestamp wrap-around detected during future frame scheduling");
                    break;
                }

                if !self.is_frame_decoding_order_valid(frame, is_expect_decoding_order_valid, expected_decoding_order) {
                    break;
                }

                frame.is_frame_scheduled = true;
                self.start_tracking_evicted_frame_stats(frame, last_packet_arrival_time);

                let missed_playout_delta = (f64::from(playout_rtp_timestamp) - f64::from(frame.packet_timestamp))
                    / self.deferred_assembly_offset;

                if missed_playout_delta <= 0.5 {
                    let seq = frame.sequence_number();
                    let frame_timestamp = frame.packet_timestamp;
                    debug!(
                        ?seq,
                        ?frame_timestamp,
                        decoding_order = ?frame.decoding_order,
                        is_decoding_order_valid = frame.is_decoding_order_valid,
                        frame_sequence_number = ?frame.frame_sequence_number,
                        previous_frame_sequence_number = ?frame.prev_frame_sequence_number,
                        "Scheduling incomplete frame"
                    );

                    return Some(frame_timestamp);
                } else {
                    debug!(?playout_rtp_timestamp,frame_timestamp=?frame.packet_timestamp,
                            ?missed_playout_delta, "Discarding incomplete frame that is too old");
                    let next_index = frames_list.next_index(current_frame_index);
                    frames_list.remove(current_frame_index);
                    current_frame_index = next_index;
                    continue;
                }
            }

            current_frame_index = frames_list.next_index(current_frame_index);
        }

        None
    }

    /// Schedules a single frame if it's complete and in the correct decoding order.
    ///
    /// Returns the frame timestamp if the frame is scheduled, otherwise returns `None`.
    pub(crate) fn schedule_single_frame(
        &mut self,
        frame: &mut Frame,
        playout_rtp_timestamp: u32,
        is_expect_decoding_order_valid: bool,
        expected_decoding_order: u16,
    ) -> Option<u32> {
        let seq = frame.sequence_number().expect("sequence number must be present");
        let expected_seq = self.prev_seq_number.wrapping_add(1);
        let frame_timestamp = frame.packet_timestamp;
        if frame.is_frame_scheduled {
            warn!(?expected_seq,
                ?seq,
                ?frame_timestamp,
                frame_sequence_number=?frame.frame_sequence_number,
                ?playout_rtp_timestamp,
                "Frame already scheduled!");

            return None;
        }

        if seq != expected_seq && seq.wrapping_sub(expected_seq) < SEQUENCE_ID_WRAP_AROUND_THRESHOLD - 1 {
            warn!(
                ?expected_seq,
                ?seq,
                ?frame_timestamp,
                ?playout_rtp_timestamp,
                "Frame sequence number is not in order for scheduling"
            );
            return None;
        }

        if !self.is_frame_decoding_order_valid(frame, is_expect_decoding_order_valid, expected_decoding_order) {
            return None;
        }

        if frame.is_frame_complete(None) {
            debug!(
                ?seq,
                ?frame_timestamp,
                ?playout_rtp_timestamp,
                "Scheduling regular frame"
            );
            frame.is_frame_scheduled = true;
            Some(frame_timestamp)
        } else {
            trace!(?seq, ?frame_timestamp, ?playout_rtp_timestamp, "Frame is not yet ready");
            None
        }
    }

    fn is_frame_decoding_order_valid(
        &self,
        frame: &Frame,
        is_expect_decoding_order_valid: bool,
        expected_decoding_order: u16,
    ) -> bool {
        if self.is_decoding_order_present && frame.is_decoding_order_valid && is_expect_decoding_order_valid {
            let decoding_order_diff = frame.decoding_order.wrapping_sub(expected_decoding_order);
            if decoding_order_diff != 0 && decoding_order_diff < DECODING_ORDER_WRAP_AROUND_THRESHOLD {
                warn!(frame_decoding_order=?frame.decoding_order, ?expected_decoding_order,
                    "Frame decoding order is not valid for scheduling");
                return false;
            }
        }

        true
    }

    pub fn get_next_frame(&mut self, scheduled_frame_timestamp: u32, out: &mut GetNextFrameResult) -> bool {
        let (frame_list_candidate, is_primary_frame_list) =
            match (self.frames_list.is_empty(), self.incompleted_frames_list.is_empty()) {
                (false, _) => (&mut self.frames_list, true),
                (true, false) => (&mut self.incompleted_frames_list, false),
                _ => {
                    // Don't try to assemble anything if there are no frames.
                    return false;
                }
            };

        let Some(frame) = frame_list_candidate.get_first() else {
            return false;
        };

        // NOTE: `frame_index` and `video_packets_expected` always come from the first frame
        // of whichever non-empty list was selected above.
        let frame_index = usize::from(frame.frame_sequence_number & BURSTY_STATISTICS_MASK);
        let video_packets_expected = frame.video_packets_expected;

        // NOTE: `media_count`, `frame_sequence_number`, `packet_timestamp`, and `frame_last_arrival_time`
        // are picked from the frame which will be processed in `get_next_frame_impl`.
        // In case if a frame is picked from `self.incomplete_frame_list`, because `frame_list_candidate`
        // contains too new frames, these fields will be updated later in the code after picking a
        // frame from `self.incomplete_frame_list`.
        let mut media_count = frame.media_count;
        let mut frame_sequence_number = frame.frame_sequence_number;
        let mut packet_timestamp = frame.packet_timestamp;
        let mut frame_last_arrival_time = frame.frame_last_arrival_time;

        let time_now = self.clock.now_utc();

        let timestamp_diff = scheduled_frame_timestamp.wrapping_sub(frame.packet_timestamp);
        let succeed = if timestamp_diff < TIMESTAMP_WRAP_AROUND_THRESHOLD {
            let mut frame_list = core::mem::take(frame_list_candidate);
            let succeed = self.get_next_frame_impl(
                scheduled_frame_timestamp,
                &mut frame_list,
                is_primary_frame_list,
                out,
                time_now,
            );

            if is_primary_frame_list {
                self.frames_list = frame_list;
            } else {
                self.incompleted_frames_list = frame_list;
            }

            succeed
        } else {
            // If primary frame list frames are too new for `scheduled_frame_timestamp`,
            // try to pick `self.incompleted_frames_list` as primary one,
            // if it has frames that are not too new for `scheduled_frame_timestamp`.
            let timestamp_diff = {
                self.incompleted_frames_list
                    .get_first()
                    .map(|head| scheduled_frame_timestamp.wrapping_sub(head.packet_timestamp))
            };
            if let Some(timestamp_diff) = timestamp_diff
                && timestamp_diff < TIMESTAMP_WRAP_AROUND_THRESHOLD
            {
                let mut frame_list = core::mem::take(&mut self.incompleted_frames_list);
                if let Some(frame) = frame_list.get_first() {
                    media_count = frame.media_count;
                    frame_sequence_number = frame.frame_sequence_number;
                    packet_timestamp = frame.packet_timestamp;
                    frame_last_arrival_time = frame.frame_last_arrival_time;
                }

                let succeed =
                    self.get_next_frame_impl(scheduled_frame_timestamp, &mut frame_list, false, out, time_now);

                self.incompleted_frames_list = frame_list;

                succeed
            } else {
                // NOTE: AVConference still process with max bursty loss statistic update
                // even if we didn't try to assemble a frame.
                false
            }
        };

        self.update_max_frame_bursty_loss_statistics(
            frame_index,
            video_packets_expected,
            media_count,
            frame_sequence_number,
            packet_timestamp,
            frame_last_arrival_time,
        );
        let bursty_loss_statistics = &mut self.bursty_loss_statistics[frame_index];
        let mut max_loss = bursty_loss_statistics.loss;

        for history in &mut bursty_loss_statistics.history {
            if history.max_burst_loss_count != 8 && history.max_burst_loss_count >= max_loss {
                bursty_loss_statistics.group_size = history.group_size;
                bursty_loss_statistics.loss = history.max_burst_loss_count;
                bursty_loss_statistics.max_burst_end_marker = history.max_burst_end_marker;

                max_loss = history.max_burst_loss_count;
            }
        }
        self.cached_bursty_loss_statistics.history = bursty_loss_statistics.history;

        self.process_frame_stats(time_now);
        if self.should_schedule_past_incomplete_frame {
            out.assembling_past_incomplete_frame = true;
            if (time_now - self.last_assembled_incomplete_frame_time) > self.min_frame_age_for_loss_stats {
                out.picture_loss = self.has_received_intra_frame.is_some() && self.seen_intra_frame;
                out.refresh_reason = self.last_frame_assembly_error;
                self.last_assembled_incomplete_frame_time = time_now;
            }
        } else {
            self.last_assembled_incomplete_frame_time = OffsetDateTime::UNIX_EPOCH;
        }

        succeed
    }

    fn get_next_frame_impl(
        &mut self,
        scheduled_frame_timestamp: u32,
        frame_list: &mut IndexList<Frame>,
        is_primary_frame_list: bool,
        out: &mut GetNextFrameResult,
        time_now: OffsetDateTime,
    ) -> bool {
        let Some(frame) = frame_list.get_mut_first() else {
            return false;
        };

        let mut succeed = false;

        match self.assemble_frame(frame) {
            Some(mut sample_buffer) => {
                sample_buffer.payload_type = frame.payload_type;
                sample_buffer.timestamp = frame.packet_timestamp;
                sample_buffer.has_received_intra_frame = self.has_received_intra_frame;
                sample_buffer.frame_decoding_order = frame.decoding_order;
                sample_buffer.is_frame_decoding_order_valid = frame.is_decoding_order_valid;
                sample_buffer.frame_sequence_number = frame.frame_sequence_number;
                sample_buffer.is_frame_sequence_number_valid = frame.is_frame_sequence_number_valid;
                sample_buffer.is_out_of_order_packet = frame.is_out_of_order;
                sample_buffer.is_first_frame = frame.is_first_frame;
                sample_buffer.frame_last_arrival_time = frame.frame_last_arrival_time;

                if frame.is_intra_frame || frame.is_ltrp_frame {
                    sample_buffer.is_refresh_frame = true;

                    self.pixel_count_threshold_for_dynamic_video_jitter_buffer_mode =
                        self.frame_width * self.frame_height;
                }

                if frame.ltr_bits & 1 != 0 && !self.should_schedule_past_incomplete_frame {
                    out.reference_frame_for_ltrp = Some(if self.is_decoding_order_present {
                        ReferenceFrameForLtrp::DecodingOrder(frame.decoding_order)
                    } else {
                        ReferenceFrameForLtrp::Timestamp(frame.packet_timestamp)
                    });
                }

                out.camera_status = frame.camera_status;

                if matches!(self.has_received_intra_frame, Some(HasReceivedIntraFrame::Sps { .. })) {
                    self.has_received_intra_frame = Some(HasReceivedIntraFrame::ImgDesc);
                }

                out.sample_buffer = Some(sample_buffer);

                succeed = true;
            }
            None => {
                error!(frame_timestamp=frame.packet_timestamp,
                        for_timestamp=?scheduled_frame_timestamp,
                        seq=?frame.sequence_number(),
                         frame_sequence_number=?frame.frame_sequence_number,
                         is_frame_sequence_number_valid=?frame.is_frame_sequence_number_valid,
                        "Frame assembly failed");
            }
        }

        if !frame.is_evicted || !self.should_schedule_past_incomplete_frame {
            self.last_assembled_not_evicted_frame_timestamp = frame.packet_timestamp;
        }
        self.last_assembled_frame_time = time_now;

        if self.assembled_incomplete_frame {
            debug!(timestamp=?frame.packet_timestamp,
                    frame_sequence_number=?frame.frame_sequence_number,
                    "Assembled incomplete frame. Merging buffers!");
            frame_list.remove_first();

            // NOTE: `frame_list` must be `self.incompleted_frames_list` at this point.
            // `assembled_incomplete_frame` set in case, we assembled a frame with `is_evicted`
            // set to true, which can only be in case of a frame from `self.incompleted_frames_list`.
            debug_assert!(!is_primary_frame_list);
            let incomplete_frames_count = self.incompleted_frames_list.len();
            let frames_count = frame_list.len();
            for (merge_idx, frame) in frame_list.drain_iter().enumerate() {
                if let Err(err) = add_frame_to_buffer_in_order(&mut self.frames_list, frame) {
                    error!(
                        ?err,
                        ?merge_idx,
                        ?frames_count,
                        ?incomplete_frames_count,
                        "Failed to add an incomplete frame to primary list"
                    );
                }
            }

            self.assembled_incomplete_frame = false;
        } else if out.sample_buffer.is_some()
            || !self.should_schedule_past_incomplete_frame
            || self.is_incomplete_frames_too_old
        {
            if is_primary_frame_list {
                frame_list.remove_first();
            }
        } else {
            frame.is_recovered = false;
            frame.is_frame_scheduled = false;
            if !frame.is_evicted {
                debug!(frame_sequence_number=?frame.frame_sequence_number, "Moving evicted frame to incomplete buffer");

                frame.is_evicted = true;

                let Some(frame) = frame_list.remove_first() else {
                    unreachable!("First frame must be present, because we access it at the beginning of this function");
                };
                if let Err(err) = add_frame_to_buffer_in_order(&mut self.incompleted_frames_list, frame) {
                    error!(
                        ?err,
                        incomplete_frames_count = ?self.incompleted_frames_list.len(),
                        "Failed to move an evicted frame to incomplete frame list"
                    );
                }
            }
        }

        succeed
    }

    pub fn assemble_frame(&mut self, frame: &mut Frame) -> Option<VideoReceiverSampleBuffer> {
        let (sample_buffer, bad_frame_reason) = match self.assemble_frame_impl(frame) {
            Ok(sample_buffer) => (Some(sample_buffer), None),
            Err(reason) => {
                let missing_media_packets_count = frame.video_packets_expected.saturating_sub(frame.media_count);
                error!(video_packets_expected=?frame.video_packets_expected,
                        media_count=?frame.media_count,
                        ?missing_media_packets_count,
                        ?reason,
                        "Failed to parse reconstructed packet");

                frame.log_missing_sequence_numbers();

                (None, Some(reason))
            }
        };

        if sample_buffer.is_some() {
            self.last_assembled_frame_sequence_number = frame.frame_sequence_number;
        } else {
            self.should_schedule_past_incomplete_frame = true;
            self.last_frame_assembly_error = bad_frame_reason;
            debug!(seq=?frame.sequence_number(), reason=?bad_frame_reason, "Needs refresh bad frame");

            self.bad_frames_count += 1;
        }

        self.frame_assemble_attempts += 1;
        if bad_frame_reason.is_some() {
            self.failed_frame_assemble_count += 1;
        } else {
            self.successful_frame_assemble_count += 1;
            self.successful_frame_assemble_count2 += 1;
        }

        sample_buffer
    }

    fn assemble_frame_impl(&mut self, frame: &mut Frame) -> Result<VideoReceiverSampleBuffer, KeyFrameRequestReason> {
        if frame.parity_list.is_empty() {
            let missing_media_packets_count = frame.video_packets_expected.saturating_sub(frame.media_count);
            error!(
                video_packets_expected=?frame.video_packets_expected,
                media_count=?frame.media_count,
                ?missing_media_packets_count, "Frame assembly failed because of no end of frame",
            );

            return Err(KeyFrameRequestReason::FrameDidNotEndWithEndOfFramePacket);
        }

        // Borrow checker workaround to modify frame and parity_list at the same time.
        let mut parity_list = core::mem::take(&mut frame.parity_list);
        let (frame_payload, this_frame_experienced_packet_loss) =
            self.assemble_frame_process_parity_packets(frame, &mut parity_list)?;
        frame.parity_list = parity_list;

        if !frame.is_frame_complete(None) {
            let missing_media_packets_count = frame.video_packets_expected.saturating_sub(frame.media_count);
            error!(video_packets_expected=?frame.video_packets_expected,
                        media_count=?frame.media_count,
                        ?missing_media_packets_count,
                        "Frame assembly failed because of lost packets");
            return Err(KeyFrameRequestReason::LossInMiddleOfFrame);
        }

        let (sample_buffer, received_intra_frame) =
            self.parse_complete_packet(frame, frame_payload, this_frame_experienced_packet_loss)?;

        self.confirm_frame_assembled_and_calculate_stats(frame, received_intra_frame);

        if self.is_decoding_order_present
            && frame.is_frame_sequence_number_valid
            && self.last_assembled_frame_sequence_number != 0
        {
            // NOTE: RTP sequence numbers are known to be able to overflow, so this logic is sound.
            let gap_frame_sequence_number = frame
                .frame_sequence_number
                .wrapping_sub(self.last_assembled_frame_sequence_number);
            if gap_frame_sequence_number >= 2 && !frame.is_intra_frame && !frame.is_ltrp_frame {
                debug!(timestamp=?frame.packet_timestamp, is_ltrp_frame=?frame.is_ltrp_frame,
                                is_intra_frame=?frame.is_intra_frame, frame_sequence_number=?frame.frame_sequence_number,
                                last_assembled_frame_sequence_number=?self.last_assembled_frame_sequence_number,
                                ?gap_frame_sequence_number,
                                "Assembled after gap in frame sequence number without refresh frame");
            }
        }

        if (frame.is_intra_frame || frame.is_ltrp_frame) && self.is_incomplete_frames_too_old {
            self.is_incomplete_frames_too_old = false;

            debug!(is_intra_frame=?frame.is_intra_frame,
                            is_ltrp_frame=?frame.is_ltrp_frame,
                            frame_sequence_number=?frame.frame_sequence_number,
                            "Refresh frame has arrived and we can resume enqueueing late frames");
        }

        Ok(sample_buffer)
    }

    fn assemble_frame_process_parity_packets(
        &mut self,
        frame: &mut Frame,
        parity_list: &mut IndexList<ParityPacket>,
    ) -> Result<(Vec<Vec<u8>>, bool), KeyFrameRequestReason> {
        let parity_count = parity_list.len();
        let mut frame_payload: Vec<Vec<u8>> = Vec::with_capacity(parity_count);
        // Pre-allocate all chunk slots so `rtp_process_hevc_packet` writes directly into
        // the final destination, avoiding an intermediate buffer and extra move.
        frame_payload.resize_with(parity_count, Vec::new);

        let mut buffer_not_initialized_yet = true;
        let mut frame_end_with_end_of_frame = false;

        let mut gob_finalizer = GobFinalizer::default();

        let mut this_frame_experienced_packet_loss = false;
        let mut is_first_parity_packet = true;
        for (i, parity_packet) in parity_list.iter_mut().enumerate() {
            if parity_packet.rtp_payload.is_empty() {
                return Err(KeyFrameRequestReason::BadBuffer);
            }

            frame_payload[i].reserve(parity_packet.rtp_payload.len());
            let ProcessedHevcPacketOutcome {
                decoding_order,
                is_start,
                is_end,
            } = rtp_process_hevc_packet(
                &mut ReadCursor::new(&parity_packet.rtp_payload),
                self.is_decoding_order_present,
                &mut frame_payload[i],
            )
            .inspect_err(|err| error!(?err, "Failed to process HEVC payload"))
            .map_err(|_|
                    // AVConference propagates `RTPProcessH264PacketFailed` error code even if
                    // HEVC payload processing failed.
                    KeyFrameRequestReason::RTPProcessPacketFailed)?;

            parity_packet.is_start = is_start;
            parity_packet.is_end = is_end;

            if let Some(decoding_order) = decoding_order
                && self.is_decoding_order_present
            {
                frame.update_decoding_order(decoding_order);
            }

            if is_first_parity_packet && !parity_packet.is_start {
                // AVConference store an error in case, but the error is not populated,
                // and execution just continues.
                // We have a warning instead.
                warn!("Parity frames start not from the first parity packet");
            }
            is_first_parity_packet = false;

            // Basically doing parity_packet.sequence_number + ~self.prev_seq_number,
            // which is equal to parity_packet.sequence_number - self.prev_seq_number - 1, but with wrap around support.
            let missed_sequence_numbers_count = parity_packet.sequence_number.wrapping_add(self.prev_seq_number.not());
            #[expect(clippy::as_conversions, reason = "doing as cast on purpose")]
            if missed_sequence_numbers_count as i16 > 1 {
                debug!(packet_seq=?parity_packet.sequence_number,
                        last_seq=self.prev_seq_number, ?missed_sequence_numbers_count);

                if buffer_not_initialized_yet {
                    this_frame_experienced_packet_loss = true;
                } else {
                    let missing_media_packets_count = frame.video_packets_expected.saturating_sub(frame.media_count);
                    error!(?missing_media_packets_count,
                        video_packets_expected=?frame.video_packets_expected,
                        media_count=?frame.media_count,
                        "Error while detecting missing packets");
                    return Err(KeyFrameRequestReason::LossInMiddleOfFrame);
                }
            }

            let sequence_number_diff = parity_packet.sequence_number.wrapping_sub(self.prev_seq_number);
            if sequence_number_diff != 0 && sequence_number_diff < SEQUENCE_ID_WRAP_AROUND_THRESHOLD {
                self.prev_seq_number = parity_packet.sequence_number;
            }

            // We're about to start append new NALU data.
            // We need to update the length of previous NALU.
            if gob_finalizer.payload_offset.is_some() && parity_packet.is_start {
                gob_finalizer.finalize_length_adjustment(frame_payload.as_mut_slice())?;
            }

            if parity_packet.is_start && !parity_packet.is_end {
                // We're about to start new NALU insertion. We need to remember where it starts
                // to be able to update AVCC framing at right position.
                gob_finalizer.payload_offset = Some(i);
                gob_finalizer.fake_padded_bytes_count = 0;
                gob_finalizer.total_accumulated = frame_payload[i].len();

                gob_finalizer.check_fake_avcc_marker(&frame_payload[i])?;
            } else if gob_finalizer.payload_offset.is_some() {
                gob_finalizer.total_accumulated += frame_payload[i].len();
            }

            buffer_not_initialized_yet = false;
            frame_end_with_end_of_frame = parity_packet.end_of_frame;
        }

        gob_finalizer.finalize_length_adjustment(frame_payload.as_mut_slice())?;

        if !frame_end_with_end_of_frame {
            let missing_media_packets_count = frame.video_packets_expected.saturating_sub(frame.media_count);
            error!(video_packets_expected=?frame.video_packets_expected,
                        media_count=?frame.media_count,
                        ?missing_media_packets_count,
                        "Frame assembly failed because of no end of frame");
            return Err(KeyFrameRequestReason::FrameDidNotEndWithEndOfFramePacket);
        }

        Ok((frame_payload, this_frame_experienced_packet_loss))
    }

    fn parse_complete_packet(
        &mut self,
        frame: &mut Frame,
        frame_payload: Vec<Vec<u8>>,
        this_frame_experienced_packet_loss: bool,
    ) -> Result<(VideoReceiverSampleBuffer, bool), KeyFrameRequestReason> {
        let mut metadata_out = ReadFrameSliceMetadata::Resolution { width: 0, height: 0 };

        let mut offset = 0;
        let mut received_intra_frame = true;

        let mut slices_cache = [0; MAX_SLICES];
        let mut i_slices = 0usize;
        let mut total_accumulated_slice_bytes = 0;
        let mut offset_to_first_slice = None;

        let mut img_desc = PayloadRange::default();
        let mut vps = PayloadRange::default();
        let mut pps = PayloadRange::default();
        let mut sps = PayloadRange::default();

        let frame_payload_length = frame_payload.iter().map(|chunk| chunk.len()).sum();

        if !frame_payload.is_empty() {
            loop {
                let Some(nalu_avcc_framing) = get_data(&frame_payload, offset, 4) else {
                    return Err(KeyFrameRequestReason::BadSliceSize);
                };

                let Some((avcc_framing, leftover)) = nalu_avcc_framing.split_first_chunk::<AVCC_LENGTH_PREFIX_SIZE>()
                else {
                    return Err(KeyFrameRequestReason::BadSliceSize);
                };

                debug_assert!(leftover.is_empty());

                let Ok(nalu_size) = usize::try_from(u32::from_be_bytes(*avcc_framing)) else {
                    return Err(KeyFrameRequestReason::AVCCFramingTooBig);
                };

                if nalu_size > 0x7FFFFFFB {
                    error!(i=?offset, frame_buffer_length=?frame_payload.len(), "Bad slice");
                    return Err(KeyFrameRequestReason::BadSliceSize);
                }

                let overall_nalu_size = nalu_size + AVCC_LENGTH_PREFIX_SIZE;
                let next_nalu_offset = overall_nalu_size + offset;

                if next_nalu_offset > frame_payload_length {
                    error!(jump=?overall_nalu_size, i=?offset, ?frame_payload_length, "Bad slice");
                    return Err(KeyFrameRequestReason::BadSliceSize);
                }

                // AVConference explicitly fetches not more than 400 bytes for `read_frame_slice`.
                let payload_len = nalu_size.min(400);
                let target_offset = offset + AVCC_LENGTH_PREFIX_SIZE;
                let Some(nalu) = get_data(&frame_payload, target_offset, payload_len) else {
                    error!(
                        frame_payload_chunks_count = ?frame_payload.len(),
                        ?frame_payload_length,
                        offset=?target_offset,
                        ?payload_len,
                        "Failed to extract payload from frame_payload buffer");
                    return Err(KeyFrameRequestReason::BadSliceSize);
                };

                let frame_type = read_frame_slice(frame.payload_type, nalu.as_ref(), Some(&mut metadata_out));
                match frame_type {
                    FrameType::Error | FrameType::Fu | FrameType::Sei => {}
                    FrameType::Slice => {
                        let (slice_type, segment_address) = match metadata_out {
                            ReadFrameSliceMetadata::SliceInfo {
                                slice_type,
                                segment_address,
                            } => (slice_type, segment_address),
                            other => {
                                error!(
                                    "Expected slice info metadata after reading HEVC frame slice, but got {other:?}"
                                );
                                (SliceType::B, 0xAAAA)
                            }
                        };

                        if offset == 0 && segment_address != 0 {
                            return Err(KeyFrameRequestReason::NonZeroMacroblockOnFirstSlice);
                        }

                        if i_slices >= MAX_SLICES {
                            error!("Bad frame - {i_slices}: i_slices >= MAX_SLICES");
                            return Err(KeyFrameRequestReason::TooManySlices);
                        }

                        total_accumulated_slice_bytes += overall_nalu_size;
                        offset_to_first_slice = offset_to_first_slice
                            .map(|offset_to_first_slice: usize| offset_to_first_slice.min(offset))
                            .or(Some(offset));
                        received_intra_frame &= slice_type == SliceType::I;
                        slices_cache[i_slices] = segment_address;
                        i_slices += 1;
                    }
                    FrameType::ImgDesc => {
                        let (width, height) = match metadata_out {
                            ReadFrameSliceMetadata::Resolution { width, height } => (width, height),
                            other => {
                                error!("Expected resolution info metadata after reading IMGDESC, but got {other:?}");
                                (0xAAAA, 0xAAAA)
                            }
                        };

                        self.frame_width = width;
                        self.frame_height = height;
                        self.has_received_intra_frame = Some(HasReceivedIntraFrame::ImgDesc);
                        self.slices_cache_array.clear();

                        img_desc = PayloadRange::new(offset + AVCC_LENGTH_PREFIX_SIZE, nalu_size);

                        debug!(?width, ?height, timestamp=?frame.packet_timestamp,"Received IMGDESC");
                    }
                    FrameType::Sps => {
                        let (width, height) = match metadata_out {
                            ReadFrameSliceMetadata::Resolution { width, height } => (width, height),
                            other => {
                                error!("Expected resolution info metadata after reading SPS, but got {other:?}");
                                (0xAAAA, 0xAAAA)
                            }
                        };

                        self.frame_width = width;
                        self.frame_height = height;
                        self.has_received_intra_frame = Some(HasReceivedIntraFrame::Sps { width, height });
                        self.slices_cache_array.clear();

                        sps = PayloadRange::new(offset + AVCC_LENGTH_PREFIX_SIZE, nalu_size);

                        debug!(?width, ?height, timestamp=?frame.packet_timestamp,"Received SPS");
                    }
                    FrameType::Pps => {
                        pps = PayloadRange::new(offset + AVCC_LENGTH_PREFIX_SIZE, nalu_size);
                    }
                    FrameType::Vps => {
                        // NOTE: VPS data collection is not done as part of "parse complete packet" in AVConference,
                        // but it's easier for us to do it here, than as part of a sample buffer decoding in HEVC decoder,
                        // like AVConference does.
                        vps = PayloadRange::new(offset + AVCC_LENGTH_PREFIX_SIZE, nalu_size);
                    }
                }

                offset += overall_nalu_size;
                if frame_payload_length <= next_nalu_offset {
                    break;
                }
            }
        }

        if self.has_received_intra_frame.is_none() {
            self.should_schedule_past_incomplete_frame = true;
            error!(timestamp=?frame.packet_timestamp,"No IMGDESC received yet");
            return Err(KeyFrameRequestReason::NeedImageDescription);
        }

        let slices_count = i_slices;
        if self.slices_cache_array.is_empty() {
            self.slices_cache_array = slices_cache[..i_slices].to_vec();
        } else {
            if !self.ignore_slice_mismatch && self.slices_cache_array != slices_cache[..i_slices] {
                self.has_received_intra_frame = None;
                self.should_schedule_past_incomplete_frame = true;
                error!(cached_slices_count=?self.slices_cache_array.len(),
                        incoming_frame_slices_count=?i_slices,
                        "Received a frame with no matching slices");
                return Err(KeyFrameRequestReason::SlicesDontMatchWithoutNewImageDescription);
            }
        }

        if frame.ltr_bits & 2 != 0 {
            frame.is_ltrp_frame = true;
            debug!(seq=?frame.sequence_number(),
                timestamp=?frame.packet_timestamp,
                bits=?frame.ltr_bits,
                slices_count=?slices_count,
                "Received a refresh frame");
        }

        if received_intra_frame {
            frame.is_intra_frame = true;
            debug!(seq=?frame.sequence_number(),
                timestamp=?frame.packet_timestamp,
                bits=?frame.ltr_bits,
                slices_count=?slices_count,
                "Received intra frame");
        }

        // NOTE: ARD AVC peers are expected to emit SPS/PPS/IMGDESC NALUs only as a
        // prefix and/or suffix block around the slice NALUs of a frame, never
        // interleaved between slices. We rely on this to treat
        // `[offset_to_first_slice .. +total_accumulated_slice_bytes)` as a
        // contiguous slice-only range below.
        //
        // This is an assumption about peer behavior, not a checked precondition: a
        // malformed or malicious stream that interleaves parameter-set NALUs
        // between slices will cause `slice_data` to contain non-slice bytes. The
        // downstream decoder is responsible for rejecting such payloads.
        let slice_data = if let Some(offset_to_first_slice) = offset_to_first_slice {
            PayloadRange::new(offset_to_first_slice, total_accumulated_slice_bytes)
        } else {
            PayloadRange::default()
        };
        let sample_buffer = VideoReceiverSampleBuffer {
            frame_payload,
            frame_payload_length,
            img_desc,
            vps,
            pps,
            sps,
            slice_data,
            ..Default::default()
        };

        if !self.should_schedule_past_incomplete_frame {
            return if !this_frame_experienced_packet_loss || frame.ltr_bits & 2 != 0 || received_intra_frame {
                Ok((sample_buffer, received_intra_frame))
            } else {
                Err(KeyFrameRequestReason::PrecedingLossButNotRefreshFrame)
            };
        }

        if !frame.is_evicted {
            return if (frame.ltr_bits & 2) != 0 || received_intra_frame {
                debug!("Received a refresh frame");
                self.incompleted_frames_list.clear();
                self.should_schedule_past_incomplete_frame = false;
                self.is_decoder_out_of_sync = false;

                Ok((sample_buffer, received_intra_frame))
            } else {
                Err(KeyFrameRequestReason::NeededRefreshFrameButThisIsNotOne)
            };
        }

        if this_frame_experienced_packet_loss && !(frame.ltr_bits & 2 != 0 || received_intra_frame) {
            debug!(
                timestamp=?frame.packet_timestamp,
                frame_sequence_number=?frame.frame_sequence_number,
                "Late frame was discarded in parse stage");
            return Err(KeyFrameRequestReason::PrecedingLossButNotRefreshFrame);
        }

        let is_refresh_frame = if received_intra_frame || (frame.ltr_bits & 2) != 0 {
            true
        } else {
            if self.is_decoder_out_of_sync {
                return Err(KeyFrameRequestReason::DecoderRequested);
            }

            false
        };

        debug!(timestamp=?frame.packet_timestamp, frame_sequence_number=?frame.frame_sequence_number,?is_refresh_frame, "Successfully assembled previously incomplete late frame",);

        self.should_schedule_past_incomplete_frame = false;
        self.is_decoder_out_of_sync = false;
        self.assembled_incomplete_frame = true;

        Ok((sample_buffer, received_intra_frame))
    }

    fn confirm_frame_assembled_and_calculate_stats(&mut self, frame: &Frame, received_intra_frame: bool) {
        let start_of_tracking_evicted_frames = frame.start_of_tracking_evicted_frames;
        if let Some(start_of_tracking_evicted_frames) = start_of_tracking_evicted_frames {
            let recovery_delay_ms =
                (frame.frame_last_arrival_time - start_of_tracking_evicted_frames).as_seconds_f64() * 1000.0;
            if recovery_delay_ms > 0.0 {
                if let Some(bucket_index) = LATE_FRAME_DELAY_HIST_BUCKET_RANGES
                    .iter()
                    .skip(1) // AVConference explicitly skips the first item.
                    .take(LATE_FRAME_DELAY_HIST_ACTIVE_BUCKETS_COUNT)
                    .enumerate()
                    .find(|(_, threshold)| recovery_delay_ms < f64::from(**threshold))
                    .map(|(bucket_index, _)| bucket_index)
                {
                    self.late_frame_delay_hist[bucket_index] += 1;
                }

                let recovery_delay = Duration::seconds_f64(recovery_delay_ms / 1000.0);
                self.accumulated_recovery_delay += recovery_delay;
                self.max_recovery_delay = self.max_recovery_delay.max(recovery_delay);

                self.evicted_frames_recovered_count += 1;
                self.average_late_packet_delay_for_evicted_frames =
                    self.accumulated_recovery_delay / f64::from(self.evicted_frames_recovered_count);
                if self.evicted_frames_tracked_count > 0 {
                    self.perc_of_evicted_frames_recover =
                        f64::from(self.evicted_frames_recovered_count) / f64::from(self.evicted_frames_tracked_count);
                }
            }
        }

        debug!(frame_timestamp=?frame.packet_timestamp,
            evicted_frames_tracked_count=?self.evicted_frames_tracked_count,
            evicted_frame_recovered_count=?self.evicted_frames_recovered_count,
            perc_of_evicted_frames_recover=?self.perc_of_evicted_frames_recover,
            average_late_packet_delay_for_evicted_frames=?self.average_late_packet_delay_for_evicted_frames,
        );

        if received_intra_frame {
            self.seen_intra_frame = true;
            self.intra_frames_received_count += 1;
        }

        self.last_assembled_sequence_number = self.prev_seq_number;
    }
    pub(crate) fn need_refresh_frame(
        &mut self,
        need_intra_frame: bool,
        need_image_description: bool,
        key_frame_request_reason: KeyFrameRequestReason,
    ) {
        let force_reset = if self.should_schedule_past_incomplete_frame {
            key_frame_request_reason == KeyFrameRequestReason::NoVideoDisplay
        } else {
            true
        };

        if !force_reset
            && key_frame_request_reason.is_decoder_out_of_sync()
            && need_intra_frame
            && !need_image_description
        {
            debug!("Already in need refresh state, no need to clear buffers again.");
            return;
        }

        self.frames_list.clear();
        self.incompleted_frames_list.clear();
        debug!("Cleared all frames");

        self.last_assembled_incomplete_frame_time = OffsetDateTime::UNIX_EPOCH;
        if key_frame_request_reason != KeyFrameRequestReason::DecoderRequestedRefreshFrame {
            self.seen_intra_frame = false;
        }
        self.is_decoder_out_of_sync = key_frame_request_reason.is_decoder_out_of_sync();

        debug!(?need_intra_frame, ?need_image_description, %key_frame_request_reason, ?self.is_decoder_out_of_sync, "Need refresh frame");

        if need_intra_frame {
            self.should_schedule_past_incomplete_frame = true;
            self.last_frame_assembly_error = Some(key_frame_request_reason);
        }

        if need_image_description {
            self.has_received_intra_frame = None;
        }
    }

    pub(crate) fn set_frame_size(&mut self, width: u32, height: u32) {
        debug!(
            new_width = width,
            new_height = height,
            old_width = self.frame_width,
            old_height = self.frame_height,
            "Changing frame size of VideoPacketBuffer",
        );
        self.frame_width = width;
        self.frame_height = height;
    }
}

#[cfg(feature = "internal")]
#[expect(
    clippy::multiple_inherent_impl,
    reason = "it is fine to have separate impl block for internal feature"
)]
impl VideoPacketBuffer {
    #[must_use]
    pub fn with_should_schedule_past_incomplete_frame(mut self, value: bool) -> Self {
        self.should_schedule_past_incomplete_frame = value;
        self
    }

    #[must_use]
    pub fn with_bursty_loss_statistics(
        mut self,
        bursty_loss_statistics: [BurstyLossStatistics; BURSTY_LOSS_STATISTICS_HISTORY_SIZE],
    ) -> Self {
        self.bursty_loss_statistics = bursty_loss_statistics;
        self
    }

    #[must_use]
    pub fn with_last_assembled_timestamp(mut self, timestamp: u32) -> Self {
        self.last_assembled_timestamp = timestamp;
        self
    }

    #[must_use]
    pub fn with_last_assembled_sequence_number(mut self, seq_num: u16) -> Self {
        self.last_assembled_sequence_number = seq_num;
        self
    }

    #[must_use]
    pub fn with_last_assembled_frame_sequence_number(mut self, seq_num: u16) -> Self {
        self.last_assembled_frame_sequence_number = seq_num;
        self
    }

    #[must_use]
    pub fn with_last_playout_rtp_timestamp(mut self, timestamp: u32) -> Self {
        self.last_playout_rtp_timestamp = timestamp;
        self
    }

    #[must_use]
    pub fn with_is_decoding_order_present(mut self, value: bool) -> Self {
        self.is_decoding_order_present = value;
        self
    }

    #[must_use]
    pub fn with_prev_seq_number(mut self, prev_seq_number: u16) -> Self {
        self.prev_seq_number = prev_seq_number;
        self
    }

    #[must_use]
    pub fn with_has_received_intra_frame(mut self, has_received_intra_frame: HasReceivedIntraFrame) -> Self {
        self.has_received_intra_frame = Some(has_received_intra_frame);
        self
    }

    #[must_use]
    pub fn with_slices_cache_array(mut self, slices_cache_array: Vec<u32>) -> Self {
        self.slices_cache_array = slices_cache_array;
        self
    }

    #[must_use]
    pub fn with_is_decoder_out_of_sync(mut self, value: bool) -> Self {
        self.is_decoder_out_of_sync = value;
        self
    }

    #[must_use]
    pub fn with_frame(mut self, frame: Frame) -> Self {
        self.frames_list.insert_last(frame);
        self
    }

    #[must_use]
    pub fn with_incomplete_frame(mut self, frame: Frame) -> Self {
        self.incompleted_frames_list.insert_last(frame);
        self
    }

    #[must_use]
    pub fn with_evicted_frames_tracked_count(mut self, count: u32) -> Self {
        self.evicted_frames_tracked_count = count;
        self
    }

    pub fn frame_list(&self) -> &IndexList<Frame> {
        &self.frames_list
    }

    pub fn incompleted_frames_list(&self) -> &IndexList<Frame> {
        &self.incompleted_frames_list
    }

    pub fn evicted_frames_tracked_count(&self) -> u32 {
        self.evicted_frames_tracked_count
    }

    pub fn evicted_frames_recovered_count(&self) -> u32 {
        self.evicted_frames_recovered_count
    }

    pub fn accumulated_recovery_delay(&self) -> Duration {
        self.accumulated_recovery_delay
    }

    pub fn max_recovery_delay(&self) -> Duration {
        self.max_recovery_delay
    }

    pub fn average_late_packet_delay_for_evicted_frames(&self) -> Duration {
        self.average_late_packet_delay_for_evicted_frames
    }

    pub fn perc_of_evicted_frames_recover(&self) -> f64 {
        self.perc_of_evicted_frames_recover
    }

    pub fn late_frame_delay_hist(&self) -> &[usize] {
        &self.late_frame_delay_hist
    }

    pub fn bursty_loss_statistics(&self) -> &[BurstyLossStatistics; BURSTY_LOSS_STATISTICS_HISTORY_SIZE] {
        &self.bursty_loss_statistics
    }

    pub fn cached_bursty_loss_statistics(&self) -> BurstyLossStatistics {
        self.cached_bursty_loss_statistics
    }

    pub fn video_loss_histogram(&self) -> LossHistogram2D {
        self.video_loss_histogram
    }

    pub fn should_schedule_past_incomplete_frame(&self) -> bool {
        self.should_schedule_past_incomplete_frame
    }

    pub fn last_time_packet_processed(&self) -> OffsetDateTime {
        self.last_time_packet_processed
    }

    pub fn last_frame_assembly_error(&self) -> Option<KeyFrameRequestReason> {
        self.last_frame_assembly_error
    }

    pub fn frame_assemble_attempts(&self) -> usize {
        self.frame_assemble_attempts
    }

    pub fn frame_width(&self) -> u32 {
        self.frame_width
    }

    pub fn frame_height(&self) -> u32 {
        self.frame_height
    }

    pub fn has_received_intra_frame(&self) -> Option<HasReceivedIntraFrame> {
        self.has_received_intra_frame
    }

    pub fn slices_cache_array(&self) -> &[u32] {
        &self.slices_cache_array
    }

    pub fn last_assembled_sequence_number(&self) -> u16 {
        self.last_assembled_sequence_number
    }

    pub fn last_assembled_frame_sequence_number(&self) -> u16 {
        self.last_assembled_frame_sequence_number
    }

    pub fn last_assembled_incomplete_frame_time(&self) -> OffsetDateTime {
        self.last_assembled_incomplete_frame_time
    }

    pub fn last_assembled_not_evicted_frame_timestamp(&self) -> u32 {
        self.last_assembled_not_evicted_frame_timestamp
    }

    pub fn pixel_count_threshold_for_dynamic_video_jitter_buffer_mode(&self) -> u32 {
        self.pixel_count_threshold_for_dynamic_video_jitter_buffer_mode
    }
}

#[cfg(feature = "internal")]
impl Default for VideoPacketBuffer {
    fn default() -> Self {
        Self {
            first_seq_number: 0,
            first_timestamp: 0,
            frames_list: Default::default(),
            last_time_packet_processed: OffsetDateTime::UNIX_EPOCH,
            last_assembled_frame_time: OffsetDateTime::UNIX_EPOCH,
            last_assembled_timestamp: 0,
            last_assembled_not_evicted_frame_timestamp: 0,
            last_assembled_frame_sequence_number: 0,
            last_assembled_sequence_number: 0,
            last_assembled_incomplete_frame_time: OffsetDateTime::UNIX_EPOCH,
            should_schedule_past_incomplete_frame: false,
            last_playout_rtp_timestamp: 0,
            bursty_loss_statistics: [Default::default(); BURSTY_LOSS_STATISTICS_HISTORY_SIZE],
            cached_bursty_loss_statistics: Default::default(),
            is_decoding_order_present: false,
            deferred_assembly_offset: crate::RTP_CLOCK_RATE,
            late_frames_scheduled_count: 0,
            evicted_frames_tracked_count: 0,
            late_frame_delay_hist: [0; LATE_FRAME_DELAY_HIST_ACTIVE_BUCKETS_COUNT],
            accumulated_recovery_delay: Duration::default(),
            max_recovery_delay: Duration::default(),
            evicted_frames_recovered_count: 0,
            average_late_packet_delay_for_evicted_frames: Duration::default(),
            perc_of_evicted_frames_recover: 0.0,
            incompleted_frames_list: Default::default(),
            is_incomplete_frames_too_old: false,
            prev_seq_number: 0,
            clock: Box::new(SystemClock),
            video_loss_histogram: [[0; LOSS_HISTOGRAM_SIZE]; LOSS_HISTOGRAM_SIZE],
            min_frame_age_for_loss_stats: MIN_FRAME_AGE_FOR_LOSS_STATS,
            bad_frames_count: 0,
            frame_width: 0,
            frame_height: 0,
            has_received_intra_frame: None,
            slices_cache_array: vec![],
            ignore_slice_mismatch: false,
            is_decoder_out_of_sync: false,
            last_frame_assembly_error: None,
            frame_assemble_attempts: 0,
            failed_frame_assemble_count: 0,
            successful_frame_assemble_count: 0,
            successful_frame_assemble_count2: 0,
            seen_intra_frame: false,
            intra_frames_received_count: 0,
            assembled_incomplete_frame: false,
            pixel_count_threshold_for_dynamic_video_jitter_buffer_mode: 0,
        }
    }
}

#[derive(Default)]
struct GobFinalizer {
    payload_offset: Option<usize>,
    fake_padded_bytes_count: usize,
    total_accumulated: usize,
}

impl GobFinalizer {
    /// Updates AVCC framing length prefix of `bytes` to correctly indicate the payload length.
    fn finalize_length_adjustment(&mut self, bytes: &mut [Vec<u8>]) -> Result<(), KeyFrameRequestReason> {
        let Some(payload_offset) = self.payload_offset else {
            return Ok(());
        };

        if !bytes.is_empty() && self.total_accumulated >= 4 {
            let Ok(new_avcc_marker) = u32::try_from(self.total_accumulated - 4) else {
                return Err(KeyFrameRequestReason::AVCCFramingTooBig);
            };

            let Some(bytes) = bytes.get_mut(payload_offset) else {
                error!(payloads_count=?bytes.len(),
                    offset=?payload_offset,
                    "Incorrect payload offset inside GobFinalizer");
                return Err(KeyFrameRequestReason::IncorrectPayloadOffsetOfGob);
            };

            let offset = self.fake_padded_bytes_count;
            if bytes.len() < offset + AVCC_LENGTH_PREFIX_SIZE {
                error!(
                    payload_len = bytes.len(),
                    ?offset,
                    "Payload is too short to patch AVCC framing"
                );
                return Err(KeyFrameRequestReason::PayloadTooShortToPatchAVCCFraming);
            }

            if let Some(avcc) = bytes[offset..].first_chunk_mut::<AVCC_LENGTH_PREFIX_SIZE>() {
                *avcc = new_avcc_marker.to_be_bytes()
            }
        }

        self.payload_offset = None;
        self.fake_padded_bytes_count = 0;
        self.total_accumulated = 0;

        Ok(())
    }

    fn check_fake_avcc_marker(&mut self, bytes: &[u8]) -> Result<(), KeyFrameRequestReason> {
        const FAKE_AVCC_FRAMING_MARKER: [u8; 4] = [0xA3, 0xC0, 0xE6, 0x92];

        // Seems like, Apple can inject a special fake AVCC framed NALU at the beginning of the frame,
        // which contains only AVCC framing without actual payload, and real payload starts from the second NALU in the same parity packet.
        // It shouldn't take place in our case, because we have only HEVC traffic,
        // and have `rtp_process_hevc_packet` get executed, which doesn't modify FU NALU this way,
        // but AVConference handles different types of payloads, and it might have it.
        // Let's have it as well in case, we find different types of payload appearing in ARD AVC
        // session.

        let Some((avcc_framing, payload_with_avcc_framed)) = bytes.split_first_chunk::<AVCC_LENGTH_PREFIX_SIZE>()
        else {
            return Ok(());
        };

        if payload_with_avcc_framed.starts_with(&FAKE_AVCC_FRAMING_MARKER) {
            let total_accumulated_tmp = bytes
                .len()
                .checked_sub(self.fake_padded_bytes_count)
                .ok_or(KeyFrameRequestReason::TooBigFakeAVCCFraming)?;

            let avcc_len = u32::from_be_bytes(*avcc_framing);
            let fake_padded_len = avcc_len
                .checked_add(4)
                .ok_or(KeyFrameRequestReason::TooBigFakeAVCCFraming)?
                .try_into()
                .map_err(|_| KeyFrameRequestReason::TooBigFakeAVCCFraming)?;

            // Special handling in case there is only fake header, and no payload.
            (self.fake_padded_bytes_count, self.total_accumulated) = if bytes.len() == fake_padded_len {
                (0, bytes.len())
            } else {
                (fake_padded_len, total_accumulated_tmp)
            }
        }

        Ok(())
    }
}

fn get_data(buffer: &[Vec<u8>], mut offset: usize, size: usize) -> Option<Cow<'_, [u8]>> {
    let mut out = Vec::new();
    let mut copied = 0;

    for sub_buffer in buffer.iter() {
        if sub_buffer.is_empty() {
            continue;
        }

        if offset >= sub_buffer.len() && copied == 0 {
            offset -= sub_buffer.len();
            continue;
        }

        let target = &sub_buffer[offset..];
        if size <= target.len() && copied == 0 {
            return Some(Cow::Borrowed(&target[..size]));
        }

        let to_copy = (size - copied).min(target.len());
        out.extend_from_slice(&target[..to_copy]);
        copied += to_copy;
        offset = 0;

        if copied == size {
            break;
        }
    }

    if copied != size {
        return None;
    }

    Some(Cow::Owned(out))
}
