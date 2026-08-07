use core::fmt::Display;

/// Reason for issuing a Full Intra Request (FIR).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum KeyFrameRequestReason {
    /// A slice NAL unit's reported size is invalid (e.g. zero or exceeds the
    /// remaining payload), making AVCC framing impossible.
    BadSliceSize,
    /// No image description (IMGDESC) or Sequence Parameter Set (SPS) has been
    /// received yet, so the decoder cannot be initialized.
    NeedImageDescription,
    /// The slice layout of the incoming frame does not match the previously
    /// established layout, and no new image description accompanied the change.
    SlicesDontMatchWithoutNewImageDescription,
    /// The decoder required a refresh (intra) frame to resynchronize, but the
    /// assembled frame is not one.
    NeededRefreshFrameButThisIsNotOne,
    /// Packet loss was detected before this frame, and the frame is not a
    /// refresh frame that could let the decoder recover.
    PrecedingLossButNotRefreshFrame,
    /// HEVC RTP packet processing failed (e.g. malformed NAL unit header or
    /// unsupported fragmentation mode).
    RTPProcessPacketFailed,
    /// One or more RTP packets in the middle of the frame are missing,
    /// producing a gap in the payload that cannot be concealed.
    LossInMiddleOfFrame,
    /// The last parity packet of the frame did not carry the end-of-frame
    /// marker, indicating truncation or misordering.
    FrameDidNotEndWithEndOfFramePacket,
    /// The first slice of the frame has a non-zero segment address
    /// (macroblock / CTU offset), which violates the expected layout.
    NonZeroMacroblockOnFirstSlice,
    /// The number of slices in the frame exceeds the maximum supported limit
    /// (`MAX_SLICES`).
    TooManySlices,
    /// A parity packet's RTP payload is empty, so no useful data can be
    /// extracted.
    BadBuffer,
    /// The decoder has flagged itself as out-of-sync and the current frame is
    /// not a refresh frame that would allow recovery.
    DecoderRequested,
    /// The expected decoding order tracked by the session is not yet valid,
    /// so the incoming sub-frame cannot be processed safely.
    DecoderRequestedInCallback,
    CompressedFrameCreationFailed,
    ExpectedDecodingOrderIsInvalid,
    /// The decoding order of the incoming frame does not match the expected
    /// next value, indicating a gap or jump in the stream.
    FrameDecodingOrderIsOutOfOrder,
    /// A sub-frame (tile) was entirely lost — none of its packets arrived.
    FullSubframeLost,
    DecoderRequestedRefreshFrame,
    /// No video frame has been successfully displayed within the expected
    /// timeout period.
    NoVideoDisplay,
    /// The fake AVCC framing padding is larger than allowed.
    /// Not present in AVConference.
    TooBigFakeAVCCFraming,
    /// The AVCC framing length field exceeds the platform's addressable size.
    /// Not present in AVConference.
    AVCCFramingTooBig,
    /// A Group-of-Blocks (GOB) entry has an incorrect payload offset in the
    /// AVCC framing table.
    /// Not present in AVConference.
    IncorrectPayloadOffsetOfGob,
    /// The remaining payload is too short to apply the AVCC framing patch.
    /// Not present in AVConference.
    PayloadTooShortToPatchAVCCFraming,
}

impl KeyFrameRequestReason {
    pub(super) fn is_decoder_out_of_sync(&self) -> bool {
        matches!(
            self,
            KeyFrameRequestReason::DecoderRequested
                | KeyFrameRequestReason::DecoderRequestedRefreshFrame
                | KeyFrameRequestReason::DecoderRequestedInCallback
        )
    }
}

impl Display for KeyFrameRequestReason {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            KeyFrameRequestReason::BadSliceSize => write!(f, "bad slice size in AVCC framing"),
            KeyFrameRequestReason::NeedImageDescription => write!(f, "no image description (IMGDESC/SPS) received yet"),
            KeyFrameRequestReason::SlicesDontMatchWithoutNewImageDescription => {
                write!(f, "slice layout changed without a new image description")
            }
            KeyFrameRequestReason::NeededRefreshFrameButThisIsNotOne => {
                write!(f, "refresh frame required but not received")
            }
            KeyFrameRequestReason::PrecedingLossButNotRefreshFrame => {
                write!(f, "packet loss detected but frame is not a refresh frame")
            }
            KeyFrameRequestReason::RTPProcessPacketFailed => write!(f, "RTP HEVC packet processing failed"),
            KeyFrameRequestReason::LossInMiddleOfFrame => write!(f, "packet loss in the middle of a frame"),
            KeyFrameRequestReason::FrameDidNotEndWithEndOfFramePacket => {
                write!(f, "frame did not end with an end-of-frame packet")
            }
            KeyFrameRequestReason::NonZeroMacroblockOnFirstSlice => {
                write!(f, "first slice has non-zero segment address")
            }
            KeyFrameRequestReason::TooManySlices => write!(f, "too many slices (exceeded MAX_SLICES)"),
            KeyFrameRequestReason::BadBuffer => write!(f, "parity packet has empty RTP payload"),
            KeyFrameRequestReason::DecoderRequested => {
                write!(f, "decoder is out of sync while receiving a non-refresh frame")
            }
            KeyFrameRequestReason::FullSubframeLost => write!(f, "full subframe was lost"),
            KeyFrameRequestReason::NoVideoDisplay => write!(f, "no video displayed timeout"),
            KeyFrameRequestReason::TooBigFakeAVCCFraming => write!(f, "fake AVCC framing padding too large"),
            KeyFrameRequestReason::AVCCFramingTooBig => write!(f, "AVCC framing length exceeds platform address size"),
            KeyFrameRequestReason::IncorrectPayloadOffsetOfGob => {
                write!(f, "incorrect payload offset of GOB in AVCC framing")
            }
            KeyFrameRequestReason::PayloadTooShortToPatchAVCCFraming => {
                write!(f, "payload too short to patch AVCC framing")
            }
            KeyFrameRequestReason::CompressedFrameCreationFailed => {
                write!(f, "compressed frame creation failed")
            }
            KeyFrameRequestReason::ExpectedDecodingOrderIsInvalid => {
                write!(f, "expected decoding order is invalid")
            }
            KeyFrameRequestReason::FrameDecodingOrderIsOutOfOrder => {
                write!(f, "frame decoding order is out of order")
            }
            KeyFrameRequestReason::DecoderRequestedInCallback => {
                write!(f, "decoder requested refresh frame during callback")
            }
            KeyFrameRequestReason::DecoderRequestedRefreshFrame => {
                write!(f, "decoder requested refresh frame")
            }
        }
    }
}

impl core::error::Error for KeyFrameRequestReason {}
