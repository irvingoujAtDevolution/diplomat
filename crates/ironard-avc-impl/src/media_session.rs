use core::fmt::Display;

use anyhow::{Context as _, bail};
use bytes::Bytes;
use ironard_avc_pdu::{ntp_time_from_unix, unix_time_from_ntp};
use ironvnc_core::WriteBuf;
use ironvnc_session::{EventQueue, SessionEvent, SessionResult};
use rtc_shared::marshal::{Marshal as _, Unmarshal as _};
use time::OffsetDateTime;
use tracing::{debug, error, info, warn};

use crate::session::ArdAvcEvent;
use crate::utils::extract_rtcp_ssrc;
use crate::{RTP_CLOCK_RATE, SEQUENCE_ID_WRAP_AROUND_THRESHOLD};

const RTCP_FIR_PACKET_TYPE: u8 = 0xC0;
const RTCP_NACK_PACKET_TYPE: u8 = 0xC1;
const RTCP_APP_PACKET_TYPE: u8 = 0xCC;

const RTP_PACKET_HEADER_SIZE: usize = 12;

const RTP_EXTENSION_HEADER_SIZE: usize = RTP_EXTENSION_PROFILE_SIZE + RTP_EXTENSION_SIZE_FIELD_SIZE;

const RTP_EXTENSION_PROFILE_SIZE: usize = 2;
const RTP_EXTENSION_SIZE_FIELD_SIZE: usize = 2;

#[expect(
    clippy::as_conversions,
    reason = "`RTCP_FIR_PACKET_TYPE` fit into u16, but can't make use of u16::from \
        as it's not allowed in const"
)]
const RTCP_FIR_PACKET_HEADER: u16 = 0x8000 | RTCP_FIR_PACKET_TYPE as u16;

#[expect(
    clippy::as_conversions,
    reason = "`RTCP_APP_PACKET_TYPE` fit into u16, but can't make use of u16::from \
        as it's not allowed in const"
)]
const RTCP_APP_PACKET_HEADER: u16 = 0x8000 | RTCP_APP_PACKET_TYPE as u16;

const MAX_RTP_PAYLOAD_SIZE: usize = 0x5C1;

const MICROSECONDS_IN_SECOND: f64 = 1_000_000.0;

const SEQUENCE_NUMBERS_RING_BUFFER: usize = 1024;

/// The type of the Full Intra Request.
#[derive(Debug, Copy, Clone)]
pub enum FullIntraRequestType {
    /// Full IDR frame request.
    FullFrame,
    /// Partial frame refresh request.
    PartialFrame { width: u16, height: u16 },
}

impl FullIntraRequestType {
    /// Returns the number of FIR entries.
    fn fir_entries(&self) -> u16 {
        match self {
            FullIntraRequestType::FullFrame => 0,
            FullIntraRequestType::PartialFrame { .. } => 2,
        }
    }
}

/// Controls which RTCP packet is constructed and sent by [`AvcMediaSession::send_rtcp`].
#[derive(Debug, Copy, Clone)]
pub enum RtcpSendControlParameters {
    /// Receiver Report.
    ReceiverReport,
    /// Full Intra Request.
    FullIntraRequest(FullIntraRequestType),
    LtrpAck {
        ltrp_timestamp: u32,
    },
}

#[derive(Debug, Clone)]
pub struct AvcRtpPacket {
    pub end_of_frame: bool,
    pub ssrc: u32,
    pub payload_type: u32,
    pub sequence_id: u16,
    pub packet_timestamp: u32,
    pub packet_arrival_time: OffsetDateTime,
    pub is_first_packet: bool,
    pub network_packet_size: usize,
    pub is_audio_duplicate: bool,
    pub payload: Bytes,
    pub extension: Bytes,
}

#[derive(Debug, PartialEq)]
pub enum MediaType {
    Audio,
    Video,
}

impl Display for MediaType {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            MediaType::Audio => write!(f, "audio"),
            MediaType::Video => write!(f, "video"),
        }
    }
}

#[derive(Debug)]
struct RtpStats {
    base_rtp_sequence_number: u16,
    last_rtp_sequence_number: u32,
    first_media_sample_with_receive_timestamp: u32,
    first_rtp_local_time: Option<OffsetDateTime>,
    last_media_sample_with_receive_timestamp: u32,
    rtp_timestamp_rate_scale_factor: f64,

