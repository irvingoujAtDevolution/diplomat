use anyhow::{Context as _, bail};
use ironard_avc_pdu::TilesPerFrame;
use ironvnc_graphics::PixelLayout;
use ironvnc_session::SessionResult;
use objc2_core_foundation::{CFRetained, CFString, CFType};
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetPixelFormatType, CVPixelBufferPool, kCVPixelBufferHeightKey, kCVPixelBufferWidthKey,
};
use objc2_video_toolbox::{VTPixelTransferSession, kVTVideoDecoderReferenceMissingErr};
use time::Duration;
use tracing::{debug, error, warn};

use crate::hevc_video_decoder::VideoDecoderConfig;
use crate::hevc_video_decoder::decoded_frame::DecodedFrame;
use crate::hevc_video_decoder::frame_context::FrameContext;
use crate::hevc_video_decoder::macos::control_byte::ControlByte;
use crate::hevc_video_decoder::macos::pixel_buffer_utils::{
    cfdictionary_get_cfnumber_value_sint_32, create_pixel_buffer_from_pixel_buffer_pool, create_pixel_buffer_pool,
    fourcc_to_string, is_pixel_buffer_ml_enhanced,
};
use crate::hevc_video_decoder::macos::retained::ThreadSafeRetained;
use crate::hevc_video_decoder::macos::sample_buffer::trim_sample_buffer_to_live_region;
use crate::hevc_video_decoder::macos::tile_manager::TileManager;
use crate::hevc_video_decoder::negotiation_string::HevcNegotiationString;
use crate::hevc_video_decoder::pixel_buffer::PixelBuffer;

pub(super) struct FrameDecoderCtx {
    frame_ctx: FrameContext,
    control_byte_struct: ControlByte,
    is_last_subframe: bool,
}

/// Context structure that is passed to the decompression output callback.
pub(super) struct DecompressionOutputCtx {
    // VideoProcessing
    negotiation_string: HevcNegotiationString,
    number_of_tiles: TilesPerFrame,
    tile_manager: Option<TileManager>,

    parsed_framebuffer_width: u16,
    parsed_framebuffer_height: u16,

    stitched_framebuffer_width: u16,
    stitched_framebuffer_height: u16,
    stitched_pixel_buffer_pool: Option<ThreadSafeRetained<CVPixelBufferPool>>,
    stitched_pixel_buffer: Option<ThreadSafeRetained<CVPixelBuffer>>,
    is_tile_order_invalid: bool,
    subframe_should_be_dropped: bool,

    expected_tile_order: u16,
    expected_timestamp: u32,
    tiles_ready_bitmask: u8,

    // AVConference
    consecutive_non_complete_frames_count: usize,

    // Custom
    target_surface_width: u16,
    target_surface_height: u16,
    pixel_buffer_pool: Option<ThreadSafeRetained<CVPixelBufferPool>>,
    pixel_buffer: Option<ThreadSafeRetained<CVPixelBuffer>>,
    pixel_transfer_session: ThreadSafeRetained<VTPixelTransferSession>,
    pixel_layout: PixelLayout,
    callback_result: Option<anyhow::Result<DecodedFrame>>,
}

impl Drop for DecompressionOutputCtx {
    fn drop(&mut self) {
        // SAFETY: FFI call with no outstanding preconditions.
        unsafe {
            self.pixel_transfer_session.invalidate();
        }
    }
}

impl DecompressionOutputCtx {
    pub(super) fn new(
        config: VideoDecoderConfig,
        pixel_transfer_session: ThreadSafeRetained<VTPixelTransferSession>,
    ) -> SessionResult<Self> {
        Ok(Self {
            negotiation_string: HevcNegotiationString::new_from_feature_string(Some(&config.feature_string))
                .context("failed to parse the feature string")?,
            number_of_tiles: config.tiles_per_frame,
            tile_manager: if config.tiles_per_frame > 1 {
                Some(TileManager::new(config.tiles_per_frame))
            } else {
                None
            },
            parsed_framebuffer_width: 0,
            parsed_framebuffer_height: 0,
            stitched_framebuffer_width: 0,
            stitched_framebuffer_height: 0,
            stitched_pixel_buffer_pool: None,
            stitched_pixel_buffer: None,
            is_tile_order_invalid: false,
            subframe_should_be_dropped: false,
            expected_tile_order: 0,
            expected_timestamp: 0,
            tiles_ready_bitmask: 0,
            consecutive_non_complete_frames_count: 0,
            target_surface_width: config.target_surface_width,
            target_surface_height: config.target_surface_height,
            pixel_buffer_pool: None,
            pixel_buffer: None,
            pixel_transfer_session,
            pixel_layout: config.pixel_layout,
            callback_result: None,
        })
    }

