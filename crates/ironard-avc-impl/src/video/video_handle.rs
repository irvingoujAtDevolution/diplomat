use std::collections::VecDeque;

use anyhow::{Context as _, bail};
use ironard_avc_pdu::{
    DecodingOrder, FragmentationNalu, HevcHeader, HevcNalUnitType, VcMediaControlInfoFaceTimeVideo,
    VideoStreamConfiguration,
};
use ironvnc_core::{Decode as _, ReadCursor, cast_int};
use ironvnc_graphics::Framebuffer;
use ironvnc_session::{EventQueue, SessionEvent, SessionResult};
use time::{Duration, OffsetDateTime};
use tracing::{debug, error, trace, warn};

use crate::clock::{Clock, SystemClock};
use crate::hevc_video_decoder::HevcVideoDecoder;
use crate::hevc_video_decoder::decoded_frame::DecodedFrame;
use crate::hevc_video_decoder::frame_context::FrameContext;
use crate::media_session::{AvcMediaSession, AvcRtpPacket, FullIntraRequestType, RtcpSendControlParameters};
use crate::video::hevc::{ReadFrameSliceMetadata, read_hevc_frame_slice};
use crate::video::jitter::VideoJitterBuffer;
use crate::video::key_frame_request_reason::KeyFrameRequestReason;
use crate::video::sample_buffer::{HasReceivedIntraFrame, ReferenceFrameForLtrp, VideoReceiverSampleBuffer};
use crate::video::video_packet_buffer::{FrameDecodingOrderCtx, GetNextFrameResult, VideoPacketBuffer};
use crate::video::video_player::VideoPlayer;
use crate::video::video_stream::VideoStream;
use crate::{
    DECODING_ORDER_WRAP_AROUND_THRESHOLD, RTP_CLOCK_RATE, SEQUENCE_ID_WRAP_AROUND_THRESHOLD,
    TIMESTAMP_WRAP_AROUND_THRESHOLD,
};

const PAYLOAD_TYPE_HEVC: u32 = 0x64;
const IMG_DESC_PACKET_MIN_SIZE: usize = 92;
/// Magic four-byte prefix that marks the start of an image descriptor (ImgDesc) packet.
///
/// Every serialized image-descriptor payload begins with these bytes, allowing
/// receivers to identify and validate ImgDesc packets before parsing the remainder.
pub const IMG_DESC_MAGIC_START: [u8; 4] = [0xA3, 0xC0, 0xE6, 0x92];

/// Minimum interval between the last RTCP packet transmission (of any type)
/// and the next RTCP Receiver Report.
const RTCP_RECEIVER_REPORT_INTERVAL: Duration = Duration::seconds(5);

/// Stall length after which a full IDR request will be sent instead of a partial-frame FIR.
const VIDEO_STALL_FULL_IDR_THRESHOLD: Duration = Duration::seconds(15);

const NO_VIDEO_DISPLAY_SAFE_TIMEOUT: Duration = Duration::seconds(5);

/// Addend applied once per 32-bit RTP timestamp rollover to keep the wall-clock
/// timeline monotonically increasing. This is 2^32 + 4 = 4_294_967_300.
/// Extracted from AVConference.
const RTP_TIMESTAMP_PERIOD: f64 = 4294967300.0;

/// Handles reception and processing of HEVC video packets in ARD AVC sessions.
///
/// VideoReceiver manages RTP video packet reception, detects out-of-order packets,
/// identifies probing sequences for rate adaptation, and delegates packet buffering
/// to VideoPacketBuffer. It maintains state across packet arrivals including timestamp
/// tracking and probing sequence detection.
pub struct VideoReceiver<T: HevcVideoDecoder> {
    /// Video streams for each tile in the frame.
    ///
    /// In ARD AVC, each tile is treated as a separate RTP source and therefore
    /// requires its own stream to track state and collect statistics independently.
    streams: Vec<VideoStream>,
    /// RTP timestamp of the most recently received packet. Used together with
    /// [`Self::check_out_of_order_frame`] to detect packets arriving with an older timestamp.
    last_received_packet_timestamp: u32,
    /// Whether out-of-order detection is active.
    ///
    /// Set to `true` after the first packet is received, so that the very first
    /// packet is never flagged as out-of-order.
    check_out_of_order_frame: bool,
    /// Running count of packets that arrived with an RTP timestamp strictly older
    /// than the most recently received one (detected via half-range wrapping
    /// comparison: `last.wrapping_sub(incoming) < 0x8000_0000`).
    significant_out_of_order_packet_count: usize,
    /// Local arrival time of the last packet that broke a valid probing sequence.
    ///
    /// Probing sequence detection is suppressed for 2 seconds after an invalid
    /// probe is seen.
    last_received_invalid_probing_sequence: OffsetDateTime,
    /// RTP timestamp of the most recent probing-sequence packet.
    last_probing_sequence_packet_timestamp: u32,
    /// Whether the most recently seen probing-sequence packet was valid.
    is_last_received_probing_sequence_valid: bool,
    /// Whether Decoding Order Numbers (DON) are expected in the stream.
    ///
    /// Set to `true` when the number of tiles per frame is greater than one,
    /// meaning each RTP payload carries decoding-order metadata.
    is_decoding_order_present: bool,
    /// Total number of packets received by this handler.
    packet_received: usize,
    /// Number of refresh (intra) frames observed with sequential decoding orders while
    /// establishing synchronization.
    /// Once this reaches [`tiles_per_frame`](ironard_avc_pdu::TilesPerFrame),
    /// [`Self::is_expected_decoding_order_valid`] becomes `true`. A DON gap restarts
    /// the count at one; decoding-order resets clear it to zero.
    refresh_frame_count: u32,
    /// Whether [`Self::expected_decoding_order`] holds a valid value.
    is_expected_decoding_order_valid: bool,
    /// The next expected Decoding Order Number (DON). Compared against incoming
    /// frames to detect DON gaps that require a decoder refresh.
    expected_decoding_order: u16,

    /// Current playout RTP timestamp, forwarded to [`VideoPacketBuffer`] when
    /// scheduling frames.
    playout_rtp_timestamp: u32,
    /// The RTP timestamp of the first received packet, used as the reference point
    /// for computing [`Self::playout_rtp_timestamp`] based on elapsed real time.
    playout_reference_rtp_timestamp: u32,
    /// The wall-clock time when the first packet was received, used together with
    /// [`Self::playout_reference_rtp_timestamp`] to compute the current playout position.
    playout_reference_time: Option<OffsetDateTime>,

    configuration: VideoStreamConfiguration,

    /// Width of a single tile in pixels.
    tile_width: u16,
    /// Height of a single tile in pixels.
    tile_height: u16,
    /// Whether the current video format is compatible with the video decoder.
    is_format_compatible: bool,

    decoded_frame_width: usize,
    decoded_frame_height: usize,

    decoded_frames_count: u16,
    ml_enhanced_frames_count: u16,

    /// Number of Full Intra Request (FIR) packets sent in the current reporting period.
    /// Reset periodically as part of statistics collection.
    periodic_fir_count: usize,
    /// Total number of Full Intra Request (FIR) packets sent since the session started.
    total_fir_count: usize,

    /// When `true`, video stall status updates are suppressed for [`KeyFrameRequestReason::NoVideoDisplay`]
    /// decoder refresh events.
    /// Always `true` in the current implementation.
    suppress_stall_status_update_on_no_video_display: bool,

    /// The timestamp when the video stall started.
    /// `None` when there is no ongoing video stall.
    video_stall_start_time: Option<OffsetDateTime>,
    /// The accumulated stall length already counted in a periodic statistics report.
    /// Subtracted from the total stall length when the stall ends to avoid double-counting
    /// stall length across multiple reporting periods.
    // TODO: Update this value in a periodic statistics reporting.
    stall_time_delta: Duration,
    /// The longest video stall length observed since the session started.
    video_segment_max_stall: Duration,
    /// Total accumulated video stall time since the session started.
    total_stall_time: Duration,
    /// Total number of video stall events since the session started.
    stalls_count: usize,

    /// RTP timestamp of the most recently scheduled (assembled) frame.
    last_scheduled_frame_timestamp: u32,
    /// Running count of frames scheduled with a timestamp that is strictly earlier
    /// than the previously scheduled frame (i.e. a small backward jump, not a
    /// wrap-around). Used to compensate for 32-bit RTP timestamp wrap-around when
    /// computing wall-clock frame times.
    late_frames_scheduled_count: u32,

    /// Placeholder for the media stream synchronizer used to align audio and
    /// video playout times. Currently unused (audio support not yet implemented).
    vc_media_stream_synchronizer: Option<()>, // TODO: Implement when working on audio support.
    /// RTP clock rate (in Hz) used as a divisor when converting RTP timestamps
    /// to wall-clock seconds. Defaults to [`RTP_CLOCK_RATE`] (24 kHz).
    rtp_clock_rate: f64,
    /// Local arrival time of the most recently received packet.
    last_packet_arrival_time: OffsetDateTime,
    /// Timestamp of the most recently successfully sent RTCP packet.
    /// `None` if no RTCP packet has been successfully sent yet.
    ///
    /// It is used to pace RTCP Receiver Report transmissions. A new report is sent only after
    /// [`RTCP_RECEIVER_REPORT_INTERVAL`] has elapsed since this timestamp.
    /// Note that this timestamp is shared across all media sessions. As a result, the first
    /// session to send a report after the interval suppresses reports from the
    /// remaining sessions until the next interval. This mirrors the AVConference behavior.
    last_success_rtcp_send_time: Option<OffsetDateTime>,
    /// Timestamp of the most recently successful frame handling.
    /// `None` if no frame has been successfully handled yet.
    /// A frame may be handled without being displayed if the `shouldShowFrame` flag is `false`.
    last_success_show_frame_handling_time: Option<OffsetDateTime>,
    /// Timestamp of the most recently sent Full Intra Request (FIR).
    /// Initialized to [`OffsetDateTime::UNIX_EPOCH`].
    last_fir_send_time: OffsetDateTime,