    packets_recorded_count: u32,
    kbits_received: usize,

    max_bursty_loss: u32,
    unique_packets_count: u32,

    prev_rtp_offset: u32,
    smoothed_jitter: u32,
    max_jitter: u32,
    average_jitter: f64,
}

impl Default for RtpStats {
    fn default() -> Self {
        Self {
            base_rtp_sequence_number: 0,
            last_rtp_sequence_number: 0,
            first_media_sample_with_receive_timestamp: 0,
            first_rtp_local_time: None,
            last_media_sample_with_receive_timestamp: 0,
            rtp_timestamp_rate_scale_factor: 1.0,

            packets_recorded_count: 0,
            kbits_received: 0,

            max_bursty_loss: 0,
            unique_packets_count: 0,

            prev_rtp_offset: 0,
            smoothed_jitter: 0,
            max_jitter: 0,
            average_jitter: 0.0,
        }
    }
}

#[derive(Debug, Default)]
struct RtcpStats {
    packets_expected_prior: u32,
    packets_count_prior: u32,

    last_sender_report_ntp_time: u64,
    last_media_sample_with_receive_timestamp: u64,
    last_local_time: Option<OffsetDateTime>,
}

pub struct AvcMediaSession {
    peer_ssrc: u32,
    local_ssrc: u32,
    media_type: MediaType,
    is_recv_started: bool,
    rtp_stats: RtpStats,
    rtcp_stats: RtcpStats,
    media_sample_stats: MediaSampleStats,
    sequence_numbers_ring_buffer: [u16; SEQUENCE_NUMBERS_RING_BUFFER],
}

impl AvcMediaSession {
    pub fn new(remote_ssrc: u32, local_ssrc: u32, media_type: MediaType) -> Self {
        Self {
            peer_ssrc: remote_ssrc,
            local_ssrc,
            media_type,
            is_recv_started: false,
            rtp_stats: RtpStats::default(),
            rtcp_stats: RtcpStats::default(),
            media_sample_stats: MediaSampleStats::default(),
            sequence_numbers_ring_buffer: [0; SEQUENCE_NUMBERS_RING_BUFFER],
        }
    }

    #[cfg(feature = "internal")]
    pub fn is_recv_started(&self) -> bool {
        self.is_recv_started
    }

    pub fn remote_ssrc(&self) -> u32 {
        self.peer_ssrc
    }

    pub fn kbits_received(&self) -> usize {
        self.rtp_stats.kbits_received
    }

    pub fn unique_packets_count(&self) -> u32 {
        self.rtp_stats.unique_packets_count
    }

    pub fn max_bursty_loss(&self) -> u32 {
        self.rtp_stats.max_bursty_loss
    }

    pub fn max_jitter(&self) -> u32 {
        self.rtp_stats.max_jitter
    }

    pub fn average_jitter(&self) -> f64 {
        self.rtp_stats.average_jitter
    }

    #[cfg(feature = "internal")]
    pub fn last_rtp_sequence_number(&self) -> u32 {
        self.rtp_stats.last_rtp_sequence_number
    }

    #[cfg(feature = "internal")]
    pub fn last_sender_report_ntp_time(&self) -> u64 {
        self.rtcp_stats.last_sender_report_ntp_time
    }

    #[cfg(feature = "internal")]
    pub fn set_last_sender_report_ntp_time(&mut self, ntp_time: u64) {
        self.rtcp_stats.last_sender_report_ntp_time = ntp_time;
    }

    fn reinit(&mut self, peer_ssrc: u32) {
        self.is_recv_started = false;
        self.peer_ssrc = peer_ssrc;
        self.rtp_stats = RtpStats::default();
        self.rtcp_stats = RtcpStats::default();
        self.media_sample_stats = MediaSampleStats::default();
        self.sequence_numbers_ring_buffer = [0; 1024];
    }