    pub(super) fn set_callback_result(&mut self, result: SessionResult<DecodedFrame>) {
        self.callback_result = Some(result);
    }

    pub(super) fn take_callback_result(&mut self) -> Option<SessionResult<DecodedFrame>> {
        self.callback_result.take()
    }

    /// Parses the control byte from the sample buffer, creates the [`FrameDecoderCtx`],
    /// and trims processed bytes from the NALU.
    pub(super) fn process_control_byte(
        &mut self,
        frame_context: FrameContext,
        cm_sample_buffer: &mut ThreadSafeRetained<CMSampleBuffer>,
    ) -> SessionResult<FrameDecoderCtx> {
        let mut frame_decoder_ctx = FrameDecoderCtx {
            frame_ctx: frame_context,
            control_byte_struct: ControlByte::default(),
            is_last_subframe: false,
        };

        // SAFETY: We're not owning buffer returned by `cm_sample_buffer.data_buffer()`,
        // which is valid for the lifetime of `cm_sample_buffer`.
        let data_buffer = unsafe { cm_sample_buffer.data_buffer() }
            .context("failed to get the data buffer from the sample buffer")?;

        let control_byte_struct = &mut frame_decoder_ctx.control_byte_struct;

        let mut bytes_processed = 0;
        let nalu_location = control_byte_struct.parse_control_byte_from_buffer(
            &self.negotiation_string,
            &data_buffer,
            &mut bytes_processed,
            true,
        )?;

        // Strip processed bytes (control byte + feature bytes + trailing bytes) from the NALU.
        // The NALU length prefix has already been patched by `parse_control_byte_from_buffer`
        // to reflect the shorter payload, but the physical bytes are still present in the
        // block buffer. We create a new trimmed block buffer that omits those bytes and
        // wrap it in a replacement CMSampleBuffer.
        if bytes_processed > 0 {
            let offset_to_data = nalu_location.end_offset;
            // SAFETY: FFI call with no outstanding preconditions.
            let data_length = unsafe { data_buffer.data_length() };

            // Verify that stripping doesn't cross back past the NALU header
            // (4-byte length prefix + at least 2-byte HEVC NALU header).
            debug_assert!(
                offset_to_data - bytes_processed > nalu_location.start_offset + 4,
                "bytes_processed ({bytes_processed}) exceeds the NALU payload size \
                 (start_offset={}, end_offset={offset_to_data})",
                nalu_location.start_offset,
            );

            let trimmed = trim_sample_buffer_to_live_region(
                cm_sample_buffer,
                &data_buffer,
                offset_to_data,
                bytes_processed,
                data_length,
            )
            .context("failed to trim processed control bytes from NALU")?;
            *cm_sample_buffer = trimmed;
        }

        if control_byte_struct.is_rr_active() {
            self.parsed_framebuffer_width = control_byte_struct.framebuffer_width();
            self.parsed_framebuffer_height = control_byte_struct.framebuffer_height();
        }

        if control_byte_struct.is_eod_active() {
            frame_decoder_ctx.is_last_subframe = control_byte_struct.is_last_subframe();
        }

        Ok(frame_decoder_ctx)
    }

