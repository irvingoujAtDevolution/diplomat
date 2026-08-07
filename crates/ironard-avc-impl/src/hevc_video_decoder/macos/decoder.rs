use core::ffi::c_void;
use core::mem::MaybeUninit;
use core::ptr;
use core::ptr::NonNull;
use std::sync::{Arc, Mutex};

use anyhow::{Context as _, bail};
use ironvnc_session::SessionResult;
use objc2_core_foundation::{CFBoolean, CFMutableDictionary, CFNumber, CFRetained, CFString, CFType, Type as _};
use objc2_core_media::{CMSampleBuffer, CMTime, CMVideoFormatDescription};
use objc2_core_video::{
    CVPixelBuffer, kCVImageBufferColorPrimaries_ITU_R_709_2, kCVImageBufferTransferFunction_ITU_R_709_2,
    kCVImageBufferYCbCrMatrix_ITU_R_709_2,
};
use objc2_video_toolbox::{
    VTDecodeFrameFlags, VTDecodeInfoFlags, VTDecompressionOutputCallbackRecord, VTDecompressionSession,
    VTPixelTransferSession, VTSessionSetProperty, kVTPixelTransferPropertyKey_DestinationColorPrimaries,
    kVTPixelTransferPropertyKey_DestinationTransferFunction, kVTPixelTransferPropertyKey_DestinationYCbCrMatrix,
};
use time::Duration;
use tracing::error;

use crate::hevc_video_decoder::decoded_frame::DecodedFrame;
use crate::hevc_video_decoder::frame_context::FrameContext;
use crate::hevc_video_decoder::macos::decompression_output::{DecompressionOutputCtx, FrameDecoderCtx};
use crate::hevc_video_decoder::macos::retained::ThreadSafeRetained;
use crate::hevc_video_decoder::macos::sample_buffer::create_cm_sample_buffer;
use crate::hevc_video_decoder::macos::utils::check_status;
use crate::hevc_video_decoder::{HevcVideoDecoder, VideoDecoderConfig};

const DECODER_USAGE_KEY: &str = "DecoderUsage";
const MACH_THREAD_PRIORITY_OF_CONSISTENT_THREAD_CALLING_DECODE_FRAME_KEY: &str =
    "MachThreadPriorityOfConsistentThreadCallingDecodeFrame";
const REQUIRE_HARDWARE_ACCELERATED_VIDEO_DECODER_KEY: &str = "RequireHardwareAcceleratedVideoDecoder";
const NEGOTIATION_DETAILS_KEY: &str = "NegotiationDetails";

#[derive(Debug, Default, Clone)]
struct ParameterSet {
    vps: Vec<u8>,
    sps: Vec<u8>,
    pps: Vec<u8>,
}

/// HEVC Video Decoder.
///
/// It uses [Video Toolbox] framework under the hood to provide hardware accelerated video decoding.
///
/// [Video Toolbox]: https://developer.apple.com/documentation/videotoolbox
pub(crate) struct HevcVideoDecoderMacos {
    feature_string: String,
    parameter_set: ParameterSet,
    decompression_session: Option<ThreadSafeRetained<VTDecompressionSession>>,
    decompression_output_ctx: Arc<Mutex<DecompressionOutputCtx>>,
}

impl HevcVideoDecoderMacos {
    pub(crate) fn new(configuration: VideoDecoderConfig) -> SessionResult<Self> {
        Ok(Self {
            feature_string: configuration.feature_string.clone(),
            parameter_set: ParameterSet::default(),
            decompression_session: None,
            decompression_output_ctx: Arc::new(Mutex::new(DecompressionOutputCtx::new(
                configuration,
                Self::create_pixel_transfer_session().context("failed to create a pixel transfer session")?,
            )?)),
        })
    }