    pub fn process_rtp(
        &mut self,
        packet: Bytes,
        network_packet_size: usize,
        packet_arrival_time: OffsetDateTime,
    ) -> SessionResult<Option<AvcRtpPacket>> {
        let rtp = rtc_rtp::Packet::unmarshal(&mut packet.clone()).context("failed to decode an RTP packet")?;

        // We should extract the extensions bytes if  present, because in ARD-AVC the RTP extension
        // contains custom Apple-specific metadata that is not decoded as per RFC5285,
        // and thus can't be parsed by `rtc_rtp` library.
        let extension = if rtp.header.extension {
            let csrc_count = usize::from(packet[0] & 0x0F);
            let rtp_header_size = RTP_PACKET_HEADER_SIZE + csrc_count * 4;
            if packet.len() < rtp_header_size + RTP_EXTENSION_HEADER_SIZE {
                bail!("RTP packet is too short");
            }
            let extensions_bytes = &packet[rtp_header_size..];

            // The length field in RTP extension header actually means number of words, so
            // we need to multiply the value by 4.
            #[expect(clippy::missing_panics_doc, reason = "the panic is not possible")]
            let extension_payload_bytes = 4 * usize::from(u16::from_be_bytes(
                extensions_bytes[RTP_EXTENSION_PROFILE_SIZE..RTP_EXTENSION_HEADER_SIZE]
                    .try_into()
                    .expect("the slice is exactly 2 bytes long"),
            ));
            let total_extension_bytes = extension_payload_bytes + RTP_EXTENSION_HEADER_SIZE;
            if packet.len() < rtp_header_size + total_extension_bytes {
                bail!("RTP packet is too short");
            }

            Bytes::from(extensions_bytes[..total_extension_bytes].to_vec())
        } else {
            Bytes::new()
        };

        if !self.is_recv_started && rtp.header.sequence_number == 0 {
            warn!("First RTP packet has sequence number 0, ignoring it");
            return Ok(None);
        }

        let reset_media_sample = if self.is_recv_started {
            self.peer_ssrc != rtp.header.ssrc
        } else {
            true
        };

        #[expect(clippy::as_conversions, reason = "cast is explicit to get lower 32 bits")]
        let rtp_media_sample_time_with_receive_timestamp = self
            .media_sample_stats
            .rtp_media_sample_time_with_receive_timestamp(rtp.header.timestamp, reset_media_sample)
            as u32;

        let is_first_packet = if self.is_recv_started && self.peer_ssrc == rtp.header.ssrc {
            false
        } else {
            self.reinit(rtp.header.ssrc);

            self.rtp_stats.base_rtp_sequence_number = rtp.header.sequence_number;
            self.rtp_stats.last_rtp_sequence_number = u32::from(rtp.header.sequence_number);
            self.rtp_stats.first_rtp_local_time = Some(packet_arrival_time);
            self.rtp_stats.first_media_sample_with_receive_timestamp = rtp_media_sample_time_with_receive_timestamp;

            self.is_recv_started = true;
            true
        };

        // Check if we have already received this packet (duplicate).
        let ring_buffer_index = usize::from(rtp.header.sequence_number) % SEQUENCE_NUMBERS_RING_BUFFER;
        let is_duplicate = if self.sequence_numbers_ring_buffer[ring_buffer_index] == rtp.header.sequence_number {
            true
        } else {
            self.sequence_numbers_ring_buffer[ring_buffer_index] = rtp.header.sequence_number;
            self.rtp_stats.unique_packets_count += 1;
            false
        };

        self.validate_packet_loss(&rtp);

        if !is_duplicate {
            self.rtp_stats.packets_recorded_count += 1;
            #[expect(clippy::as_conversions, reason = "cast is explicit to cast f64 <-> usize")]
            {
                self.rtp_stats.kbits_received += ((8 * network_packet_size) as f64 / 1000.0) as usize;
            }
        }

        if rtp.payload.len() > MAX_RTP_PAYLOAD_SIZE {
            warn!(
                rtp_header = ?rtp.header,
                payload_size = rtp.payload.len(),
                "RTP packet payload size exceeds maximum expected size"
            );
            return Ok(None);
        }

        // Updating jitter if not an audio duplicate (video duplicates are allowed).
        // The same way AVConference does it.
        let is_audio_duplicate = is_duplicate && matches!(self.media_type, MediaType::Audio);
        if !is_audio_duplicate
            && rtp_media_sample_time_with_receive_timestamp != self.rtp_stats.last_media_sample_with_receive_timestamp
        {
            self.update_jitter(
                packet_arrival_time,
                rtp_media_sample_time_with_receive_timestamp,
                is_first_packet,
            )?;
        }

        // Saving payload if not an audio duplicate. The same way AVConference does it.
        let (payload, extensions) = if !is_audio_duplicate {
            (rtp.payload, rtp.header.extensions)
        } else {
            Default::default()
        };

        if let Some(ext) = extensions.iter().find(|ext| ext.id != 0) {
            bail!("ARD AVC server sent an RTP packet with extension which have non-zero ID: {ext:?}");
        }

        let rtp_packet = AvcRtpPacket {
            end_of_frame: rtp.header.marker,
            packet_arrival_time,
            payload_type: u32::from(rtp.header.payload_type),
            sequence_id: rtp.header.sequence_number,
            packet_timestamp: rtp_media_sample_time_with_receive_timestamp,
            is_first_packet,
            network_packet_size,
            is_audio_duplicate,
            payload,
            extension,
            ssrc: rtp.header.ssrc,
        };

        Ok(Some(rtp_packet))
    }