    /// Source of the current UTC date and time.
    clock: Box<dyn Clock>,
    /// Camera status code received from the remote end; non-zero indicates an
    /// active or changed camera state.
    camera_status: u32,
    /// Set to `true` once the first intra-refresh frame has been observed;
    /// used to distinguish the very first refresh from subsequent ones.
    first_refresh_happened: bool,
    /// Sequence number of the most recently enqueued video frame, used to
    /// detect frame erasures by comparing against the next arriving frame.
    last_frame_sequence_number: u16,

    /// Whether frame-erasure detection is active. When `true`, gaps in
    /// `frame_sequence_number` between consecutive frames are counted as erasures.
    look_for_frame_erasures: bool,
    /// Running count of erased (lost) frames detected via sequence-number gaps
    /// since the session started.
    frame_erasures_count: usize,
    /// Whether assembled frames should be enqueued into the jitter buffer for
    /// playout scheduling. When `false`, frames bypass jitter buffering entirely.
    enqueue_frames_to_jitter_buffer: bool,

    /// HEVC video decoder used to decode received video frames and determine
    /// sub-frame boundaries in multi-tile configurations.
    video_decoder: Box<T>,
    /// Jitter buffer that smooths out frame delivery timing by absorbing
    /// network-induced inter-frame delay variations.
    jitter: VideoJitterBuffer,
    /// Jitter buffer target queue size from the previous update cycle. Compared
    /// against [`Self::current_jitter_buffer_size`] to detect transitions.
    previous_jitter_buffer_size: u32,
    /// Current target queue size reported by the jitter buffer algorithm.
    current_jitter_buffer_size: u32,
    /// Timestamp of the most recent jitter buffer size change, used to compute
    /// time-weighted statistics.
    last_jitter_size_update_time: OffsetDateTime,
    /// Accumulated time-weighted sum of jitter buffer sizes (in microseconds ×
    /// queue-size units), used for computing average jitter buffer occupancy.
    time_weighted_jitter_sum: i128,
    /// Total time spent in "low latency" mode (jitter buffer target size == 0)
    /// since the session started.
    time_entering_low_latency: Duration,
    /// Number of times the jitter buffer target queue size has changed since
    /// the session started.
    count_of_jitter_buffer_changes: usize,

    frames_queue_for_decode: VecDeque<VideoReceiverSampleBuffer>,
    decode_not_show_frames_count: usize,
    base_frame_sequence_number: u16,
    expected_network_frame_number: u16,
    last_reported_expected_network_frame_number: u16,
    max_frame_sequence_number: u32,
    frames_successfully_submitted_for_decode: usize,

    video_player: VideoPlayer,
    frames_shown_count: u32,
    video_frame_erasure_count: u32,
    last_show_frame_timestamp: u32,

    check_for_no_video_display: bool,
    no_video_display_timeout: Duration,

    live_playout_timestamp_update: bool,
}

impl<T: HevcVideoDecoder> VideoReceiver<T> {
    /// Creates a new [`VideoReceiver`] for processing HEVC video packets.
    ///
    /// INVARIANTS:
    /// * `remote_ssrc + (tiles_per_frame - 1)` must not overflow u32
    /// * `local_ssrc + (tiles_per_frame - 1)` must not overflow u32
    ///
    /// # Arguments
    ///
    /// * `remote_ssrc` - the base remote SSRC for the video streams.
    ///   In ARD AVC, each tile is transmitted as a separate RTP source.
    ///   The remote SSRC for tile `i` is computed as `remote_ssrc + i`, where `i` starts from 0.
    /// * `local_ssrc` - the base local SSRC for the video streams.
    ///   The local SSRC for tile `i` is computed as `local_ssrc + i`, where `i` starts from 0.
    /// * `configuration` - video stream configuration negotiated with the server.
    /// * `video_decoder` - the HEVC video decoder implementation used to decode
    ///   received video frames.
    pub fn new(
        local_ssrc: u32,
        remote_ssrc: u32,
        configuration: VideoStreamConfiguration,
        video_decoder: Box<T>,
    ) -> Self {
        let tiles = u32::from(configuration.tiles_per_frame);
        debug_assert!(tiles > 0);
        debug_assert!(remote_ssrc <= u32::MAX - (tiles - 1));
        debug_assert!(local_ssrc <= u32::MAX - (tiles - 1));

        // In ARD AVC, each tile is treated as a separate RTP source.
        // We track state and collect statistics for each source independently,
        // so we create `tiles_per_frame` video streams.
        // The remote SSRC for each stream is derived from the base SSRC received in
        // the video media stream configuration, incremented by the tile index (starting from 0).
        // The local SSRC for each stream is derived using the same algorithm as the remote SSRC.
        let streams = (0..u8::from(configuration.tiles_per_frame))
            .map(|i| {
                VideoStream::new(
                    remote_ssrc + u32::from(i),
                    local_ssrc + u32::from(i),
                    i,
                    configuration.ltrp_enabled,
                )
            })
            .collect();

        let is_decoding_order_present = u32::from(configuration.tiles_per_frame) > 1;

        VideoReceiver {
            streams,
            last_received_packet_timestamp: 0,
            check_out_of_order_frame: false,
            significant_out_of_order_packet_count: 0,
            last_received_invalid_probing_sequence: OffsetDateTime::UNIX_EPOCH,
            last_probing_sequence_packet_timestamp: 0,
            is_last_received_probing_sequence_valid: false,
            is_decoding_order_present,
            packet_received: 0,
            refresh_frame_count: 0,
            is_expected_decoding_order_valid: false,
            expected_decoding_order: 0,
            playout_rtp_timestamp: 0,
            playout_reference_rtp_timestamp: 0,
            playout_reference_time: None,
            configuration,
            tile_width: 0,
            tile_height: 0,
            is_format_compatible: false,
            decoded_frame_width: 0,
            decoded_frame_height: 0,
            decoded_frames_count: 0,
            ml_enhanced_frames_count: 0,
            periodic_fir_count: 0,
            total_fir_count: 0,
            // Always `true` in the current implementation.
            suppress_stall_status_update_on_no_video_display: true,
            video_stall_start_time: None,
            stall_time_delta: Duration::ZERO,
            video_segment_max_stall: Duration::ZERO,
            total_stall_time: Duration::ZERO,
            stalls_count: 0,
            last_scheduled_frame_timestamp: 0,
            late_frames_scheduled_count: 0,
            vc_media_stream_synchronizer: None,
            rtp_clock_rate: RTP_CLOCK_RATE,
            last_packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            last_success_rtcp_send_time: None,
            last_success_show_frame_handling_time: None,
            last_fir_send_time: OffsetDateTime::UNIX_EPOCH,
            clock: Box::new(SystemClock),
            video_decoder,
            camera_status: 0,
            first_refresh_happened: false,
            last_frame_sequence_number: 0,
            look_for_frame_erasures: false,
            frame_erasures_count: 0,
            // TODO: Research when/how this gets enabled. It seems like it's always enabled in AVConference.
            enqueue_frames_to_jitter_buffer: true,
            jitter: VideoJitterBuffer::new(),
            previous_jitter_buffer_size: 0,
            current_jitter_buffer_size: 0,
            last_jitter_size_update_time: OffsetDateTime::UNIX_EPOCH,
            time_weighted_jitter_sum: 0,
            time_entering_low_latency: Default::default(),
            count_of_jitter_buffer_changes: 0,

            frames_queue_for_decode: VecDeque::new(),
            decode_not_show_frames_count: 0,
            base_frame_sequence_number: 0,
            expected_network_frame_number: 0,
            last_reported_expected_network_frame_number: 0,
            max_frame_sequence_number: 0,
            frames_successfully_submitted_for_decode: 0,
            video_player: VideoPlayer::new(),
            frames_shown_count: 0,
            video_frame_erasure_count: 0,
            last_show_frame_timestamp: 0,
            check_for_no_video_display: true,
            no_video_display_timeout: NO_VIDEO_DISPLAY_SAFE_TIMEOUT,
            live_playout_timestamp_update: true,
        }
    }

    /// Set a custom clock for [`VideoReceiver`].
    #[must_use]
    pub fn with_clock(mut self, clock: Box<dyn Clock>) -> Self {
        self.clock = clock.boxed_clone();
        self
    }

    pub(crate) fn media_session_mut(&mut self, ssrc: u32) -> Option<&mut AvcMediaSession> {
        Some(
            &mut self
                .streams
                .iter_mut()
                .find(|stream| stream.remote_ssrc() == ssrc)?
                .media_session,
        )
    }