    /// Processes a decompressed frame from VideoToolbox.
    ///
    /// It handles multi-tile stitching, frame status tracking, pixel format conversion,
    /// and assembles the final [`DecodedFrame`].
    pub(super) fn handle_decompressed_frame(
        &mut self,
        frame_decode_ctx: &mut FrameDecoderCtx,
        pixel_buffer: Option<CFRetained<CVPixelBuffer>>,
        decompression_status: i32,
        presentation_timestamp: CMTime,
    ) -> SessionResult<DecodedFrame> {
        // VideoProcessing framework part

        // TODO: VideoProcessing framework does many other things in the callback,
        //       such as checksum verification and updating error resilience status.
        //       This is not critical for MVP, but we might want to implement it later.

        let decoded_frame_pixel_buffer = if let Some(pixel_buffer) = pixel_buffer {
            let is_frame_complete = if self.number_of_tiles >= 2 {
                self.prepare_stitched_frame(frame_decode_ctx, &pixel_buffer)?
            } else {
                false
            };

            let decoded_frame_pixel_buffer = if self.number_of_tiles > 1 {
                self.stitched_pixel_buffer.take_if(|_| is_frame_complete)
            } else {
                Some(ThreadSafeRetained::new(pixel_buffer))
            };

            frame_decode_ctx.frame_ctx.hid_timestamp = if frame_decode_ctx.control_byte_struct.is_hts_active() {
                Some(frame_decode_ctx.control_byte_struct.hid_timestamp())
            } else {
                None
            };

            decoded_frame_pixel_buffer
        } else {
            None
        };

        // AVConference framework part

        let mut show_frame = false;

        if decoded_frame_pixel_buffer.is_some() {
            debug!(
                rtp_timestamp = frame_decode_ctx.frame_ctx.rtp_timestamp,
                show_frame = frame_decode_ctx.frame_ctx.show_frame,
                decoding_order = frame_decode_ctx.frame_ctx.frame_decoding_order,
                "Decoder returned frame"
            );

            show_frame = frame_decode_ctx.frame_ctx.show_frame;
            self.consecutive_non_complete_frames_count = 0;
        } else {
            if self.number_of_tiles == 1 {
                error!(
                    show_frame = frame_decode_ctx.frame_ctx.show_frame,
                    rtp_timestamp = frame_decode_ctx.frame_ctx.rtp_timestamp,
                    "Decoder returned an empty frame"
                );
            } else {
                self.consecutive_non_complete_frames_count += 1;

                if self.consecutive_non_complete_frames_count >= usize::from(self.number_of_tiles) {
                    error!(
                        show_frame = frame_decode_ctx.frame_ctx.show_frame,
                        rtp_timestamp = frame_decode_ctx.frame_ctx.rtp_timestamp,
                        decoding_order = frame_decode_ctx.frame_ctx.frame_decoding_order,
                        "Decoder returned an empty frame"
                    );

                    self.consecutive_non_complete_frames_count = 0;
                }
            }
        }

        if decompression_status != 0 {
            if decompression_status == kVTVideoDecoderReferenceMissingErr {
                frame_decode_ctx.frame_ctx.is_decoder_reference_missing_err = true;
            }

            frame_decode_ctx.frame_ctx.request_intra = true;
            frame_decode_ctx.frame_ctx.show_frame = false;

            error!(status = decompression_status, "Failed to decode frame");
        } else if !show_frame {
            frame_decode_ctx.frame_ctx.show_frame = false;
        }

        // TODO: Remove when implementing rendering using IOSurface.
        let target_pixel_buffer = if let Some(decoded_frame_pixel_buffer) = &decoded_frame_pixel_buffer
            && frame_decode_ctx.frame_ctx.show_frame
        {
            Some(self.convert_decoded_frame_to_target(decoded_frame_pixel_buffer)?)
        } else {
            None
        };

        #[expect(clippy::as_conversions, reason = "`as` used to help compiler with type inference")]
        let (pixel_buffer_out, frame_ml_enhanced) = if let Some(pixel_buffer) = target_pixel_buffer {
            let frame_ml_enhanced = is_pixel_buffer_ml_enhanced(&pixel_buffer);
            (Some(Box::new(pixel_buffer) as Box<dyn PixelBuffer>), frame_ml_enhanced)
        } else {
            (None, false)
        };
        frame_decode_ctx.frame_ctx.frame_ml_enhanced = frame_ml_enhanced;

        let presentation_timestamp = cmtime_to_duration(presentation_timestamp);
        Ok(DecodedFrame::new(
            pixel_buffer_out,
            frame_decode_ctx.frame_ctx,
            presentation_timestamp,
        ))
    }