    /// Creates a new [VTDecompressionSession] that decodes frames.
    fn create_decompression_session(
        &mut self,
        video_format_description: &CMVideoFormatDescription,
    ) -> SessionResult<()> {
        let video_decoder_specification = create_decoder_specification();
        let image_buffer_attributes = None;

        let output_callback = VTDecompressionOutputCallbackRecord {
            decompressionOutputCallback: Some(decompression_output_callback),
            decompressionOutputRefCon: (&raw mut self.decompression_output_ctx).cast(),
        };

        let mut decompression_session_out_ptr = MaybeUninit::uninit();

        {
            // SAFETY: `decompression_session_out_ptr.as_mut_ptr()` obtains a non-null pointer.
            let decompression_session_out_ptr_non_null =
                unsafe { NonNull::new_unchecked(decompression_session_out_ptr.as_mut_ptr()) };

            // SAFETY:
            // - `video_decoder_specification` generics are of the correct type.
            // - `destination_image_buffer_attributes` is `None`.
            // - `&raw const output_callback` is a valid pointer.
            // - `decompression_session_out_ptr_non_null` is a valid pointer.
            let ret = unsafe {
                VTDecompressionSession::create(
                    None,
                    video_format_description,
                    Some(&**video_decoder_specification.as_opaque()),
                    image_buffer_attributes,
                    &raw const output_callback,
                    decompression_session_out_ptr_non_null,
                )
            };
            check_status(ret).context("failed to create a session for decompressing video frames")?;
        }

        // SAFETY: `decompression_session_out_ptr` is initialized by `VTDecompressionSession::create` call.
        let decompression_session_ptr = unsafe { decompression_session_out_ptr.assume_init() };

        let Some(decompression_session_ptr) = NonNull::new(decompression_session_ptr) else {
            bail!("decompression session pointer is null");
        };

        // SAFETY:
        // - `decompression_session_ptr` is a valid as a reference because it was obtained from
        //   a successful call to the `VTDecompressionSession::create`.
        // - `decompression_session_ptr` has +1 retain count because `VTDecompressionSession::create`
        //   returns a retained pointer.
        let decompression_session = unsafe { CFRetained::from_raw(decompression_session_ptr) };

        // Helper for setting property on the decompression session with an error handling.
        let set_decompression_session_property = |key: &CFString, value: Option<&CFType>| -> SessionResult<()> {
            // SAFETY:
            // - `decompression_session` is of a correct type.
            // - `value` is of a correct type.
            let ret = unsafe { VTSessionSetProperty(&decompression_session, key, value) };
            check_status(ret).context("failed to set a property on the decompression session")
        };

        set_decompression_session_property(
            &CFString::from_static_str(NEGOTIATION_DETAILS_KEY),
            Some(&CFString::from_str(&self.feature_string)),
        )
        .context("failed to set the NegotiationDetails property")?;

        set_decompression_session_property(
            &CFString::from_static_str(DECODER_USAGE_KEY),
            Some(&CFNumber::new_i32(1)),
        )
        .context("failed to set the DecoderUsage property")?;

        self.decompression_session = Some(ThreadSafeRetained::new(decompression_session));

        Ok(())
    }

    /// Creates a new [VTPixelTransferSession] that converts images from source pixel buffer to destination pixel buffer.
    /// The conversion type is specified by the buffers.
    fn create_pixel_transfer_session() -> SessionResult<ThreadSafeRetained<VTPixelTransferSession>> {
        let mut pixel_transfer_session_out_ptr = MaybeUninit::uninit();

        {
            // SAFETY: `pixel_transfer_session_out_ptr.as_mut_ptr()` obtains a non-null pointer.
            let pixel_transfer_session_out_ptr_non_null =
                unsafe { NonNull::new_unchecked(pixel_transfer_session_out_ptr.as_mut_ptr()) };

            // SAFETY: `pixel_transfer_session_out_ptr_non_null` is a valid pointer.
            let ret = unsafe { VTPixelTransferSession::create(None, pixel_transfer_session_out_ptr_non_null) };
            check_status(ret).context("failed to create a pixel transfer session")?;
        }

        // SAFETY: `pixel_transfer_session_out_ptr` is initialized by `VTPixelTransferSession::create` call.
        let pixel_transfer_session_ptr = unsafe { pixel_transfer_session_out_ptr.assume_init() };

        let Some(pixel_transfer_session_ptr) = NonNull::new(pixel_transfer_session_ptr) else {
            bail!("pixel transfer session pointer is null");
        };

        // SAFETY:
        // - `pixel_transfer_session_ptr` is a valid as a reference because it was obtained from
        //   a successful call to the `VTPixelTransferSession::create`.
        // - `pixel_transfer_session_ptr` has +1 retain count because `VTPixelTransferSession::create`
        //   returns a retained pointer.
        let pixel_transfer_session = unsafe { CFRetained::from_raw(pixel_transfer_session_ptr) };

        // Helper for setting property on the pixel transfer session with an error handling.
        let set_pixel_transfer_session_property = |key: &CFString, value: Option<&CFType>| -> SessionResult<()> {
            // SAFETY:
            // - `pixel_transfer_session` is of a correct type.
            // - `value` is of a correct type.
            let ret = unsafe { VTSessionSetProperty(&pixel_transfer_session, key, value) };
            check_status(ret).context("failed to set a pixel transfer session")
        };

        // Set the destination pixel buffer properties.

        // SAFETY: This static item is provided by VideoToolbox framework as an immutable constant.
        let destination_color_primaries_key = unsafe { kVTPixelTransferPropertyKey_DestinationColorPrimaries };
        // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
        let destination_color_primaries_value = unsafe { kCVImageBufferColorPrimaries_ITU_R_709_2 };
        set_pixel_transfer_session_property(destination_color_primaries_key, Some(destination_color_primaries_value))
            .context("failed to set the destination color primaries property")?;

        // SAFETY: This static item is provided by VideoToolbox framework as an immutable constant.
        let destination_transfer_function_key = unsafe { kVTPixelTransferPropertyKey_DestinationTransferFunction };
        // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
        let destination_transfer_function_value = unsafe { kCVImageBufferTransferFunction_ITU_R_709_2 };
        set_pixel_transfer_session_property(
            destination_transfer_function_key,
            Some(destination_transfer_function_value),
        )
        .context("failed to set the destination transfer function property")?;

        // SAFETY: This static item is provided by VideoToolbox framework as an immutable constant.
        let destination_ycbcr_matrix_key = unsafe { kVTPixelTransferPropertyKey_DestinationYCbCrMatrix };
        // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
        let destination_ycbcr_matrix_value = unsafe { kCVImageBufferYCbCrMatrix_ITU_R_709_2 };
        set_pixel_transfer_session_property(destination_ycbcr_matrix_key, Some(destination_ycbcr_matrix_value))
            .context("failed to set the destination YCbCr matrix property")?;

        Ok(ThreadSafeRetained::new(pixel_transfer_session))
    }