    fn update_jitter(
        &mut self,
        packet_arrival_time: OffsetDateTime,
        rtp_media_sample_time_with_receive_timestamp: u32,
        is_first_packet: bool,
    ) -> SessionResult<()> {
        // Jitter calculation requires an RTCP Sender Report to be received with an NTP timestamp.
        // The first RTP packet resets session state, discarding any prior reports.
        // As a result, this function always returns early for the first RTP packet.
        if self.rtcp_stats.last_sender_report_ntp_time == 0 {
            return Ok(());
        }

        let last_sender_report_rtp_ntp_time = unix_time_from_ntp(self.rtcp_stats.last_sender_report_ntp_time)
            .context("failed to get last sender report as NTP time")?;
        let first_media_sample_with_receive_timestamp =
            f64::from(self.rtp_stats.first_media_sample_with_receive_timestamp);

        #[expect(clippy::as_conversions, reason = "cast is explicit to follow AVConference logic")]
        let predicted_rtp_time = (first_media_sample_with_receive_timestamp
            + RTP_CLOCK_RATE
                * (packet_arrival_time - last_sender_report_rtp_ntp_time).as_seconds_f64()
                * MICROSECONDS_IN_SECOND) as u32;
        let rtp_offset = predicted_rtp_time - rtp_media_sample_time_with_receive_timestamp;

        let jitter_impulse = if is_first_packet {
            0
        } else {
            self.rtp_stats.prev_rtp_offset.abs_diff(rtp_offset)
        };
        self.rtp_stats.prev_rtp_offset = rtp_offset;
        self.rtp_stats.smoothed_jitter =
            jitter_impulse + self.rtp_stats.smoothed_jitter - ((self.rtp_stats.smoothed_jitter + 8) >> 4);
        self.rtp_stats.last_media_sample_with_receive_timestamp = rtp_media_sample_time_with_receive_timestamp;
        let unique_packets_count = f64::from(self.rtp_stats.unique_packets_count);

        let current_jitter = self.rtp_stats.smoothed_jitter >> 4;
        self.rtp_stats.average_jitter = (f64::from(current_jitter)
            + self.rtp_stats.average_jitter * (unique_packets_count - 1.0))
            / unique_packets_count;
        self.rtp_stats.max_jitter = self.rtp_stats.max_jitter.max(current_jitter);

        Ok(())
    }