    /// Stitches the decoded tile into the composite frame.
    ///
    /// Returns `true` when all tiles have been received and the stitched frame is complete.
    fn prepare_stitched_frame(
        &mut self,
        frame_decode_ctx: &mut FrameDecoderCtx,
        pixel_buffer: &CVPixelBuffer,
    ) -> SessionResult<bool> {
        if self.negotiation_string.is_rr_supported()
            && self.parsed_framebuffer_width != 0
            && self.parsed_framebuffer_height != 0
        {
            self.stitched_framebuffer_width = self.parsed_framebuffer_width;
            self.stitched_framebuffer_height = self.parsed_framebuffer_height;
        }

        if let Some(pixel_buffer_pool) = &self.stitched_pixel_buffer_pool
            && frame_decode_ctx.control_byte_struct.is_rr_active()
        {
            let mut width = 0;
            let mut height = 0;

            let pixel_buffer_attrs = pixel_buffer_pool.pixel_buffer_attributes();
            if let Some(attributes) = pixel_buffer_attrs {
                // SAFETY: pixel_buffer_attributes are known to be string/value pairs, so the cast is valid.
                let attributes = unsafe { attributes.cast_unchecked::<CFString, CFType>() };

                // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
                let width_key = unsafe { kCVPixelBufferWidthKey };
                width = cfdictionary_get_cfnumber_value_sint_32(attributes, width_key).unwrap_or(0);

                // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
                let height_key = unsafe { kCVPixelBufferHeightKey };
                height = cfdictionary_get_cfnumber_value_sint_32(attributes, height_key).unwrap_or(0);
            }

            if i32::from(self.stitched_framebuffer_width) != width
                || i32::from(self.stitched_framebuffer_height) != height
            {
                self.stitched_pixel_buffer_pool = None;

                // VideoProcessing does not drop the pixel buffer if the frame dimensions have been changed.
                // However, we need to do this in order to create a new pixel with the updated dimensions.
                self.stitched_pixel_buffer = None;
            }
        }

        let stitched_pixel_buffer_pool = match &self.stitched_pixel_buffer_pool {
            Some(pool) => pool,
            None => {
                let pixel_format = CVPixelBufferGetPixelFormatType(pixel_buffer);
                let pixel_buffer_pool = create_pixel_buffer_pool(
                    i32::from(self.stitched_framebuffer_width),
                    i32::from(self.stitched_framebuffer_height),
                    pixel_format,
                )
                .context("failed to create stitched pixel buffer pool for subframe decoding")?;

                self.stitched_pixel_buffer_pool = Some(pixel_buffer_pool);
                self.stitched_pixel_buffer_pool
                    .as_ref()
                    .expect("just set to `Some`, never fails")
            }
        };

        let stitched_pixel_buffer = match &self.stitched_pixel_buffer {
            Some(pixel_buffer) => pixel_buffer.retain(),
            None => {
                let stitched_pixel_buffer = create_pixel_buffer_from_pixel_buffer_pool(stitched_pixel_buffer_pool)
                    .context("failed to create stitched pixel buffer for subframe decoding")?;

                pixel_buffer.propagate_attachments(&stitched_pixel_buffer);

                self.stitched_pixel_buffer = Some(stitched_pixel_buffer.retain());
                stitched_pixel_buffer
            }
        };

        Ok(self.stitch_tile_to_pixel_buffer(frame_decode_ctx, pixel_buffer, &stitched_pixel_buffer))
    }