    /// Processes an incoming HEVC RTP video packet.
    ///
    /// Performs out-of-order packet detection, probing sequence identification,
    /// HEVC header parsing, and delegates the packet to VideoPacketBuffer for buffering.
    ///
    /// # Arguments
    ///
    /// * `session_event_queue` - The event queue to which session events (e.g., RTCP send events) can be enqueued.
    /// * `rtp` - The incoming AVC RTP packet to process
    ///
    /// # Errors
    ///
    /// Returns an error if packet validation or decoding fails, including:
    /// - Unexpected payload type (not HEVC)
    /// - Failed [`VcMediaControlInfoFaceTimeVideo`] decoding
    /// - Failed [`HevcHeader`] or [`FragmentationNalu`] decoding
    pub fn handle(
        &mut self,
        session_event_queue: &mut EventQueue,
        rtp: AvcRtpPacket,
        framebuffer: &mut Framebuffer,
    ) -> SessionResult<()> {
        let stream_idx = self
            .streams
            .iter_mut()
            .position(|stream| stream.remote_ssrc() == rtp.ssrc)
            .with_context(|| format!("failed to get the video stream index: unknown SSRC ({})", rtp.ssrc))?;
        let mut streams = core::mem::take(&mut self.streams);
        let packet_timestamp = rtp.packet_timestamp;

        let out = self.handle_impl(&mut streams, stream_idx, session_event_queue, rtp, framebuffer);

        let time_now = self.clock.now_utc();
        let time_without_video = self.video_player.check_for_no_video_displayed_timeout(time_now);
        if time_without_video != Duration::ZERO
            && self.check_for_no_video_display
            && time_without_video >= self.no_video_display_timeout
            && time_now - self.last_fir_send_time >= self.no_video_display_timeout
        {
            warn!(
                "No video displayed for {} seconds, sending FIR",
                time_without_video.as_seconds_f64()
            );

            self.decoder_needs_refresh(
                session_event_queue,
                &mut streams[0].media_session,
                false,
                KeyFrameRequestReason::NoVideoDisplay,
                time_now,
            );
        }

        if self.live_playout_timestamp_update {
            self.update_playout_timestamp(packet_timestamp, out.is_ok());
        }

        self.streams = streams;

        out
    }

    fn decoder_callback(
        &mut self,
        streams: &mut [VideoStream],
        decoded_frame: DecodedFrame,
        session_event_queue: &mut EventQueue,
        framebuffer: &mut Framebuffer,
    ) {
        self.decoded_frames_count += 1;

        if decoded_frame.frame_ctx.frame_ml_enhanced {
            self.ml_enhanced_frames_count += 1;
        }

        if let Some((pixel_buffer_width, pixel_buffer_height)) = decoded_frame
            .frame_data
            .as_ref()
            .map(|frame_data| (frame_data.width(), frame_data.height()))
            && (self.decoded_frame_width != pixel_buffer_width || self.decoded_frame_height != pixel_buffer_height)
        {
            warn!(
                old_width = self.decoded_frame_width,
                old_height = self.decoded_frame_height,
                new_width = pixel_buffer_width,
                new_height = pixel_buffer_height,
                "Decoded frame size changed",
            );
            self.decoded_frame_width = pixel_buffer_width;
            self.decoded_frame_height = pixel_buffer_height;
        }

        debug!(?decoded_frame.frame_ctx.rtp_timestamp, ?decoded_frame.frame_ctx.can_stop_video_stall, "Decoder callback");

        if let Some(reference_frame_for_ltrp) = decoded_frame.frame_ctx.reference_frame_for_ltr
            && !decoded_frame.frame_ctx.request_intra
        {
            // AVConference gets the stream using the stream id.
            // Since stream id is always 0, it retrieves the first stream from the list.
            let stream = &mut streams[0];

            let ltrp_timestamp = match reference_frame_for_ltrp {
                ReferenceFrameForLtrp::Timestamp(timestamp) => timestamp,
                ReferenceFrameForLtrp::DecodingOrder(decoding_order) => u32::from(decoding_order),
            };
            if stream.ltrp_enabled {
                debug!(?ltrp_timestamp, "Sending RTCP LTRP ACK");

                self.send_rtcp(
                    session_event_queue,
                    &mut stream.media_session,
                    RtcpSendControlParameters::LtrpAck { ltrp_timestamp },
                    self.clock.now_utc(),
                );

                stream.rtcp_app_ltrp_ack_send_count += 1;
            } else {
                warn!("Need to send LTRP Ack but it's not enabled for server");
            }
        }

        let frame_ctx = decoded_frame.frame_ctx;
        if let Err(err) = self.enqueue_decoded_frame_for_display(decoded_frame, framebuffer, session_event_queue) {
            debug!(?err, ?frame_ctx.rtp_timestamp, "Unable to enqueue frame for display");
        }

        match self.check_and_request_key_frame(streams, frame_ctx, session_event_queue) {
            Ok(()) => (),
            Err(err) => error!(error = ?err, "Failed to check whether the key frame is needed to be requested"),
        }
    }

    fn handle_impl(
        &mut self,
        streams: &mut [VideoStream],
        stream_idx: usize,
        session_event_queue: &mut EventQueue,
        rtp: AvcRtpPacket,
        framebuffer: &mut Framebuffer,
    ) -> SessionResult<()> {
        let handling_start_time = self.clock.now_utc();

        self.last_packet_arrival_time = rtp.packet_arrival_time;

        let packet_timestamp = rtp.packet_timestamp;
        if self.check_out_of_order_frame {
            let last_received_packet_timestamp = self.last_received_packet_timestamp;
            if last_received_packet_timestamp != packet_timestamp
                && self.last_received_packet_timestamp.wrapping_sub(packet_timestamp)
                    < TIMESTAMP_WRAP_AROUND_THRESHOLD - 1
            {
                self.significant_out_of_order_packet_count += 1;
                warn!(?last_received_packet_timestamp, packet_timestamp=?packet_timestamp,
                       ?self.significant_out_of_order_packet_count, "Video packet arrived out of order");
            } else {
                self.last_received_packet_timestamp = packet_timestamp;
            }
        } else {
            self.check_out_of_order_frame = true;
            self.last_received_packet_timestamp = packet_timestamp;
        }

        // Detect if receiver probing sequence number (special packet types that are used for rate adaptation)
        if (rtp.packet_arrival_time - self.last_received_invalid_probing_sequence).as_seconds_f32() > 2.0 {
            self.process_probing_sequence(&rtp);
        }

        self.packet_received += 1;

        if rtp.payload_type != PAYLOAD_TYPE_HEVC {
            bail!("Unexpected ARD AVC payload type {:?}", rtp.payload_type);
        }

        let control_info = if !rtp.extension.is_empty() {
            VcMediaControlInfoFaceTimeVideo::decode(&rtp.extension).context(
                "failed to decode VcMediaControlInfoFaceTimeVideo from RTP extension for ARD AVC video packet",
            )?
        } else {
            VcMediaControlInfoFaceTimeVideo::default()
        };

        let mut read_cursor = ReadCursor::new(&rtp.payload);
        let hevc_header =
            HevcHeader::decode_cursor(&mut read_cursor).context("failed to decode HevcHeader from RTP payload")?;
        let fragmentation_nalu = if hevc_header.nal_unit_type == HevcNalUnitType::FU {
            Some(FragmentationNalu::decode_cursor(&mut read_cursor).context("failed to parse fragmentation NALU")?)
        } else {
            None
        };

        let decoding_order = if self.is_decoding_order_present && hevc_header.nal_unit_type != HevcNalUnitType::FD {
            DecodingOrder::decode_cursor(&mut read_cursor)
                .context("failed to decode decoding order from RTP payload for ARD AVC video packet")?
                .decoding_order
        } else {
            0
        };

        let video_packet_buffer = streams[stream_idx].video_packet_buffer.get_or_insert_with(|| {
            VideoPacketBuffer::new(
                self.clock.now_utc(),
                self.is_decoding_order_present,
                RTP_CLOCK_RATE,
                &rtp,
            )
            .with_clock(self.clock.boxed_clone())
        });

        video_packet_buffer.add_packet(rtp, decoding_order, fragmentation_nalu, control_info)?;

        if u8::from(self.configuration.tiles_per_frame) < 2 {
            let _ = self.schedule_frame_for_video_packet_buffer(
                packet_timestamp,
                &mut streams[stream_idx],
                session_event_queue,
            );
        } else {
            // The decoding order is present, since `tiles_per_frame` >= 2.
            let frame_decoding_order_ctx = video_packet_buffer
                .first_unscheduled_frame_decoding_order_ctx()
                .unwrap_or_default();
            self.validate_frame_decoding_order(session_event_queue, streams, stream_idx, frame_decoding_order_ctx);

            loop {
                let mut possibly_more_frames_to_schedule = false;

                for stream in &mut *streams {
                    // Skip streams which don't have `VideoPacketBuffer` initialized.
                    if stream.video_packet_buffer.is_none() {
                        continue;
                    };

                    if self.schedule_frame_for_video_packet_buffer(packet_timestamp, stream, session_event_queue) {
                        possibly_more_frames_to_schedule = true;
                    }
                }

                if !possibly_more_frames_to_schedule {
                    break;
                }
            }
        }

        self.send_receiver_report(
            session_event_queue,
            &mut streams[stream_idx].media_session,
            handling_start_time,
        );

        // TODO: Does it make sense to decode frames as part of enqueue_for_decode?
        // Although, it requires significant refactoring to do.
        if let Some(decoded_frame) = self.dequeue_and_decode(streams, session_event_queue) {
            self.decoder_callback(streams, decoded_frame, session_event_queue, framebuffer);
        }

        Ok(())
    }

