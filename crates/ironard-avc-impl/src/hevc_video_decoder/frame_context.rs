use crate::video::sample_buffer::ReferenceFrameForLtrp;

#[derive(Debug, Clone, Copy, Default)]
pub struct FrameContext {
    pub rtp_timestamp: u32,
    pub frame_sequence_number: u16,
    pub frame_decoding_order: u16,
    pub tile_id: u8,
    pub stream_token: u64,
    pub show_frame: bool,
    pub request_intra: bool,
    pub is_decoder_reference_missing_err: bool,
    pub frame_priority: Option<i8>,
    pub can_stop_video_stall: bool,
    pub reference_frame_for_ltr: Option<ReferenceFrameForLtrp>,
    /// HID timestamp.
    ///
    /// In AVConference, this value is stored in decoded pixel buffer attachments.
    pub hid_timestamp: Option<u64>,
    /// Whether the frame is enhanced with machine learning.
    ///
    /// In AVConference, this value is stored in decoded pixel buffer attachments.
    pub frame_ml_enhanced: bool,
}