    /// Converts the decoded frame pixel buffer to the target pixel format, downscaling to
    /// the target surface dimensions if necessary.
    // TODO: Remove when implementing rendering using IOSurface.
    fn convert_decoded_frame_to_target(
        &mut self,
        decoded_frame_pixel_buffer: &CVPixelBuffer,
    ) -> SessionResult<ThreadSafeRetained<CVPixelBuffer>> {
        let pixel_buffer_pool = match &self.pixel_buffer_pool {
            Some(pixel_buffer_pool) => pixel_buffer_pool,
            None => {
                // ARD-AVC doesn't respect the scale factor we requested from the server.
                // If we connect from a non-HiDPI screen to a HiDPI screen and request frames scaled by 0.5,
                // the server sends frame updates larger than the client's screen resolution.
                // The original ScreenSharing application requests a custom scale factor from the server;
                // ARD-AVC doesn't respect it either. The HEVC decoder is initialized with the remote HiDPI
                // screen resolution, and decoded frames are downscaled before being displayed.
                //
                // In this block we create a pixel buffer pool for RGBA pixel buffers sized to IronVNC's window
                // resolution. When transforming the decoded frame pixel buffer to RGBA format, the
                // VTPixelTransferSession downscales it to match the target window resolution.
                let pool_width = i32::from(self.target_surface_width);
                let pool_height = i32::from(self.target_surface_height);

                let pixel_format = match self.pixel_layout {
                    // NOTE: kCVPixelFormatType_32BGRA pixel format is not supported by pixel buffer pool.
                    // We can initialize it with the format, but creating pixel buffer instances results in
                    // -6680 error code.
                    PixelLayout::Rgba => objc2_core_video::kCVPixelFormatType_24RGB,
                    PixelLayout::Bgra => objc2_core_video::kCVPixelFormatType_32BGRA,
                };

                let pixel_buffer_pool = create_pixel_buffer_pool(pool_width, pool_height, pixel_format)
                    .context("failed to create pixel buffer pool for RGBA pixel buffers")?;

                self.pixel_buffer_pool = Some(pixel_buffer_pool);
                self.pixel_buffer_pool
                    .as_ref()
                    .expect("just set to `Some`, never fails")
            }
        };

        let pixel_buffer = match &self.pixel_buffer {
            Some(pixel_buffer) => pixel_buffer,
            None => {
                let pixel_buffer = create_pixel_buffer_from_pixel_buffer_pool(pixel_buffer_pool)?;

                self.pixel_buffer = Some(pixel_buffer);
                self.pixel_buffer.as_ref().expect("just set to `Some`, never fails")
            }
        };

        // Convert the pixel buffer to RGBA format.
        // SAFETY: FFI call with no outstanding preconditions.
        let status = unsafe {
            self.pixel_transfer_session
                .transfer_image(decoded_frame_pixel_buffer, pixel_buffer)
        };

        if status != 0 {
            let pixel_format = CVPixelBufferGetPixelFormatType(decoded_frame_pixel_buffer);
            bail!(
                "failed to convert the pixel buffer from {} format to RGBA: status={status}",
                fourcc_to_string(pixel_format),
            );
        }

        Ok(pixel_buffer.retain())
    }