    fn validate_packet_loss(&mut self, rtp: &rtc_rtp::Packet) {
        let last_rtp_sequence_number = self.rtp_stats.last_rtp_sequence_number;
        #[expect(clippy::as_conversions, reason = "cast is explicit to get lower 16 bits")]
        let last_rtp_sequence_number_u16 = last_rtp_sequence_number as u16;
        if rtp.header.sequence_number == last_rtp_sequence_number_u16
            || (rtp.header.sequence_number.wrapping_sub(last_rtp_sequence_number_u16))
                > SEQUENCE_ID_WRAP_AROUND_THRESHOLD - 2
        {
            // Detect if it's small out of order or duplicate packet. Don't include it in loss statistics.
            if last_rtp_sequence_number_u16 - rtp.header.sequence_number > 0x33 {
                warn!(
                    "Large jump back in sequence number! LastSeq: {last_rtp_sequence_number}, current: {}",
                    rtp.header.sequence_number
                );
            }
        } else {
            // Detect if RTP sequence number has wrapped around
            // (the last packet was near 0xFFFF and the current is near 0x0000).
            let mut base = self.rtp_stats.last_rtp_sequence_number + 0x10000;
            if rtp.header.sequence_number >= last_rtp_sequence_number_u16 {
                base = self.rtp_stats.last_rtp_sequence_number;
            };
            self.rtp_stats.last_rtp_sequence_number = (base & 0xFFFF_0000) + u32::from(rtp.header.sequence_number);

            // Detected packets lost.
            if rtp.header.sequence_number.wrapping_sub(last_rtp_sequence_number_u16) > 2 {
                let ids_diff = rtp.header.sequence_number.wrapping_sub(last_rtp_sequence_number_u16);
                let lost_packets_count = ids_diff - 1;

                warn!("{} {} packets lost", lost_packets_count, self.media_type);

                if lost_packets_count > 0x5DC {
                    error!(
                        "Big jump is sequence number! LastSeq: {last_rtp_sequence_number_u16}, current: {}",
                        rtp.header.sequence_number
                    );
                }

                self.rtp_stats.max_bursty_loss = self.rtp_stats.max_bursty_loss.max(u32::from(lost_packets_count));
            }
        }
    }