    /// Checks whether the decoding order number (DON) of the first unscheduled frame matches
    /// the expected value. If a gap is detected (DON out of sync), triggers a decoder refresh
    /// by calling [`Self::decoder_needs_refresh`] with [`KeyFrameRequestReason::FullSubframeLost`].
    fn validate_frame_decoding_order(
        &mut self,
        session_event_queue: &mut EventQueue,
        streams: &mut [VideoStream],
        curr_stream_idx: usize,
        frame_decoding_order: FrameDecodingOrderCtx,
    ) {
        if !frame_decoding_order.is_decoding_order_valid || !self.is_expected_decoding_order_valid {
            return;
        }

        let decoding_order_diff = frame_decoding_order
            .decoding_order
            .wrapping_sub(self.expected_decoding_order);

        if decoding_order_diff != 0 {
            let timestamp_diff = self
                .playout_rtp_timestamp
                .wrapping_sub(frame_decoding_order.packet_timestamp);

            if decoding_order_diff < DECODING_ORDER_WRAP_AROUND_THRESHOLD
                && timestamp_diff < TIMESTAMP_WRAP_AROUND_THRESHOLD - 1
            {
                for (idx, stream) in streams.iter().enumerate() {
                    if idx == curr_stream_idx {
                        continue;
                    }

                    let other_tile_frame_decoding_order = stream
                        .video_packet_buffer
                        .as_ref()
                        .map(|buffer| buffer.first_unscheduled_frame_decoding_order_ctx().unwrap_or_default())
                        .unwrap_or_default();

                    if !other_tile_frame_decoding_order.is_decoding_order_valid {
                        continue;
                    }

                    let other_tile_decoding_order_diff = frame_decoding_order
                        .decoding_order
                        .wrapping_sub(other_tile_frame_decoding_order.decoding_order);
                    if other_tile_decoding_order_diff != 0 && other_tile_decoding_order_diff <= 0x7FFE {
                        return;
                    }
                }

                warn!(frame_decoding_order=?frame_decoding_order.decoding_order,
                                    expected_decoding_order=?self.expected_decoding_order,
                                    "Decoder needs refresh: decoding order number (DON) out of sync due to sub-frame gap");

                let ltrp_stall_recovery = self.configuration.ltrp_enabled && self.is_format_compatible;

                let time_now = self.clock.now_utc();
                self.decoder_needs_refresh(
                    session_event_queue,
                    &mut streams[curr_stream_idx].media_session,
                    ltrp_stall_recovery,
                    KeyFrameRequestReason::FullSubframeLost,
                    time_now,
                );
            }
        }
    }

    /// Handles the decoder refresh.
    fn decoder_needs_refresh(
        &mut self,
        session_event_queue: &mut EventQueue,
        media_session: &mut AvcMediaSession,
        ltrp_stall_recovery: bool,
        key_frame_request_reason: KeyFrameRequestReason,
        time_now: OffsetDateTime,
    ) {
        self.send_fir(
            session_event_queue,
            media_session,
            ltrp_stall_recovery,
            Some(key_frame_request_reason),
            time_now,
        );

        if key_frame_request_reason != KeyFrameRequestReason::NoVideoDisplay
            || !self.suppress_stall_status_update_on_no_video_display
        {
            self.update_video_stall_status(true);
        }

        self.reset_expected_decoding_order();
    }

    /// Sends the RTCP Receiver Report.
    fn send_receiver_report(
        &mut self,
        session_event_queue: &mut EventQueue,
        media_session: &mut AvcMediaSession,
        time_now: OffsetDateTime,
    ) {
        if self
            .last_success_rtcp_send_time
            .is_none_or(|t| time_now - t > RTCP_RECEIVER_REPORT_INTERVAL)
        {
            self.send_rtcp(
                session_event_queue,
                media_session,
                RtcpSendControlParameters::ReceiverReport,
                time_now,
            )
        }
    }

    /// Sends the RTCP Full Intra Request.
    fn send_fir(
        &mut self,
        session_event_queue: &mut EventQueue,
        media_session: &mut AvcMediaSession,
        ltrp_stall_recovery: bool,
        key_frame_request_reason: Option<KeyFrameRequestReason>,
        time_now: OffsetDateTime,
    ) {
        let fir_type = if ltrp_stall_recovery {
            if let Some(video_stall_start_time) = self.video_stall_start_time
                && time_now - video_stall_start_time > VIDEO_STALL_FULL_IDR_THRESHOLD
            {
                warn!(
                    "Forcing full IDR request since video quality has been bad for more than {} seconds",
                    VIDEO_STALL_FULL_IDR_THRESHOLD.whole_seconds()
                );
                FullIntraRequestType::FullFrame
            } else {
                FullIntraRequestType::PartialFrame {
                    width: self.tile_width,
                    height: self.tile_height,
                }
            }
        } else {
            FullIntraRequestType::FullFrame
        };

        if let Some(key_frame_request_reason) = key_frame_request_reason {
            debug!(?fir_type, %key_frame_request_reason, "Sending FIR");
        } else {
            debug!(?fir_type, key_frame_request_reason = "Unknown", "Sending FIR");
        }

        self.last_fir_send_time = time_now;

        let rtcp_send_control_parameters = RtcpSendControlParameters::FullIntraRequest(fir_type);
        self.send_rtcp(
            session_event_queue,
            media_session,
            rtcp_send_control_parameters,
            time_now,
        )
    }

    /// Sends the RTCP packet.
    fn send_rtcp(
        &mut self,
        session_event_queue: &mut EventQueue,
        media_session: &mut AvcMediaSession,
        rtcp_send_control_parameters: RtcpSendControlParameters,
        time_now: OffsetDateTime,
    ) {
        let rtcp_result = media_session.send_rtcp(session_event_queue, rtcp_send_control_parameters);

        match rtcp_result {
            Ok(()) => {
                self.last_success_rtcp_send_time = Some(time_now);
                match rtcp_send_control_parameters {
                    RtcpSendControlParameters::ReceiverReport => {}
                    RtcpSendControlParameters::FullIntraRequest(_) => {
                        self.total_fir_count += 1;
                        self.periodic_fir_count += 1;
                    }
                    RtcpSendControlParameters::LtrpAck { .. } => {}
                }
            }
            Err(err) => error!(error = ?err, "Failed to send the RTCP"),
        }
    }

    /// Updates the video stall status.
    fn update_video_stall_status(&mut self, video_degraded: bool) {
        if !video_degraded || self.last_success_show_frame_handling_time.is_none() {
            if self.video_stall_start_time.is_some() {
                debug!("Stopping video stall");

                let video_stall_length = self.get_video_stall_length();
                self.update_video_stall_time(video_stall_length);
            }
        } else if self.video_stall_start_time.is_none() {
            debug!("Starting video stall");

            self.video_stall_start_time = Some(self.clock.now_utc());
            self.stall_time_delta = Duration::ZERO;
            self.stalls_count += 1;
        }
    }

    /// Finalizes a completed video stall.
    fn update_video_stall_time(&mut self, video_stall_length: Duration) {
        self.video_segment_max_stall = self.video_segment_max_stall.max(video_stall_length);
        self.total_stall_time = self.total_stall_time + video_stall_length - self.stall_time_delta;

        self.video_stall_start_time = None;
        self.stall_time_delta = Duration::ZERO;
    }

    /// Calculates the video stall length.
    fn get_video_stall_length(&self) -> Duration {
        let mut video_stall_length =
            self.clock.now_utc() - self.video_stall_start_time.unwrap_or(OffsetDateTime::UNIX_EPOCH);

        if video_stall_length.is_negative() {
            warn!(?video_stall_length, "Invalid video stall time");
            video_stall_length = Duration::ZERO;
        }

        video_stall_length
    }

    /// Invalidates the expected decoding order and resets the refresh frame count,
    /// forcing re-synchronization on the next received frame.
    fn reset_expected_decoding_order(&mut self) {
        if u32::from(self.configuration.tiles_per_frame) < 2 {
            return;
        }

        debug!(?self.expected_decoding_order, "Reset expected decoding order");

        self.is_expected_decoding_order_valid = false;
        self.refresh_frame_count = 0;
    }

    fn process_probing_sequence(&mut self, rtp: &AvcRtpPacket) {
        let frame_slice = read_frame_slice(rtp.payload_type, &rtp.payload, None);

        // Match only frame slice of the following codes: 2, 3, 6.
        if [FrameType::ImgDesc, FrameType::Sps, FrameType::Fu].contains(&frame_slice) {
            self.last_probing_sequence_packet_timestamp = rtp.packet_timestamp;
            self.is_last_received_probing_sequence_valid = true;
            debug!("Receiving a packet of a probing sequence");
        } else {
            // Invalid path
            if rtp.packet_timestamp == self.last_probing_sequence_packet_timestamp {
                self.is_last_received_probing_sequence_valid = true;
                debug!("Continue receiving a packet of the same probing sequence");
            } else {
                if !self.is_last_received_probing_sequence_valid {
                    return;
                }

                self.is_last_received_probing_sequence_valid = false;
                self.last_probing_sequence_packet_timestamp = 0;

                trace!("Receiving a packet that is not a probing sequence");

                self.last_received_invalid_probing_sequence = rtp.packet_arrival_time;
            }
        }
    }