    fn teardown_decompression_session(&mut self) {
        let Some(decompression_session) = self.decompression_session.take() else {
            return;
        };

        // SAFETY: FFI call with no outstanding preconditions.
        unsafe {
            decompression_session.invalidate();
        }
    }
}

impl HevcVideoDecoder for HevcVideoDecoderMacos {
    type SampleBuffer = ThreadSafeRetained<CMSampleBuffer>;

    fn new_format_sps_pps(&mut self, vps: Vec<u8>, sps: Vec<u8>, pps: Vec<u8>) {
        if !vps.is_empty() {
            self.parameter_set.vps = vps;
        }
        if !sps.is_empty() {
            self.parameter_set.sps = sps;
        }
        if !pps.is_empty() {
            self.parameter_set.pps = pps;
        }
    }

    fn create_sample_buffer(
        &mut self,
        data_slices: &mut [Vec<u8>],
        presentation_time: Duration,
    ) -> SessionResult<Self::SampleBuffer> {
        if self.parameter_set.vps.is_empty() {
            bail!("video parameter set (VPS) is missing")
        };
        if self.parameter_set.sps.is_empty() {
            bail!("sequence parameter set (SPS) is missing")
        };
        if self.parameter_set.pps.is_empty() {
            bail!("picture parameter set (PPS) is missing")
        };

        // SAFETY: the buffers in `data_slices` remain valid
        // for the entire lifetime of the created `CMSampleBuffer`.
        unsafe {
            create_cm_sample_buffer(
                &mut self.parameter_set.vps,
                &mut self.parameter_set.sps,
                &mut self.parameter_set.pps,
                data_slices,
                presentation_time,
            )
        }
        .context("failed to create a sample buffer")
    }

    fn decode(
        &mut self,
        mut sample_buffer: Self::SampleBuffer,
        frame_context: FrameContext,
    ) -> SessionResult<DecodedFrame> {
        // SAFETY: FFI call with no outstanding preconditions.
        let Some(video_format_description) = (unsafe { sample_buffer.format_description() }) else {
            bail!("failed to obtain the video format description from the sample buffer");
        };

        if let Some(decompression_session) = &self.decompression_session {
            // SAFETY: FFI call with no outstanding preconditions.
            let can_accept_format_description =
                unsafe { decompression_session.can_accept_format_description(&video_format_description) };

            // If the decompression session cannot accept the current format description,
            // we need to teardown the current session and create a new one.
            // After that, `self.decompression_session` will be `None`.
            if !can_accept_format_description {
                self.teardown_decompression_session();
            }
        }

        let mut frame_decode_ctx = {
            let mut decompression_output_ctx = self.decompression_output_ctx.lock().expect("mutex poisoned");
            decompression_output_ctx
                .process_control_byte(frame_context, &mut sample_buffer)
                .context("failed to process the control byte")?
        };

        let decompression_session = if let Some(decompression_session) = &self.decompression_session {
            decompression_session
        } else {
            self.create_decompression_session(&video_format_description)
                .context("failed to create a decompression session")?;
            self.decompression_session.as_ref().expect("never fails")
        };

        // The decoding is synchronous, since we don't set the `Frame_EnableAsynchronousDecompression` flag.
        // That means that we can pass the references to the callback function without sync primitives.
        let decode_flags = VTDecodeFrameFlags::empty();

        // SAFETY:
        // - `source_frame_ref_con` is a valid pointer.
        // - `info_flags_out` is null.
        let ret = unsafe {
            decompression_session.decode_frame_with_options(
                &sample_buffer,
                decode_flags,
                None,
                (&raw mut frame_decode_ctx).cast(),
                ptr::null_mut(),
            )
        };
        check_status(ret).context("failed to decode a frame")?;

        let decoded_frame = {
            let mut decompression_output_ctx = self.decompression_output_ctx.lock().expect("mutex poisoned");
            match decompression_output_ctx.take_callback_result() {
                None => {
                    bail!("decoder callback did not set the callback result");
                }
                Some(Ok(decoded_frame)) => decoded_frame,
                Some(Err(err)) => {
                    return Err(err);
                }
            }
        };

        Ok(decoded_frame)
    }

