#![cfg_attr(doc, doc = include_str!("../README.md"))]

mod clock;
mod hevc_video_decoder;
mod media_session;
mod media_stream_negotiation;
mod session;
mod utils;
mod video;

pub use session::{
    ArdAvcEvent, ArdAvcMessage, ArdAvcNewAudioPacketAction, ArdAvcNewVideoPacketAction, ArdAvcPreset, ArdAvcSessionOpen,
};

cfg_select! {
    feature = "internal" => {
        pub use clock::Clock;
        pub use hevc_video_decoder::decoded_frame::DecodedFrame;
        pub use hevc_video_decoder::frame_context::FrameContext;
        pub use hevc_video_decoder::negotiation_string::HevcNegotiationString;
        pub use hevc_video_decoder::{HevcVideoDecoder, VideoDecoderConfig, create_hevc_video_decoder};
        pub use media_session::{
            AvcMediaSession, AvcRtpPacket, FullIntraRequestType, MediaType, RtcpSendControlParameters,
        };
        pub use media_stream_negotiation::{MediaStreamOffer, make_audio_offer, make_video_offer, media_stream};
        pub use session::ArdAvcVideoSession;
        pub use video::bursty_loss_stats::{BurstyLossStatisticHistoryEntry, BurstyLossStatistics};
        pub use video::frame::{Frame, ParityPacket, add_frame_to_buffer_in_order};
        pub use video::hevc::{
            PPS_CACHE, PpsCacheEntry, ProcessedHevcPacketOutcome, ReadFrameSliceMetadata, SPS_CACHE, SpsCacheEntry,
            read_hevc_frame_slice, rtp_process_hevc_packet,
        };
        pub use video::key_frame_request_reason::KeyFrameRequestReason;
        pub use video::pps::{MAX_PPS_COUNT, Pps};
        pub use video::sample_buffer::{
            HasReceivedIntraFrame, PayloadRange, ReferenceFrameForLtrp, VideoReceiverSampleBuffer,
        };
        pub use video::slice::{Slice, SliceType};
        pub use video::sps::{ConformanceWindow, MAX_SPS_COUNT, ProfileTierLevel, Sps, SubLayer, SubLayerOrderingInfo};
        pub use video::video_handle::{FrameType, IMG_DESC_MAGIC_START, VideoReceiver, read_frame_slice};
        pub use video::video_packet_buffer::{BURSTY_STATISTICS_MASK, GetNextFrameResult, VideoPacketBuffer};
    }
    _ => {}
}

/// RTP clock rate for the ARD AVC protocol, in Hz.
///
/// Apple Remote Desktop uses a 24 kHz RTP clock for its AVC video stream,
/// which differs from the 90 kHz clock mandated by RFC 6184 for standard H.264 RTP.
/// This constant is used to convert RTP timestamps to wall-clock seconds.
pub const RTP_CLOCK_RATE: f64 = 24000.0;

/// Exclusive upper bound for wrapping sequence number comparisons (half of the `u16` range).
///
/// When comparing two sequence numbers via `a.wrapping_sub(b) < SEQUENCE_ID_WRAP_AROUND_THRESHOLD`,
/// a nonzero result below this threshold indicates that `a` is ahead of (newer than) `b`.
/// A zero result indicates equality, while a result exactly at the threshold has undefined
/// ordering under [RFC 1982].
///
/// [RFC 1982]: https://www.rfc-editor.org/rfc/rfc1982
pub const SEQUENCE_ID_WRAP_AROUND_THRESHOLD: u16 = 0x8000;

/// Exclusive upper bound for wrapping RTP timestamp comparisons (half of the `u32` range).
///
/// When comparing two timestamps via `a.wrapping_sub(b) < TIMESTAMP_WRAP_AROUND_THRESHOLD`,
/// a nonzero result below this threshold indicates that `a` is ahead of (newer than) `b`.
/// A zero result indicates equality, while a result exactly at the threshold has undefined
/// ordering under [RFC 1982].
///
/// [RFC 1982]: https://www.rfc-editor.org/rfc/rfc1982
pub const TIMESTAMP_WRAP_AROUND_THRESHOLD: u32 = 0x8000_0000;

/// Half of the `u16` range minus one, used as the threshold for wrapping decoding-order
/// comparisons.
///
/// When comparing two decoding orders via `a.wrapping_sub(b) < DECODING_ORDER_WRAP_AROUND_THRESHOLD`,
/// a nonzero result below this threshold indicates that `a` is ahead of (newer than) `b`.
/// A zero result indicates equality, while a result exactly at the threshold has undefined
/// ordering under [RFC 1982].
/// This follows the same serial number arithmetic convention as [`SEQUENCE_ID_WRAP_AROUND_THRESHOLD`],
/// but with a slightly tighter bound (`0x7FFF` instead of `0x8000`), matching the original
/// application behavior.
pub const DECODING_ORDER_WRAP_AROUND_THRESHOLD: u16 = 0x7FFF;