    fn schedule_frame_for_video_packet_buffer(
        &mut self,
        packet_timestamp: u32,
        video_stream: &mut VideoStream,
        event_queue: &mut EventQueue,
    ) -> bool {
        let mut status = {
            let Some(ref mut video_packet_buffer) = video_stream.video_packet_buffer else {
                warn!("VideoPacketBuffer is not present at frame schedule stage");
                return false;
            };

            video_packet_buffer.schedule_past_incomplete_frame(
                packet_timestamp,
                self.playout_rtp_timestamp,
                self.is_expected_decoding_order_valid,
                self.expected_decoding_order,
            )
        };

        let mut frame_scheduled = status.is_some();

        let mut executed_at_least_two_times = false;
        let mut previous_scheduled_frame_timestamps = 0;
        while let Some(scheduled_frame_timestamps) = status {
            // Guard against infinite loops if timestamps stop changing.
            if executed_at_least_two_times && previous_scheduled_frame_timestamps == scheduled_frame_timestamps {
                break;
            }

            let scheduled_frame_timestamps_before_update = scheduled_frame_timestamps;

            self.assemble_and_enqueue_frame(video_stream, scheduled_frame_timestamps, event_queue);

            let video_packet_buffer = video_stream
                .video_packet_buffer
                .as_mut()
                .expect("VideoPacketBuffer must be present at this stage");

            status = video_packet_buffer.schedule_past_incomplete_frame(
                packet_timestamp,
                self.playout_rtp_timestamp,
                self.is_expected_decoding_order_valid,
                self.expected_decoding_order,
            );

            executed_at_least_two_times = true;
            previous_scheduled_frame_timestamps = scheduled_frame_timestamps_before_update;
        }

        while let Some(scheduled_frame_timestamps) = {
            let video_packet_buffer = video_stream
                .video_packet_buffer
                .as_mut()
                .expect("VideoPacketBuffer must be present at this stage");

            video_packet_buffer.schedule_future_frame(
                packet_timestamp,
                self.playout_rtp_timestamp,
                self.is_expected_decoding_order_valid,
                self.expected_decoding_order,
                self.last_packet_arrival_time,
            )
        } {
            frame_scheduled = true;
            self.assemble_and_enqueue_frame(video_stream, scheduled_frame_timestamps, event_queue);
        }

        frame_scheduled
    }

    fn assemble_and_enqueue_frame(
        &mut self,
        video_stream: &mut VideoStream,
        scheduled_frame_timestamp: u32,
        event_queue: &mut EventQueue,
    ) {
        let last_scheduled_frame_timestamp = self.last_scheduled_frame_timestamp;
        if (scheduled_frame_timestamp < last_scheduled_frame_timestamp)
            && (scheduled_frame_timestamp.wrapping_sub(last_scheduled_frame_timestamp)
                < TIMESTAMP_WRAP_AROUND_THRESHOLD - 1)
        {
            self.late_frames_scheduled_count += 1;
        }

        self.last_scheduled_frame_timestamp = scheduled_frame_timestamp;
        let video_frame_time = self.video_frame_time_in_seconds(scheduled_frame_timestamp);

        loop {
            let time_now = self.clock.now_utc();
            let mut next_frame_result = GetNextFrameResult::default();

            let succeed = {
                let video_packet_buffer = video_stream
                    .video_packet_buffer
                    .as_mut()
                    .expect("VideoPacketBuffer must be present at this stage");
                video_packet_buffer.get_next_frame(scheduled_frame_timestamp, &mut next_frame_result)
            };

            if next_frame_result.camera_status != 0 {
                self.camera_status = next_frame_result.camera_status;
            }

            if next_frame_result.picture_loss {
                self.send_fir(
                    event_queue,
                    &mut video_stream.media_session,
                    self.configuration.ltrp_enabled,
                    next_frame_result.refresh_reason,
                    time_now,
                );
            }

            if next_frame_result.assembling_past_incomplete_frame {
                self.reset_expected_decoding_order()
            }

            if !succeed {
                break;
            }

            if let Some(mut sample_buffer) = next_frame_result.sample_buffer.take() {
                if 2 <= self.configuration.tiles_per_frame {
                    self.assemble_and_enqueue_for_decode(&sample_buffer);
                    sample_buffer.tile_id = video_stream.tile_id;
                }

                sample_buffer.video_frame_time = video_frame_time;
                sample_buffer.reference_frame_for_ltr =
                    if self.configuration.ltrp_enabled && next_frame_result.reference_frame_for_ltrp.is_some() {
                        next_frame_result.reference_frame_for_ltrp
                    } else {
                        None
                    };

                let frame_decoding_order = sample_buffer.frame_decoding_order;
                // NOTE: We intended to call decoder refresh, only when
                // `enqueue_for_decode` failed for multi tiles per frame session,
                // and `self.is_expected_decoding_order_valid` is not set to true yet.
                // Following AVConference logic.
                if let Err(refresh_reason) = self.enqueue_for_decode(sample_buffer, scheduled_frame_timestamp)
                    && 2 <= self.configuration.tiles_per_frame
                    && !self.is_expected_decoding_order_valid
                {
                    warn!(?frame_decoding_order,
                        expected_decoding_order = ?self.expected_decoding_order,
                        is_expected_decoding_order_valid = ?self.is_expected_decoding_order_valid,
                        "Needs refresh and reset DON due to failure to enqueue video"
                    );

                    let ltrp_stall_recovery = self.configuration.ltrp_enabled && self.is_format_compatible;
                    self.decoder_needs_refresh(
                        event_queue,
                        &mut video_stream.media_session,
                        ltrp_stall_recovery,
                        refresh_reason,
                        time_now,
                    );
                }
            }
        }

        if self.enqueue_frames_to_jitter_buffer {
            let time_now = self.clock.now_utc();
            self.previous_jitter_buffer_size = self.current_jitter_buffer_size;
            let target_jitter_queue_size = self.jitter.get_target_jitter_queue_size();
            self.current_jitter_buffer_size = target_jitter_queue_size;
            if self.previous_jitter_buffer_size != target_jitter_queue_size {
                self.count_of_jitter_buffer_changes += 1;
                let elapsed_since_last_update = time_now - self.last_jitter_size_update_time;
                self.time_weighted_jitter_sum +=
                    elapsed_since_last_update.whole_microseconds() * i128::from(self.previous_jitter_buffer_size);

                if target_jitter_queue_size == 0 && self.previous_jitter_buffer_size != 0 {
                    self.time_entering_low_latency += elapsed_since_last_update;
                }

                self.last_jitter_size_update_time = time_now;
            }

            // TODO: VCVideoPlayer_SetTargetQueueSizeInSeconds(ADJ(v170)->vc_video_player);
        }
    }

    fn assemble_and_enqueue_for_decode(&mut self, sample_buffer: &VideoReceiverSampleBuffer) {
        if !sample_buffer.is_frame_decoding_order_valid {
            error!("Received a frame with invalid decoding order!");
            return;
        }

        if self.is_expected_decoding_order_valid {
            let decoding_order_diff = sample_buffer
                .frame_decoding_order
                .wrapping_sub(self.expected_decoding_order);

            if decoding_order_diff != 0 && decoding_order_diff < DECODING_ORDER_WRAP_AROUND_THRESHOLD {
                debug!(
                    frame_decoding_order = sample_buffer.frame_decoding_order,
                    expected_decoding_order = self.expected_decoding_order,
                    "Jump in decoding order"
                )
            }

            if decoding_order_diff >= DECODING_ORDER_WRAP_AROUND_THRESHOLD {
                warn!(
                    frame_decoding_order = sample_buffer.frame_decoding_order,
                    expected_decoding_order = self.expected_decoding_order,
                    "Out of decoding order"
                )
            }

            if decoding_order_diff < DECODING_ORDER_WRAP_AROUND_THRESHOLD {
                self.expected_decoding_order = sample_buffer.frame_decoding_order.wrapping_add(1);
            }

            return;
        }

        if !sample_buffer.is_refresh_frame {
            trace!(
                frame_decoding_order = sample_buffer.frame_decoding_order,
                expected_decoding_order = self.expected_decoding_order,
                is_expected_decoding_order_valid = self.is_expected_decoding_order_valid,
                "Not a refresh frame"
            );

            return;
        }

        self.refresh_frame_count += 1;
        if !self.first_refresh_happened {
            self.expected_decoding_order = sample_buffer.frame_decoding_order.wrapping_add(1);
            self.is_expected_decoding_order_valid =
                self.refresh_frame_count == u32::from(self.configuration.tiles_per_frame);

            debug!(
                frame_decoding_order = sample_buffer.frame_decoding_order,
                refresh_frame_count = self.refresh_frame_count,
                expected_decoding_order = self.expected_decoding_order,
                is_expected_decoding_order_valid = self.is_expected_decoding_order_valid,
                "First refresh frame"
            );

            self.first_refresh_happened = true;

            return;
        }

        let decoding_order_diff = sample_buffer
            .frame_decoding_order
            .wrapping_sub(self.expected_decoding_order);

        if decoding_order_diff < DECODING_ORDER_WRAP_AROUND_THRESHOLD {
            if sample_buffer.frame_decoding_order != self.expected_decoding_order {
                self.refresh_frame_count = 1;
                debug!(
                    frame_decoding_order = sample_buffer.frame_decoding_order,
                    refresh_frame_count = self.refresh_frame_count,
                    expected_decoding_order = self.expected_decoding_order,
                    is_expected_decoding_order_valid = self.is_expected_decoding_order_valid,
                    "Jump within refresh frame decoding order"
                );
            }

            self.expected_decoding_order = sample_buffer.frame_decoding_order.wrapping_add(1);
            self.is_expected_decoding_order_valid =
                self.refresh_frame_count == u32::from(self.configuration.tiles_per_frame);

            debug!(
                frame_decoding_order = sample_buffer.frame_decoding_order,
                refresh_frame_count = self.refresh_frame_count,
                expected_decoding_order = self.expected_decoding_order,
                is_expected_decoding_order_valid = self.is_expected_decoding_order_valid,
                "Refresh frame decoding order"
            );
        } else {
            warn!(
                frame_decoding_order = sample_buffer.frame_decoding_order,
                expected_decoding_order = self.expected_decoding_order,
                is_expected_decoding_order_valid = self.is_expected_decoding_order_valid,
                "Received out of order refresh"
            )
        }
    }