    fn stitch_tile_to_pixel_buffer(
        &mut self,
        frame_decoder_ctx: &FrameDecoderCtx,
        tile_buffer: &CVPixelBuffer,
        stitched_pixel_buffer: &CVPixelBuffer,
    ) -> bool {
        let mut tile_id = frame_decoder_ctx.frame_ctx.tile_id;
        let tile_order = frame_decoder_ctx.frame_ctx.frame_decoding_order;
        let number_of_tiles = u8::from(self.number_of_tiles);

        let tile_manager = self
            .tile_manager
            .as_mut()
            .expect("TileManager is not initialized for a multi-tile frame");

        if tile_order != self.expected_tile_order {
            debug!(
                actual = tile_order,
                expected = self.expected_tile_order,
                "Tile order does not match"
            );

            self.is_tile_order_invalid = true;
            tile_manager.release_pixel_buffers();
        }

        let frame_timestamp = frame_decoder_ctx.frame_ctx.rtp_timestamp;
        let expected_timestamp = self.expected_timestamp;

        let frame_is_newer =
            frame_timestamp != expected_timestamp && frame_timestamp.wrapping_sub(expected_timestamp) <= 0x7FFFFFFF;
        if frame_is_newer {
            // We're about to start collecting a new picture, so reset the stats.
            self.expected_timestamp = frame_timestamp;
            self.expected_tile_order = tile_order;
            self.tiles_ready_bitmask = 0;
            self.subframe_should_be_dropped = false;
        } else {
            if self.subframe_should_be_dropped {
                debug!("Do not process this subframe because it should be dropped");
                return false;
            }

            if frame_timestamp == expected_timestamp {
                if tile_order != self.expected_tile_order {
                    // We started collecting a new picture from a subsequent frame which
                    // has the expected timestamp (meaning it belongs to the current picture),
                    // but its decoding order does not correspond to the current picture assembly.
                    // So, reset the state.
                    self.subframe_should_be_dropped = true;
                    self.tiles_ready_bitmask = 0;
                    return false;
                }
            } else {
                debug!(
                    actual = frame_timestamp,
                    expected = expected_timestamp,
                    "Timestamp does not match"
                );
                return false;
            }
        }

        if tile_manager.number_of_tiles() <= tile_id {
            error!(
                "Failed to stitch tile: tile_id ({tile_id}) exceeds the valid range [0; {}]",
                tile_manager.number_of_tiles() - 1
            );

            self.subframe_should_be_dropped = true;
            self.tiles_ready_bitmask = 0;
            return false;
        }

        tile_manager.add_tile(
            tile_id,
            tile_buffer,
            frame_decoder_ctx.control_byte_struct.tile_x_offset(),
            frame_decoder_ctx.control_byte_struct.tile_y_offset(),
        );

        if let Err(err) = tile_manager.stitch_tile(tile_id, stitched_pixel_buffer) {
            error!(?err, tile_id, tile_order, "Failed to stitch tile");

            self.subframe_should_be_dropped = true;
            self.tiles_ready_bitmask = 0;
            return false;
        }

        self.expected_tile_order += 1;
        self.tiles_ready_bitmask |= 1 << tile_id;
        let all_tiles_received = u16::from(self.tiles_ready_bitmask) == ((1u16 << number_of_tiles) - 1);
        if !all_tiles_received {
            if self.is_tile_order_invalid {
                return false;
            }

            if frame_decoder_ctx.is_last_subframe {
                tile_id = number_of_tiles - 1;
            }

            let missing_mask = !(u8::MAX << (tile_id + 1)) - self.tiles_ready_bitmask;

            for i in 0..number_of_tiles {
                // NOTE: VideoProcessing shifts the missing-tile mask on each iteration, except when
                // failed to stitch a non-dirty tile. This appears to be a bug, since the mask represents
                // per-tile missing state and should be evaluated against the original mask for
                // each tile (`missing_mask >> i`). Our implementation preserves the per-tile
                // semantics and therefore differs from VideoProcessing here.
                let tile_missing = (missing_mask >> i) & 1 == 1;

                if tile_manager.tiles()[usize::from(i)].pixel_buffer().is_none() || !tile_missing {
                    continue;
                }

                match tile_manager.stitch_tile(i, stitched_pixel_buffer) {
                    Ok(()) => {
                        self.tiles_ready_bitmask |= 1 << i;
                    }
                    Err(err) => {
                        debug!(?err, tile_id = i, tile_order, "Failed to stitch non-dirty tile");
                    }
                }
            }

            let all_tiles_received = u16::from(self.tiles_ready_bitmask) == ((1u16 << number_of_tiles) - 1);
            if !all_tiles_received || !frame_decoder_ctx.is_last_subframe {
                return false;
            }
        } else {
            self.is_tile_order_invalid = false;
        }

        if let Err(err) = tile_manager.filter_frame(stitched_pixel_buffer) {
            warn!(?err, "Failed to filter the frame");
        }

        true
    }

    pub(super) fn reset_target_surface_resolution(&mut self, width: u16, height: u16) {
        if self.target_surface_height == height && self.target_surface_width == width {
            return;
        }

        debug!(
            new_width = ?width,
            new_height = ?height,
            old_width = ?self.target_surface_width,
            old_height = ?self.target_surface_height,
            "Resetting target surface resolution"
        );

        self.target_surface_width = width;
        self.target_surface_height = height;

        self.pixel_buffer_pool = None;
        self.pixel_buffer = None;
    }
}

fn cmtime_to_duration(cmtime: CMTime) -> Duration {
    if cmtime.timescale == 0 {
        return Duration::ZERO;
    }

    let timescale = i64::from(cmtime.timescale);
    let secs = cmtime.value / timescale;
    let nanos = ((cmtime.value % timescale) * 1_000_000_000) / timescale;

    Duration::seconds(secs) + Duration::nanoseconds(nanos)
}