    pub(crate) fn process_rtcp(
        &mut self,
        session_event_queue: &mut EventQueue,
        mut packet: Bytes,
        arrival_time: OffsetDateTime,
    ) -> SessionResult<()> {
        let packet_ssrc = extract_rtcp_ssrc(&packet).context("failed to extract SSRC from an RTCP packet")?;

        // Ensure the RTCP packet belongs to the current media session.
        // If the SSRC does not match, this indicates that caller selected the wrong session.
        if packet_ssrc != self.peer_ssrc {
            bail!(
                "RTCP packet SSRC ({:?}) does not match the media session SSRC ({:?})",
                packet_ssrc,
                self.peer_ssrc
            );
        }

        let rtcp_packets = rtc_rtcp::packet::unmarshal(&mut packet).context("failed to decode an RTCP packet")?;

        for rtcp in &rtcp_packets {
            let header = rtcp.header();
            match header.packet_type {
                rtc_rtcp::header::PacketType::SenderReport => {
                    let sender_report = rtcp
                        .as_any()
                        .downcast_ref::<rtc_rtcp::sender_report::SenderReport>()
                        .expect("message is SenderReport");

                    info!(?sender_report);

                    self.rtcp_stats.last_sender_report_ntp_time = sender_report.ntp_time;
                    self.rtcp_stats.last_local_time = Some(arrival_time);

                    let rtp_timestamp = self
                        .media_sample_stats
                        .rtp_media_sample_time_with_receive_timestamp(sender_report.rtp_time, true);
                    self.rtcp_stats.last_media_sample_with_receive_timestamp = rtp_timestamp;

                    let _unix_time = unix_time_from_ntp(sender_report.ntp_time);
                    let _rtp_time_stamp = rtp_timestamp;
                    // TODO: call video and audio synchronization to update NTP time
                }
                rtc_rtcp::header::PacketType::ReceiverReport => {
                    // AVConference only parses the message, and don't handle it in any way.
                    // We can safely ignore it since we're always the receiver of data
                    // and can't receive this message.
                }
                rtc_rtcp::header::PacketType::SourceDescription => {
                    // AVConference only parses the message and doesn't handle it in any way.

                    let source_description = rtcp
                        .as_any()
                        .downcast_ref::<rtc_rtcp::source_description::SourceDescription>()
                        .expect("message is SourceDescription");

                    debug!(?source_description, "ARD AVC {} source description", self.media_type);
                }
                rtc_rtcp::header::PacketType::Goodbye => {
                    let goodbye = rtcp
                        .as_any()
                        .downcast_ref::<rtc_rtcp::goodbye::Goodbye>()
                        .expect("message is Goodbye");

                    debug!(?goodbye, "received BYE message for {}", self.media_type);

                    session_event_queue.enqueue(SessionEvent::Custom(ironvnc_session::Extension::new(
                        ArdAvcEvent::ArdAvcSessionClosed,
                    )));
                }
                rtc_rtcp::header::PacketType::ApplicationDefined => {
                    // AVConference has specific logic for this packet, but
                    // in the ARD AVC session the packet is never received.
                    warn!(
                        ?rtcp,
                        "received RTCP Application Defined packet for {} session", self.media_type
                    );
                }
                rtc_rtcp::header::PacketType::TransportSpecificFeedback => {
                    // AVConference has specific logic for this packet, but
                    // in ARD AVC session the packet is never received.
                    warn!(
                        ?rtcp,
                        "received RTCP Transport Specific Feedback packet for {} session", self.media_type
                    );
                }
                rtc_rtcp::header::PacketType::PayloadSpecificFeedback => {
                    // AVConference has specific logic for this packet, but
                    // in ARD AVC session the packet is never received.
                    warn!(
                        ?rtcp,
                        "received RTCP Payload Specific Feedback packet for {} session", self.media_type
                    );
                }
                rtc_rtcp::header::PacketType::ExtendedReport => {
                    // AVConference only parses the message and doesn't handle it in any way.
                }
                rtc_rtcp::header::PacketType::Unsupported => {
                    let raw_packet = rtcp
                        .as_any()
                        .downcast_ref::<rtc_rtcp::raw_packet::RawPacket>()
                        .expect("message is RawPacket");
                    let packet_type = raw_packet.0[1]; // skip RTCP version, padding, count.
                    // AVConference has specific logic for LTRP and NACK packets, but
                    // in the ARD AVC session, the packet is never received.
                    match packet_type {
                        x if x == RTCP_FIR_PACKET_TYPE => {
                            warn!(
                                ?rtcp,
                                "Received RTCP Long-Term Reference Frame request for {} session", self.media_type
                            );
                        }
                        x if x == RTCP_NACK_PACKET_TYPE => {
                            warn!(
                                ?rtcp,
                                "Received RTCP Negative Acknowledgements for {} session", self.media_type
                            );
                        }
                        _ => {
                            warn!(?rtcp, "Unknown RTCP packet");
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Constructs the RTCP packet and sends it to the server.
    ///
    /// # Arguments
    ///
    /// * `rtcp_send_control_parameters` - Controls which RTCP packet is constructed and sent.
    /// * `session_event_queue` - The event queue to which session events (e.g., RTCP send events) can be enqueued.
    ///
    /// # Errors
    ///
    /// Returns an error if the RTCP packet construction fails.
    pub fn send_rtcp(
        &mut self,
        session_event_queue: &mut EventQueue,
        rtcp_send_control_parameters: RtcpSendControlParameters,
    ) -> SessionResult<()> {
        let rtcp_packet = match rtcp_send_control_parameters {
            RtcpSendControlParameters::ReceiverReport => self.construct_receiver_report_compound()?,
            RtcpSendControlParameters::FullIntraRequest(fir) => self.construct_fir(fir),
            RtcpSendControlParameters::LtrpAck {
                ltrp_timestamp: ltr_timestamp,
            } => self.construct_application_defined_ltrp_ack(ltr_timestamp),
        };

        let avc_event = match self.media_type {
            MediaType::Video => ArdAvcEvent::ArdAvcVideoRtcpResponse(rtcp_packet),
            _ => bail!("RTCP reports are not yet supported for audio session"),
        };

        session_event_queue.enqueue(SessionEvent::Custom(ironvnc_session::Extension::new(avc_event)));

        Ok(())
    }

    /// Constructs the RTCP compound packet containing the Receiver Report followed by the Source Description packet.
    fn construct_receiver_report_compound(&mut self) -> SessionResult<Vec<u8>> {
        let source_description = rtc_rtcp::source_description::SourceDescription {
            chunks: vec![rtc_rtcp::source_description::SourceDescriptionChunk {
                source: self.local_ssrc,
                items: vec![rtc_rtcp::source_description::SourceDescriptionItem {
                    sdes_type: rtc_rtcp::source_description::SdesType::SdesCname,
                    // AVConference sends an empty CNAME.
                    // It likely uses CNAME only in multi-user RTP sessions to distinguish participants.
                    // We don't support such sessions.
                    text: Bytes::new(),
                }],
            }],
        };

        let compound_packet = rtc_rtcp::compound_packet::CompoundPacket(vec![
            Box::new(self.construct_receiver_report()?),
            Box::new(source_description),
        ]);

        Ok(compound_packet
            .marshal()
            .context("failed to marshal the RTCP compound packet")?
            .to_vec())
    }

    /// Constructs the RTCP Full Intra Request.
    fn construct_fir(&mut self, fir: FullIntraRequestType) -> Vec<u8> {
        // RTCP length field = (total 32-bit words in packet) - 1.
        let rtcp_length_field = fir.fir_entries().div_ceil(2) + 1 /* local_ssrc */;

        let mut packet_buf = WriteBuf::new();

        packet_buf.write_u16_be(RTCP_FIR_PACKET_HEADER);
        packet_buf.write_u16_be(rtcp_length_field);
        packet_buf.write_u32_be(self.local_ssrc);

        if let FullIntraRequestType::PartialFrame { width, height } = fir {
            packet_buf.write_u16_be(width);
            packet_buf.write_u16_be(height);
        }

        packet_buf.into_inner()
    }

    /// Constructs the RTCP Application-Defined LTRP ACK packet.
    ///
    /// This is a proprietary Apple ARD packet type used to acknowledge
    /// receipt of a Long-Term Reference Picture (LTRP).
    fn construct_application_defined_ltrp_ack(&mut self, ltr_timestamp: u32) -> Vec<u8> {
        // RTCP length field = (total 32-bit words in packet) - 1.
        // Packet layout: header(2) + length(2) + ssrc(4) + magic(4) + ltr_timestamp(4) = 16 bytes = 4 words.
        const RTCP_LTRP_ACK_LENGTH: u16 = 3; /* 4 words - 1 */

        let mut packet_buf = WriteBuf::new();

        packet_buf.write_u16_be(RTCP_APP_PACKET_HEADER); // V=2, P=0, subtype=0, PT=0xCC
        packet_buf.write_u16_be(RTCP_LTRP_ACK_LENGTH);
        packet_buf.write_u32_be(self.local_ssrc); // Sender SSRC
        packet_buf.write_u32_be(5); // Application defined ID for LTRP ACK.
        packet_buf.write_u32_be(ltr_timestamp); // LTR picture timestamp

        packet_buf.into_inner()
    }

    /// Constructs the RTCP Receiver Report.
    fn construct_receiver_report(&mut self) -> SessionResult<rtc_rtcp::receiver_report::ReceiverReport> {
        const MAX_24_BIT_SIGNED: u32 = 0x7FFFFF;
        let handle_24_bit_wraparound = |packets_expected: u32, packets_count: u32| {
            // Handle 24-bit number wraparound.
            let packets_lost = i64::from(packets_expected) - i64::from(packets_count) + (1 << 24);
            #[expect(
                clippy::as_conversions,
                reason = "the max value of `packets_lost` is (1 << 24) - 1, which fits into u32"
            )]
            let packets_lost = packets_lost as u32;
            packets_lost
        };

        let packets_expected =
            self.rtp_stats.last_rtp_sequence_number - u32::from(self.rtp_stats.base_rtp_sequence_number) + 1;

        // According to [RFC 3550, Appendix A.3], the number of received packets is simply the
        // count of packets as they arrive, including any late or duplicate packets.
        //
        // However, AVConference calculates packet loss based on the `unique` packets count.
        // This does not comply with the RFC specification.
        //
        // To remain compatible with AVConference behavior, we intentionally follow the same approach here
        // and use the unique packets count.
        let packets_count = self.rtp_stats.unique_packets_count;

        let mut packets_lost = match packets_expected.checked_sub(packets_count) {
            Some(diff) => diff,
            None => handle_24_bit_wraparound(packets_expected, packets_count),
        };
        packets_lost = packets_lost.clamp(0, MAX_24_BIT_SIGNED);

        let packets_expected_interval = packets_expected - self.rtcp_stats.packets_expected_prior;
        let packets_lost_interval =
            match packets_expected_interval.checked_sub(packets_count - self.rtcp_stats.packets_count_prior) {
                Some(diff) => diff,
                None => handle_24_bit_wraparound(
                    packets_expected_interval,
                    packets_count - self.rtcp_stats.packets_count_prior,
                ),
            };

        self.rtcp_stats.packets_expected_prior = packets_expected;
        self.rtcp_stats.packets_count_prior = packets_count;

        let fraction = if packets_expected_interval == 0 || packets_lost_interval == 0 {
            0
        } else {
            #[expect(
                clippy::as_conversions,
                reason = "`packets_lost_interval` < `packets_expected_interval`,\
             so `(packets_lost_interval << 8) / packets_expected_interval` < 256 and fits into u8"
            )]
            let fraction = ((packets_lost_interval << 8) / packets_expected_interval) as u8;
            fraction
        };

        let delay_since_last_sender_report = if let Some(last_local_time) = self.rtcp_stats.last_local_time {
            let now_ntp_time =
                ntp_time_from_unix(OffsetDateTime::now_utc()).context("failed to convert current time to NTP time")?;
            let last_local_time_ntp =
                ntp_time_from_unix(last_local_time).context("failed to convert last sender report time to NTP time")?;
            now_ntp_time - last_local_time_ntp
        } else {
            0
        };

        let reception_report = rtc_rtcp::reception_report::ReceptionReport {
            ssrc: self.peer_ssrc,
            fraction_lost: fraction,
            total_lost: packets_lost,
            last_sequence_number: self.rtp_stats.last_rtp_sequence_number,
            #[expect(
                clippy::as_conversions,
                reason = "cast is explicit because there is no other way to convert f64 to u32"
            )]
            jitter: (f64::from(self.rtp_stats.smoothed_jitter) * self.rtp_stats.rtp_timestamp_rate_scale_factor) as u32,
            last_sender_report: ntp_to_middle_32(self.rtcp_stats.last_sender_report_ntp_time),
            delay: ntp_to_middle_32(delay_since_last_sender_report),
        };

        Ok(rtc_rtcp::receiver_report::ReceiverReport {
            ssrc: self.local_ssrc,
            reports: vec![reception_report],
            profile_extensions: Bytes::new(),
        })
    }
}