    fn enqueue_for_decode(
        &mut self,
        mut sample_buffer: VideoReceiverSampleBuffer,
        scheduled_frame_timestamp: u32,
    ) -> Result<(), KeyFrameRequestReason> {
        if 2 <= self.configuration.tiles_per_frame {
            if !self.is_expected_decoding_order_valid && !sample_buffer.is_refresh_frame {
                debug!(expected_decoding_order = ?self.expected_decoding_order,
                            is_refresh_frame = ?sample_buffer.is_refresh_frame,
                            is_frame_decoding_order_valid = ?sample_buffer.is_frame_decoding_order_valid,
                             frame_decoding_order = sample_buffer.frame_decoding_order,
                            "Don't process sub frame when expected decoding order is invalid!");
                return Err(KeyFrameRequestReason::ExpectedDecodingOrderIsInvalid);
            }

            if self.expected_decoding_order != sample_buffer.frame_decoding_order.wrapping_add(1) {
                debug!(
                    expected_decoding_order = ?self.expected_decoding_order,
                    is_expected_decoding_order_valid = ?self.is_expected_decoding_order_valid,
                    is_refresh_frame = ?sample_buffer.is_refresh_frame,
                    is_frame_decoding_order_valid = ?sample_buffer.is_frame_decoding_order_valid,
                    frame_decoding_order = sample_buffer.frame_decoding_order,
                    "Don't process sub frame when expected decoding order is jumping or out of order!"
                );

                return Err(KeyFrameRequestReason::FrameDecodingOrderIsOutOfOrder);
            }
        }

        if self.enqueue_frames_to_jitter_buffer {
            if 2 <= self.configuration.tiles_per_frame {
                // TODO: Implement `is_last_sub_frame` as part of jitter logic.
                if self
                    .video_decoder
                    .is_last_sub_frame(sample_buffer.frame_payload_length, sample_buffer.tile_id)
                {
                    self.enqueue_frame_to_jitter_buffer(&sample_buffer);
                }
            } else {
                self.enqueue_frame_to_jitter_buffer(&sample_buffer);
            }
        }

        let frame_sequence_number_diff = sample_buffer
            .frame_sequence_number
            .wrapping_sub(self.last_frame_sequence_number);
        if 2 <= frame_sequence_number_diff && self.look_for_frame_erasures {
            let frame_erasure_count = frame_sequence_number_diff - 1;
            self.frame_erasures_count += usize::from(frame_erasure_count);
            warn!(?frame_erasure_count,
                        rtp_timestamp=?sample_buffer.timestamp,
                        frame_sequence_number=?sample_buffer.frame_sequence_number,
                        last_frame_sequence_number=?self.last_frame_sequence_number,
                        "Detected video frame erasure");
        }

        self.last_frame_sequence_number = sample_buffer.frame_sequence_number;

        // NOTE: Considering delay offset is zero, until we have jitter logic implemented.
        // TODO: Set `delay_offset` to a meaningful value once we implement the jitter logic.
        let delay_offset = Duration::ZERO;
        sample_buffer.presentation_time = self.video_player.get_presentation_time(
            scheduled_frame_timestamp,
            sample_buffer.video_frame_time,
            delay_offset,
        );
        self.video_player.update_timings_stats(
            sample_buffer.presentation_time,
            scheduled_frame_timestamp,
            sample_buffer.video_frame_time,
        );
        self.frames_queue_for_decode.push_back(sample_buffer);

        Ok(())
    }

    fn dequeue_and_decode(
        &mut self,
        streams: &mut [VideoStream],
        session_event_queue: &mut EventQueue,
    ) -> Option<DecodedFrame> {
        let mut sample_buffer = self.frames_queue_for_decode.pop_front()?;

        let Some(stream) = streams
            .iter_mut()
            .find(|stream| stream.tile_id == sample_buffer.tile_id)
        else {
            warn!(tile_id = ?sample_buffer.tile_id, "Received a frame for a tile_id that doesn't exist in streams");
            return None;
        };

        let did_frame_arrive_late = sample_buffer.is_out_of_order_packet;
        let is_decoding_order_present = 1 < self.configuration.tiles_per_frame;

        let should_show_frame = if is_decoding_order_present {
            true
        } else {
            !did_frame_arrive_late
        };

        if !should_show_frame {
            let exceed_time =
                f64::from(self.playout_rtp_timestamp.wrapping_sub(sample_buffer.timestamp)) / self.rtp_clock_rate;
            debug!(payload_type=?sample_buffer.payload_type,
                timestamp=?sample_buffer.timestamp,
                playout_rtp_timestamp=?self.playout_rtp_timestamp,
                ?exceed_time,
                "Decode but skip frame");

            self.decode_not_show_frames_count += 1;
        }

        let frame_sequence_number = u32::from(sample_buffer.frame_sequence_number);
        if self.look_for_frame_erasures {
            let mut max_frame_sequence_number = self.max_frame_sequence_number;
            if frame_sequence_number != max_frame_sequence_number
                && (frame_sequence_number.wrapping_sub(max_frame_sequence_number))
                    < u32::from(SEQUENCE_ID_WRAP_AROUND_THRESHOLD)
            {
                if frame_sequence_number < max_frame_sequence_number {
                    max_frame_sequence_number += 0x10000;
                }

                self.max_frame_sequence_number = (max_frame_sequence_number & 0xFFFF0000) | frame_sequence_number;
            }
        } else {
            self.max_frame_sequence_number = frame_sequence_number;
            self.base_frame_sequence_number = sample_buffer.frame_sequence_number;
            self.look_for_frame_erasures = true;
        }

        #[expect(clippy::as_conversions, reason = "narrowing conversion on purpose")]
        let diff = (self.max_frame_sequence_number - u32::from(self.base_frame_sequence_number)) as u16;
        self.expected_network_frame_number = diff + 1;
        self.last_reported_expected_network_frame_number = diff;

        debug!(expected_network_frame_number=?self.expected_network_frame_number,
            last_reported_expected_network_frame_number=?self.last_reported_expected_network_frame_number,
            max_frame_sequence_number=?self.max_frame_sequence_number,
            base_frame_sequence_number=?self.base_frame_sequence_number,
            "Frame sequence numbers bookkeeping after receiving a frame for decode");

        if let Some(HasReceivedIntraFrame::Sps { width, height }) = sample_buffer.has_received_intra_frame {
            let video_packet_buffer = stream
                .video_packet_buffer
                .as_mut()
                .expect("VideoPacketBuffer must be present");
            video_packet_buffer.set_frame_size(width, height);
        }

        let compressed_video_frame = match self.create_compressed_video_frame_for_decode(&mut sample_buffer) {
            Ok(compressed_video_frame) => compressed_video_frame,
            Err(err) => {
                error!(?err, "Failed to create compressed video frame");
                self.decoder_needs_refresh(
                    session_event_queue,
                    &mut stream.media_session,
                    false,
                    KeyFrameRequestReason::CompressedFrameCreationFailed,
                    self.clock.now_utc(),
                );
                return None;
            }
        };

        let frame_context = FrameContext {
            rtp_timestamp: sample_buffer.timestamp,
            frame_sequence_number: sample_buffer.frame_sequence_number,
            frame_decoding_order: sample_buffer.frame_decoding_order,
            tile_id: sample_buffer.tile_id,
            stream_token: 0,
            show_frame: should_show_frame,
            request_intra: false,
            is_decoder_reference_missing_err: false,
            frame_priority: None,
            can_stop_video_stall: {
                if sample_buffer.is_refresh_frame || 2 <= self.configuration.tiles_per_frame {
                    true
                } else {
                    should_show_frame
                }
            },
            reference_frame_for_ltr: sample_buffer.reference_frame_for_ltr,
            hid_timestamp: None,
            frame_ml_enhanced: false,
        };

        let decoded_frame = match self.video_decoder.decode(compressed_video_frame, frame_context) {
            Ok(decoded_frame) => {
                self.frames_successfully_submitted_for_decode += 1;
                decoded_frame
            }
            Err(err) => {
                error!(error = format!("{err:#}"), "Failed to decode video frame");
                let _ = self
                    .decoder_request_key_frame(
                        stream,
                        KeyFrameRequestReason::DecoderRequested,
                        sample_buffer.timestamp,
                        session_event_queue,
                    )
                    .inspect_err(|err| error!(?err, "Failed to request key frame for decoder"));

                return None;
            }
        };

        Some(decoded_frame)
    }