    fn reset_target_surface_resolution(&mut self, width: u16, height: u16) -> SessionResult<()> {
        let mut decompression_output_ctx = self.decompression_output_ctx.lock().expect("mutex poisoned");
        decompression_output_ctx.reset_target_surface_resolution(width, height);

        Ok(())
    }

    // TODO: Implement as part of jitter logic.
    fn is_last_sub_frame(&self, _frame_payload: usize, _tile_id: u8) -> bool {
        false
    }
}

impl Drop for HevcVideoDecoderMacos {
    fn drop(&mut self) {
        self.teardown_decompression_session();
    }
}

extern "C-unwind" fn decompression_output_callback(
    decompression_output_ref_con: *mut c_void,
    source_frame_ref_con: *mut c_void,
    decompression_status: i32,
    _info_flags: VTDecodeInfoFlags,
    pixel_buffer_ptr: *mut CVPixelBuffer,
    presentation_timestamp: CMTime,
    _presentation_duration: CMTime,
) {
    // SAFETY:
    // - `decompression_output_ref_con` is a non-null, valid pointer to `Arc<Mutex<DecompressionOutputCtx>>`.
    //   The referenced data is owned by `HevcVideoDecoderMacos`, which cannot be dropped while decoding is in progress.
    //   Since frame decoding is synchronous, `VTDecompressionSession::decode_frame_with_options`
    //   blocks until the callback completes, ensuring the pointer remains valid throughout the callback's execution.
    // - `decompression_output_ref_con` is cast to a correct type `Arc<Mutex<DecompressionOutputCtx>>`.
    let decompression_output_ctx_arc =
        unsafe { &*decompression_output_ref_con.cast::<Arc<Mutex<DecompressionOutputCtx>>>() };
    let Ok(mut decompression_output_ctx) = decompression_output_ctx_arc.lock() else {
        error!("decompression_output_ctx mutex is poisoned");
        return;
    };

    // SAFETY:
    // - `source_frame_ref_con` is a non-null, valid pointer to `FrameDecoderCtx`.
    //   The referenced data has a lifetime extending to the end of `HevcVideoDecoderMacos::decode`.
    //   Since frame decoding is synchronous, `VTDecompressionSession::decode_frame_with_options`
    //   blocks until the callback completes, ensuring the pointer remains valid throughout the callback's execution.
    let frame_decode_ctx = unsafe { &mut *source_frame_ref_con.cast::<FrameDecoderCtx>() };

    let pixel_buffer = if !pixel_buffer_ptr.is_null() {
        // SAFETY:
        // - If `pixel_buffer_ptr` is non-null, it is a valid pointer obtained from the VideoToolbox
        //   decoding function. Retaining it yields a safe `CFRetained<CVPixelBuffer>`.
        Some(unsafe { (*pixel_buffer_ptr).retain() })
    } else {
        None
    };

    let result = decompression_output_ctx.handle_decompressed_frame(
        frame_decode_ctx,
        pixel_buffer,
        decompression_status,
        presentation_timestamp,
    );
    decompression_output_ctx.set_callback_result(result);
}

pub(crate) fn create_decoder_specification() -> CFRetained<CFMutableDictionary<CFString, CFType>> {
    let video_decoder_specification = CFMutableDictionary::with_capacity(3);

    // The video decoder specification values were obtained from the AVConference.
    video_decoder_specification.set(&*CFString::from_static_str(DECODER_USAGE_KEY), &**CFNumber::new_i32(1));
    video_decoder_specification.set(
        &*CFString::from_static_str(MACH_THREAD_PRIORITY_OF_CONSISTENT_THREAD_CALLING_DECODE_FRAME_KEY),
        &**CFNumber::new_i32(49),
    );
    video_decoder_specification.set(
        &*CFString::from_static_str(REQUIRE_HARDWARE_ACCELERATED_VIDEO_DECODER_KEY),
        &**CFBoolean::new(true),
    );

    video_decoder_specification
}