#[derive(Default)]
struct MediaSampleStats {
    rtp_ext_last: u64,
    rtp_ext_anchor: u64,
    media_base_time: u64,
    media_last_time: u64,
    recv_timestamp_mode: u8,
}

impl MediaSampleStats {
    fn rtp_media_sample_time_with_receive_timestamp(&mut self, rtp: u32, reset: bool) -> u64 {
        if reset {
            self.rtp_ext_last = u64::from(rtp);
            self.rtp_ext_anchor = 0;
            self.media_base_time = 0;
            self.media_last_time = 0;
        } else {
            let last = self.rtp_ext_last;
            let epoch_same = last & 0xFFFFFFFF00000000;
            let epoch_prev = epoch_same.wrapping_sub(1 << 32);
            #[expect(clippy::as_conversions, reason = "explicit truncate is intended")]
            let last32 = last as u32;

            let epoch_candidate = if (i64::from(rtp) - i64::from(last32)) < 0 {
                epoch_same
            } else if i64::from(last32) - i64::from(rtp) < 0 {
                epoch_prev
            } else {
                epoch_same
            };

            self.rtp_ext_last = epoch_candidate + u64::from(rtp);
        }

        let mut delta = self.rtp_ext_last - self.rtp_ext_anchor;
        match self.recv_timestamp_mode {
            0 => {}
            1 => delta >>= 1,
            n @ 2 | n @ 7.. => {
                warn!("{n} recv timestamp mode is not supported");
            }
            3 => delta += delta / 3,
            4 => delta <<= 1,
            5 => delta += delta >> 1,
            6 => delta *= 3,
        }

        self.media_base_time = self.media_last_time + delta;
        self.media_base_time
    }
}

#[expect(clippy::as_conversions, reason = "truncating on purpose")]
fn ntp_to_middle_32(ntp: u64) -> u32 {
    (ntp >> 16) as u32
}