    fn create_compressed_video_frame_for_decode(
        &mut self,
        sample_buffer: &mut VideoReceiverSampleBuffer,
    ) -> anyhow::Result<T::SampleBuffer> {
        match sample_buffer.has_received_intra_frame {
            Some(HasReceivedIntraFrame::Sps { width, height }) => {
                // Apparently AVConference calls VideoDecoder_IsFormatCompatible_SPSPPS
                // to parse and verify VPS/SPS/PPS directly from sample buffer's frame_payload data.
                // But we already have the VPS/SPS/PPS parsed and verify happen in VideoPacketBuffer::parse_complete_packet,
                // so it's not necessary.

                let vps = sample_buffer
                    .extract_payload(sample_buffer.vps)
                    .context("failed extract VPS payload")?;
                let spp = sample_buffer
                    .extract_payload(sample_buffer.sps)
                    .context("failed extract SPS payload")?;
                let pps = sample_buffer
                    .extract_payload(sample_buffer.pps)
                    .context("failed extract PPS payload")?;

                self.video_decoder.new_format_sps_pps(vps, spp, pps);

                self.tile_width = width.try_into().unwrap_or_else(|_| {
                    warn!(
                        "Received SPS with width {} exceeding u16::MAX, capping to u16::MAX",
                        width
                    );
                    u16::MAX
                });
                self.tile_height = height.try_into().unwrap_or_else(|_| {
                    warn!(
                        "Received SPS with height {} exceeding u16::MAX, capping to u16::MAX",
                        height
                    );
                    u16::MAX
                });
                self.is_format_compatible = true;
            }
            Some(HasReceivedIntraFrame::ImgDesc) if !sample_buffer.img_desc.is_empty() => {
                bail!("Received image desk as intra frame, but it's not supported.");
            }
            _ => {}
        }

        if !self.is_format_compatible {
            bail!("format is not compatible");
        }

        self.video_decoder
            .create_sample_buffer(&mut sample_buffer.frame_payload, sample_buffer.presentation_time)
    }

    fn check_and_request_key_frame(
        &mut self,
        streams: &mut [VideoStream],
        frame_ctx: FrameContext,
        event_queue: &mut EventQueue,
    ) -> anyhow::Result<()> {
        if !frame_ctx.request_intra {
            return Ok(());
        }

        let Some(stream) = streams.iter_mut().find(|stream| stream.tile_id == frame_ctx.tile_id) else {
            bail!("unable to find the stream for tile_id = {}", frame_ctx.tile_id);
        };

        self.decoder_request_key_frame(
            stream,
            KeyFrameRequestReason::DecoderRequestedInCallback,
            frame_ctx.rtp_timestamp,
            event_queue,
        )
    }

    fn decoder_request_key_frame(
        &mut self,
        stream: &mut VideoStream,
        key_frame_request_reason: KeyFrameRequestReason,
        requested_key_frame_rtp_timestamp: u32,
        event_queue: &mut EventQueue,
    ) -> anyhow::Result<()> {
        // TODO: Determine conditions for DecoderRequestedRefreshFrame override.
        /*
        let unk3 = unk1 & unk2;
        if unk3 {
            key_frame_request_reason = KeyFrameRequestReason::DecoderRequestedRefreshFrame;
        }
        */

        debug!(?requested_key_frame_rtp_timestamp, %key_frame_request_reason, "Requested key frame");

        let Some(video_packet_buffer) = &mut stream.video_packet_buffer else {
            bail!(
                "video packet buffer is not initialized for tile id = {}",
                stream.tile_id
            );
        };

        video_packet_buffer.need_refresh_frame(true, false, key_frame_request_reason);

        let time_now = self.clock.now_utc();
        self.decoder_needs_refresh(
            event_queue,
            &mut stream.media_session,
            false,
            key_frame_request_reason,
            time_now,
        );

        Ok(())
    }

    fn enqueue_decoded_frame_for_display(
        &mut self,
        decoded_frame: DecodedFrame,
        framebuffer: &mut Framebuffer,
        event_queue: &mut EventQueue,
    ) -> anyhow::Result<()> {
        if 2 <= self.configuration.tiles_per_frame && decoded_frame.frame_data.is_none() {
            trace!(rtp_timestamp=?decoded_frame.frame_ctx.rtp_timestamp,
                request_intra=?decoded_frame.frame_ctx.request_intra,
                show_frame=?decoded_frame.frame_ctx.show_frame,
                tile_id=?decoded_frame.frame_ctx.tile_id,
                "Empty frame from decoder");
            return Ok(());
        }

        self.show_frame(decoded_frame, framebuffer, event_queue)
            .context("failed to show frame")?;

        Ok(())
    }

    fn video_frame_time_in_seconds(&self, scheduled_frame_timestamp: u32) -> Duration {
        if let Some(_vc_media_stream_synchronizer) = &self.vc_media_stream_synchronizer {
            Duration::ZERO
        } else {
            let out = Duration::seconds_f64(
                (f64::from(scheduled_frame_timestamp)
                    + f64::from(self.late_frames_scheduled_count) * RTP_TIMESTAMP_PERIOD)
                    / self.rtp_clock_rate,
            );
            trace!(
                video_frame_time_in_seconds = out.as_seconds_f64(),
                rtp_timestamp = scheduled_frame_timestamp,
                "Video frame time in seconds",
            );
            out
        }
    }

    fn show_frame(
        &mut self,
        decoded_frame: DecodedFrame,
        framebuffer: &mut Framebuffer,
        event_queue: &mut EventQueue,
    ) -> anyhow::Result<()> {
        if decoded_frame.frame_ctx.show_frame {
            if decoded_frame.frame_ctx.can_stop_video_stall {
                self.update_video_stall_status(false);
            }

            self.frames_shown_count += 1;
            self.last_show_frame_timestamp = decoded_frame.frame_ctx.rtp_timestamp;

            let frame_data = decoded_frame.frame_data.context("decoded frame data is missing")?;

            let region = frame_data
                .draw(framebuffer)
                .context("Failed to draw the decoded frame")?;
            debug!(?region, "Updated image");
            event_queue.enqueue(SessionEvent::FramebufferUpdated {
                top: cast_int!(region.top, "VideoReceiver", "decoded frame top")?,
                left: cast_int!(region.left, "VideoReceiver", "decoded frame left")?,
                width: cast_int!(region.width, "VideoReceiver", "decoded frame width")?,
                height: cast_int!(region.height, "VideoReceiver", "decoded frame height")?,
            });

            self.video_player.shown_frame(self.clock.now_utc());
        }

        self.last_success_show_frame_handling_time = Some(self.clock.now_utc());

        let video_frames_expected = self.max_frame_sequence_number - u32::from(self.base_frame_sequence_number) + 1;
        self.video_frame_erasure_count = video_frames_expected.saturating_sub(self.frames_shown_count);

        debug!(video_frame_erasure_count =?self.video_frame_erasure_count, ?video_frames_expected,
            max_frame_sequence_number=?self.max_frame_sequence_number,
            base_frame_sequence_number=?self.base_frame_sequence_number,
            frames_shown_count=?self.frames_shown_count, "Video frame erasure count after showing a frame");

        Ok(())
    }

    fn update_playout_timestamp(&mut self, packet_timestamp: u32, is_packet_valid: bool) {
        // Update playout_rtp_timestamp based on real elapsed time since the first packet.
        let now = self.clock.now_utc();
        if let Some(reference_time) = self.playout_reference_time {
            let elapsed = now - reference_time;
            let elapsed_rtp_ticks = (elapsed.as_seconds_f64() * self.rtp_clock_rate).round();
            // Clamp to [0, u32::MAX]: negative elapsed (clock stepped backward) is treated as 0
            // ticks (playout timestamp does not regress), which is the safe fallback.
            #[expect(
                clippy::as_conversions,
                reason = "saturating float-to-u32 cast; values intentionally clamped to 0 or u32::MAX"
            )]
            let elapsed_rtp_ticks = elapsed_rtp_ticks.clamp(0.0, f64::from(u32::MAX)) as u32;
            self.playout_rtp_timestamp = self.playout_reference_rtp_timestamp.wrapping_add(elapsed_rtp_ticks);
        } else if packet_timestamp != 0 && is_packet_valid {
            // Establish the reference point using the first packet with a valid (non-zero) timestamp.
            // A genuine first packet always carries a non-zero random starting timestamp.
            self.playout_reference_rtp_timestamp = packet_timestamp;
            self.playout_reference_time = Some(now);
            self.playout_rtp_timestamp = packet_timestamp;
        }
    }

    pub(crate) fn reset_session_resolution(&mut self, width: u16, height: u16) -> SessionResult<()> {
        self.video_decoder.reset_target_surface_resolution(width, height)
    }

    #[expect(clippy::unused_self, reason = "TO BE DONE")]
    fn enqueue_frame_to_jitter_buffer(&self, _sample_buffer: &VideoReceiverSampleBuffer) {
        // TODO: Implement as part of jitter logic.
    }
}

#[cfg(feature = "internal")]
#[expect(
    clippy::multiple_inherent_impl,
    reason = "it is fine to have separate impl block for internal feature"
)]
impl<T: HevcVideoDecoder> VideoReceiver<T> {
    #[must_use]
    pub fn with_expected_decoding_order(mut self, expected_decoding_order: u16) -> Self {
        self.expected_decoding_order = expected_decoding_order;
        self
    }

    #[must_use]
    pub fn with_is_expected_decoding_order_valid(mut self, is_expected_decoding_order: bool) -> Self {
        self.is_expected_decoding_order_valid = is_expected_decoding_order;
        self
    }

    #[must_use]
    pub fn with_playout_rtp_timestamp(mut self, playout_rtp_timestamp: u32) -> Self {
        self.playout_rtp_timestamp = playout_rtp_timestamp;
        self
    }

