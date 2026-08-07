use time::Duration;

use crate::hevc_video_decoder::frame_context::FrameContext;
use crate::hevc_video_decoder::pixel_buffer::PixelBuffer;

#[derive(Default)]
pub struct DecodedFrame {
    pub frame_data: Option<Box<dyn PixelBuffer>>,
    pub frame_ctx: FrameContext,
    /// Relative media time of this frame. The correct usage is comparing with other frame presentation time:
    /// the one with smaller presentation time has to be shown earlier.
    /// Use an anchor time of session or decoder start to map it real time.
    pub presentation_timestamp: Duration,
}

impl DecodedFrame {
    #[cfg_attr(not(target_os = "macos"), expect(dead_code))]
    pub(crate) fn new(
        frame_data: Option<Box<dyn PixelBuffer>>,
        frame_ctx: FrameContext,
        presentation_timestamp: Duration,
    ) -> Self {
        Self {
            frame_data,
            frame_ctx,
            presentation_timestamp,
        }
    }
}
