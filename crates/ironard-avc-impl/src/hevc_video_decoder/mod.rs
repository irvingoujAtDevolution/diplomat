use decoded_frame::DecodedFrame;
use ironard_avc_pdu::TilesPerFrame;
use ironvnc_graphics::PixelLayout;
use ironvnc_session::SessionResult;
use time::Duration;

use crate::hevc_video_decoder::frame_context::FrameContext;

cfg_select! {
    target_os = "macos" => {
        use macos::decoder::HevcVideoDecoderMacos;
        mod macos;
    }
    _ => {}
}
pub(crate) mod decoded_frame;
pub(crate) mod frame_context;
pub(crate) mod negotiation_string;
pub(crate) mod pixel_buffer;

pub trait HevcVideoDecoder: Send + Sync {
    type SampleBuffer: Send;

    fn new_format_sps_pps(&mut self, vps: Vec<u8>, sps: Vec<u8>, pps: Vec<u8>);

    fn create_sample_buffer(
        &mut self,
        data_slices: &mut [Vec<u8>],
        presentation_time: Duration,
    ) -> SessionResult<Self::SampleBuffer>;
    /// Decodes the frame from the provided elementary stream and presentation time.
    ///
    /// **Note**: provided elementary stream MUST contain exactly one frame (frame may contain multiple NALUs).
    fn decode(&mut self, sample_buffer: Self::SampleBuffer, frame_context: FrameContext)
    -> SessionResult<DecodedFrame>;
    /// Reset the target surface (output window) resolution.
    ///
    /// After this call, the decoder will produce frames scaled to the new `width` × `height`
    /// dimensions on the next decode cycle. This does not affect the resolution of the
    /// encoded HEVC bitstream.
    fn reset_target_surface_resolution(&mut self, width: u16, height: u16) -> SessionResult<()>;
    /// Returns whether the current sub-frame is the last one for the frame.
    fn is_last_sub_frame(&self, frame_payload: usize, tile_id: u8) -> bool;
}

/// Configuration parameters for the HEVC video decoder.
#[derive(Debug)]
pub struct VideoDecoderConfig {
    /// Number of tiles per frame, as negotiated during the ARD AVC handshake.
    pub tiles_per_frame: TilesPerFrame,
    /// Codec feature-list string received in the server settings response.
    pub feature_string: String,
    /// Width of the target surface in pixels.
    pub target_surface_width: u16,
    /// Height of the target surface in pixels.
    pub target_surface_height: u16,
    /// Pixel layout expected by the framebuffer.
    pub pixel_layout: PixelLayout,
}

/// Creates a platform-specific HEVC video decoder from the supplied configuration.
pub fn create_hevc_video_decoder(config: VideoDecoderConfig) -> SessionResult<impl HevcVideoDecoder> {
    cfg_select! {
        target_os = "macos" => {
            let decoder = HevcVideoDecoderMacos::new(config)?;
            Ok(decoder)
        }
        _ => {
            /// Private placeholder type used only to satisfy `impl HevcVideoDecoder` return type
            /// on platforms where no real decoder is available. Never actually constructed.
            struct UnavailableDecoder;

            impl HevcVideoDecoder for UnavailableDecoder {
                type SampleBuffer = ();
                fn new_format_sps_pps(&mut self, _: Vec<u8>, _: Vec<u8>, _: Vec<u8>) {}
                fn create_sample_buffer(
                    &mut self,
                    _: &mut [Vec<u8>],
                    _: Duration,
                ) -> SessionResult<Self::SampleBuffer> {
                    unreachable!()
                }
                fn decode(&mut self, _: Self::SampleBuffer, _: FrameContext) -> SessionResult<DecodedFrame> {
                    unreachable!()
                }

                fn reset_target_surface_resolution(&mut self, _: u16, _: u16) -> SessionResult<()> {
                    unreachable!()
                }

                fn is_last_sub_frame(&self, _: usize, _: u8) -> bool {
                    unreachable!()
                }
            }

            let _ = config;
            Err::<UnavailableDecoder, _>(anyhow::anyhow!("HEVC video decoder is not available on this platform"))
        }
    }
}
