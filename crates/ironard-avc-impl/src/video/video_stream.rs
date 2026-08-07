use crate::media_session::{AvcMediaSession, MediaType};
use crate::video::video_packet_buffer::VideoPacketBuffer;

/// Holds the per-tile state for a single RTP source in an ARD AVC session.
///
/// In ARD AVC, each video frame may be split into tiles, each transmitted as a separate RTP source
/// with its own SSRC. [`VideoStream`] groups the state that belongs to one such tile.
pub(super) struct VideoStream {
    /// Media session used for RTP/RTCP state tracking and sending RTCP packets.
    pub(super) media_session: AvcMediaSession,
    /// Buffer that accumulates parity packets into frames and schedules them
    /// for assembly once complete.
    pub(super) video_packet_buffer: Option<VideoPacketBuffer>,
    /// Tile id of this stream.
    pub(super) tile_id: u8,
    pub(super) ltrp_enabled: bool,
    pub(super) rtcp_app_ltrp_ack_send_count: u32,
}

impl VideoStream {
    pub(super) fn new(remote_ssrc: u32, local_ssrc: u32, tile_id: u8, ltrp_enabled: bool) -> Self {
        Self {
            media_session: AvcMediaSession::new(remote_ssrc, local_ssrc, MediaType::Video),
            video_packet_buffer: None,
            tile_id,
            ltrp_enabled,
            rtcp_app_ltrp_ack_send_count: 0,
        }
    }

    pub(super) fn remote_ssrc(&self) -> u32 {
        self.media_session.remote_ssrc()
    }
}