    #[must_use]
    pub fn with_live_playout_timestamp_update(mut self, enabled: bool) -> Self {
        self.live_playout_timestamp_update = enabled;
        self
    }

    #[must_use]
    pub fn with_tile_width(mut self, tile_width: u16) -> Self {
        self.tile_width = tile_width;
        self
    }

    #[must_use]
    pub fn with_tile_height(mut self, tile_height: u16) -> Self {
        self.tile_height = tile_height;
        self
    }

    #[must_use]
    pub fn with_is_format_compatible(mut self, is_format_compatible: bool) -> Self {
        self.is_format_compatible = is_format_compatible;
        self
    }

    #[must_use]
    pub fn with_last_success_show_frame_handling_time(
        mut self,
        last_success_show_frame_handling_time: Option<OffsetDateTime>,
    ) -> Self {
        self.last_success_show_frame_handling_time = last_success_show_frame_handling_time;
        self
    }

    #[must_use]
    pub fn with_last_scheduled_frame_timestamp(mut self, timestamp: u32) -> Self {
        self.last_scheduled_frame_timestamp = timestamp;
        self
    }

    #[must_use]
    pub fn with_enqueue_frames_to_jitter_buffer(mut self, enqueue: bool) -> Self {
        self.enqueue_frames_to_jitter_buffer = enqueue;
        self
    }

    #[must_use]
    pub fn with_current_jitter_buffer_size(mut self, size: u32) -> Self {
        self.current_jitter_buffer_size = size;
        self
    }

    fn stream(&self, ssrc: u32) -> Option<&VideoStream> {
        self.streams.iter().find(|stream| stream.remote_ssrc() == ssrc)
    }

    pub fn media_session(&self, ssrc: u32) -> Option<&AvcMediaSession> {
        Some(&self.stream(ssrc)?.media_session)
    }

    pub fn video_packet_buffer(&self, ssrc: u32) -> Option<&VideoPacketBuffer> {
        self.stream(ssrc)?.video_packet_buffer.as_ref()
    }

    pub fn last_probing_sequence_packet_timestamp(&self) -> u32 {
        self.last_probing_sequence_packet_timestamp
    }

    pub fn last_received_invalid_probing_sequence(&self) -> OffsetDateTime {
        self.last_received_invalid_probing_sequence
    }

    pub fn significant_out_of_order_packet_count(&self) -> usize {
        self.significant_out_of_order_packet_count
    }

    pub fn packet_received(&self) -> usize {
        self.packet_received
    }

    pub fn video_stall_start_time(&self) -> Option<OffsetDateTime> {
        self.video_stall_start_time
    }

    pub fn stall_time_delta(&self) -> Duration {
        self.stall_time_delta
    }

    pub fn stalls_count(&self) -> usize {
        self.stalls_count
    }

    pub fn is_expected_decoding_order_valid(&self) -> bool {
        self.is_expected_decoding_order_valid
    }

    pub fn refresh_frame_count(&self) -> u32 {
        self.refresh_frame_count
    }

    pub fn last_scheduled_frame_timestamp(&self) -> u32 {
        self.last_scheduled_frame_timestamp
    }

    pub fn late_frames_scheduled_count(&self) -> u32 {
        self.late_frames_scheduled_count
    }

    pub fn expected_decoding_order(&self) -> u16 {
        self.expected_decoding_order
    }

    pub fn look_for_frame_erasures(&self) -> bool {
        self.look_for_frame_erasures
    }

    pub fn frame_erasures_count(&self) -> usize {
        self.frame_erasures_count
    }

    pub fn last_frame_sequence_number(&self) -> u16 {
        self.last_frame_sequence_number
    }

    pub fn total_fir_count(&self) -> usize {
        self.total_fir_count
    }

    pub fn current_jitter_buffer_size(&self) -> u32 {
        self.current_jitter_buffer_size
    }

    pub fn previous_jitter_buffer_size(&self) -> u32 {
        self.previous_jitter_buffer_size
    }

    pub fn count_of_jitter_buffer_changes(&self) -> usize {
        self.count_of_jitter_buffer_changes
    }

    pub fn time_weighted_jitter_sum(&self) -> i128 {
        self.time_weighted_jitter_sum
    }

    pub fn time_entering_low_latency(&self) -> Duration {
        self.time_entering_low_latency
    }

    pub fn last_jitter_size_update_time(&self) -> OffsetDateTime {
        self.last_jitter_size_update_time
    }

    /// Simulates that the first frame has been shown at the given time.
    /// This is required for the no-video-display timeout logic to activate.
    pub fn simulate_frame_shown(&mut self, when: OffsetDateTime) {
        self.video_player.shown_frame(when);
    }
}

/// Classifies the type of an HEVC or H.264 RTP payload frame,
/// as determined by [`read_frame_slice`].
///
/// Variants correspond to NAL unit types defined in
/// [ITU-T H.265 §7.4.2](https://www.itu.int/rec/T-REC-H.265) for HEVC,
/// or are Apple-proprietary frame categories (e.g. [`FrameType::ImgDesc`]).
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum FrameType {
    /// Parsing failed or the payload type is unrecognized.
    Error = 0,
    /// HEVC VCL slice NALU (IDR, non-IDR, etc.).
    Slice = 1,
    /// Apple IMGDESC proprietary header (`0xA3 0xC0 0xE6 0x92` magic prefix).
    ImgDesc = 2,
    /// HEVC Sequence Parameter Set (SPS) NALU.
    Sps = 3,
    /// HEVC Picture Parameter Set (PPS) NALU.
    Pps = 4,
    /// HEVC Video Parameter Set (VPS) NALU.
    Vps = 5,
    /// HEVC Fragmentation Unit (FU) NALU.
    Fu = 6,
    /// HEVC Supplemental Enhancement Information (SEI) NALU.
    Sei = 7,
}

/// Determines the [`FrameType`] of an RTP payload and optionally extracts metadata.
///
/// This function mirrors the behavior of AVConference's `ReadFrameSliceHeader` /
/// `VCPReadHEVCHeaders_internal`. It is used for probing-sequence detection
/// (frame types [`FrameType::ImgDesc`], [`FrameType::Sps`], and [`FrameType::Fu`]
/// indicate a probing-sequence packet).
///
/// # Return values by `payload_type`
///
/// | `payload_type` | Possible [`FrameType`] returns |
/// |-----------------|-------------------------------|
/// | 100 (HEVC) | `Sps`, `Pps`, `Vps`, `Fu`, `Sei`, `Slice`, `Error` |
/// | 110, 120, 121 | `Error` |
/// | 123, 127 (H.264) | `Slice` |
/// | Any other | `Error` |
///
/// Regardless of `payload_type`, if the payload starts with the Apple IMGDESC
/// magic bytes (`0xA3 0xC0 0xE6 0x92`), [`FrameType::ImgDesc`] is returned
/// (or [`FrameType::Error`] when the payload is too short to parse).
///
/// # When `metadata_out` is populated (explicitly requested)
///
/// * [`FrameType::ImgDesc`] — [`ReadFrameSliceMetadata::Resolution`] with the
///   image width and height extracted from the IMGDESC header.
/// * [`FrameType::Sps`] — [`ReadFrameSliceMetadata::Resolution`] with the
///   picture dimensions computed from the Sequence Parameter Set.
/// * [`FrameType::Slice`] — [`ReadFrameSliceMetadata::SliceInfo`] with the
///   slice type and segment address parsed from the slice header.
///
/// For all other return values, `metadata_out` is left unchanged.
pub fn read_frame_slice(
    payload_type: u32,
    bytes: &[u8],
    metadata_out: Option<&mut ReadFrameSliceMetadata>,
) -> FrameType {
    if bytes.len() < 4 {
        return FrameType::Error;
    }

    // Apple specific IMGDESC header.
    // NOTE: I have not observed this path being taken in AVConference during an ARD‑AVC session,
    // nor have I been able to verify that it is actually correct.
    if bytes.starts_with(&IMG_DESC_MAGIC_START) {
        return if bytes.len() >= IMG_DESC_PACKET_MIN_SIZE {
            let mut payload = ReadCursor::new(bytes);
            payload.advance(36);
            let width = u32::from(payload.read_u16());
            let height = u32::from(payload.read_u16());

            if let Some(metadata_out) = metadata_out {
                *metadata_out = ReadFrameSliceMetadata::Resolution { width, height };
            }

            FrameType::ImgDesc
        } else {
            warn!("Too little data to parse Apple's IMGDESC");
            FrameType::Error
        };
    }

    match payload_type {
        PAYLOAD_TYPE_HEVC => {
            let frame_type = read_hevc_frame_slice(bytes, metadata_out);
            if [FrameType::Pps, FrameType::Vps, FrameType::Fu].contains(&frame_type) {
                return frame_type;
            }

            // Classify a packet that starts with FRAGMENTATION NALU id
            // as such, even if `read_hevc_frame_slice` returned an error.
            // AVConference does it this way.
            if (bytes[0] & 0x7E) == 98 {
                FrameType::Fu
            } else {
                frame_type
            }
        }
        110 | 120 | 121 => FrameType::Error,
        123 | 127 => {
            warn!("Received H.264 payload for which frame slice parsing is not supported");
            FrameType::Slice
        }
        _ => {
            warn!(%payload_type, "Unexpected payload type when reading frame slice");
            FrameType::Error
        }
    }
}
