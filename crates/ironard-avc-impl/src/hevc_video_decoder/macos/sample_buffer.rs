use core::ffi::c_void;
use core::mem::MaybeUninit;
use core::ptr;
use core::ptr::NonNull;

use anyhow::{Context as _, bail};
use ironvnc_session::SessionResult;
use objc2_core_foundation::{CFDictionary, CFMutableDictionary, CFRetained, kCFAllocatorNull};
use objc2_core_media::{
    CMBlockBuffer, CMFormatDescription, CMSampleBuffer, CMSampleTimingInfo, CMTime,
    CMVideoFormatDescriptionCreateFromHEVCParameterSets, kCMTimeInvalid, kCMTimingInfoInvalid,
};
use time::Duration;

use crate::hevc_video_decoder::macos::retained::ThreadSafeRetained;
use crate::hevc_video_decoder::macos::utils::check_status;

/// Creates a new [CMSampleBuffer].
///
/// # Safety
///
/// The caller must ensure that the buffers in `data_slices` remain valid for the entire lifetime of the created [CMSampleBuffer].
pub(super) unsafe fn create_cm_sample_buffer(
    vps: &mut [u8],
    sps: &mut [u8],
    pps: &mut [u8],
    data_slices: &mut [Vec<u8>],
    presentation_time: Duration,
) -> SessionResult<ThreadSafeRetained<CMSampleBuffer>> {
    let video_format_description = create_video_format_description(vps, sps, pps)?;
    // SAFETY: the buffers in `data_slices` remain valid for the entire lifetime of the `CMBlockBuffer`.
    let block_buffer = unsafe { create_block_buffer(data_slices)? };
    let sample_timing_info = create_sample_timing_info(presentation_time);

    let mut sample_buffer_out_ptr = MaybeUninit::uninit();

    {
        // SAFETY: `video_format_description_out_ptr.as_mut_ptr()` is non-null.
        let sample_buffer_out_ptr_non_null = unsafe { NonNull::new_unchecked(sample_buffer_out_ptr.as_mut_ptr()) };

        // SAFETY:
        // - `&raw const sample_timing_info` is a valid pointer.
        // - `block_buffer` backed by `data_slices`, thus remains valid
        //   for the entire lifetime of the `CMSampleBuffer`.
        // - `sample_size_array` is null.
        // - `sample_buffer_out_ptr_non_null` is a valid pointer.
        let ret = unsafe {
            CMSampleBuffer::create_ready(
                None,
                Some(&block_buffer),
                Some(&video_format_description),
                1,
                1,
                &raw const sample_timing_info,
                0,
                ptr::null(),
                sample_buffer_out_ptr_non_null,
            )
        };
        check_status(ret).context("failed to create a sample buffer")?;
    }

    // SAFETY: `sample_buffer_out_ptr` is initialized by `CMSampleBuffer::create_ready` call.
    let sample_buffer_ptr = unsafe { sample_buffer_out_ptr.assume_init() };

    let Some(sample_buffer_ptr) = NonNull::new(sample_buffer_ptr) else {
        bail!("sample buffer pointer is null");
    };

    // SAFETY:
    // - `sample_buffer_ptr` is a valid as a reference because it was obtained from
    //   a successful call to the `CMSampleBuffer::create_ready`.
    // - `sample_buffer_ptr` has +1 retain count because `CMSampleBuffer::create_ready`
    //   returns a retained pointer.
    let sample_buffer = ThreadSafeRetained::new(unsafe { CFRetained::from_raw(sample_buffer_ptr) });

    Ok(sample_buffer)
}

/// Creates a new [CMVideoFormatDescription].
fn create_video_format_description(
    vps: &mut [u8],
    sps: &mut [u8],
    pps: &mut [u8],
) -> SessionResult<CFRetained<CMFormatDescription>> {
    if vps.is_empty() || sps.is_empty() || pps.is_empty() {
        bail!("HEVC parameter sets cannot be empty");
    }

    // SAFETY: `vps.as_mut_ptr()` is non-null.
    let vps_ptr = unsafe { NonNull::new_unchecked(vps.as_mut_ptr()) };
    // SAFETY: `sps.as_mut_ptr()` is non-null.
    let sps_ptr = unsafe { NonNull::new_unchecked(sps.as_mut_ptr()) };
    // SAFETY: `pps.as_mut_ptr()` is non-null.
    let pps_ptr = unsafe { NonNull::new_unchecked(pps.as_mut_ptr()) };

    let mut parameter_set_pointers = [vps_ptr, sps_ptr, pps_ptr];
    // SAFETY: `parameter_set.as_mut_ptr()` is non-null.
    let parameter_set_pointers_ptr = unsafe { NonNull::new_unchecked(parameter_set_pointers.as_mut_ptr()) };

    let mut parameter_set_sizes = [vps.len(), sps.len(), pps.len()];
    // SAFETY: `parameter_set_sizes.as_mut_ptr()` is non-null.
    let parameter_set_sizes_ptr = unsafe { NonNull::new_unchecked(parameter_set_sizes.as_mut_ptr()) };

    let mut video_format_description_out_ptr = MaybeUninit::uninit();

    {
        // SAFETY: `video_format_description_out_ptr.as_mut_ptr()` is non-null.
        let video_format_description_out_ptr_non_null =
            unsafe { NonNull::new_unchecked(video_format_description_out_ptr.as_mut_ptr()) };

        // SAFETY:
        // - `parameter_set_pointers_ptr` is a valid pointer.
        // - `parameter_set_sizes_ptr` is a valid pointer.
        // - `extensions` is None.
        // - `video_format_description_out_ptr_non_null` is a valid pointer.
        let ret = unsafe {
            CMVideoFormatDescriptionCreateFromHEVCParameterSets(
                None,
                3,
                parameter_set_pointers_ptr,
                parameter_set_sizes_ptr,
                4,
                None,
                video_format_description_out_ptr_non_null,
            )
        };
        check_status(ret).context("failed to create the video format description from the HEVC parameter sets")?;
    }

    // SAFETY: `video_format_description_out_ptr` is initialized by `CMVideoFormatDescriptionCreateFromHEVCParameterSets` call.
    let video_format_description_ptr = unsafe { video_format_description_out_ptr.assume_init() };

    let Some(video_format_description_ptr) = NonNull::new(video_format_description_ptr.cast_mut()) else {
        bail!("video format description pointer is null");
    };

    // SAFETY:
    // - `video_format_description_ptr` is valid as a reference because it was obtained from
    //   a successful call to the `CMVideoFormatDescriptionCreateFromHEVCParameterSets`.
    // - `video_format_description_ptr` has +1 retain count because `CMVideoFormatDescriptionCreateFromHEVCParameterSets`
    //   returns a retained pointer.
    let video_format_description = unsafe { CFRetained::from_raw(video_format_description_ptr) };

    Ok(video_format_description)
}

/// Creates a new [CMBlockBuffer] backed by the provided `data_slice`.
///
/// # Safety
///
/// The caller must ensure that the buffers in `data_slices` remain valid for the entire lifetime of the created [CMBlockBuffer].
unsafe fn create_block_buffer(data_slices: &mut [Vec<u8>]) -> SessionResult<CFRetained<CMBlockBuffer>> {
    let mut block_buffer_out_ptr = MaybeUninit::uninit();

    {
        // SAFETY: `block_buffer_out_ptr.as_mut_ptr()` is non-null.
        let block_buffer_out_ptr_non_null = unsafe { NonNull::new_unchecked(block_buffer_out_ptr.as_mut_ptr()) };

        // SAFETY: `block_buffer_out_ptr_non_null` is a valid pointer.
        let ret = unsafe { CMBlockBuffer::create_empty(None, 0, 0, block_buffer_out_ptr_non_null) };
        check_status(ret).context("failed to create an empty block buffer")?;
    }

    // SAFETY: `block_buffer_out_ptr` is initialized by `CMBlockBuffer::create_empty` call.
    let block_buffer_ptr = unsafe { block_buffer_out_ptr.assume_init() };

    let Some(block_buffer_ptr) = NonNull::new(block_buffer_ptr) else {
        bail!("block buffer pointer is null")
    };

    // SAFETY:
    // - `block_buffer_ptr` is a valid as a reference because it was obtained from
    //   a successful call to the `CMBlockBuffer::create_empty`.
    // - `block_buffer_ptr` has +1 retain count because `CMBlockBuffer::create_empty`
    //   returns a retained pointer.
    let block_buffer = unsafe { CFRetained::from_raw(block_buffer_ptr) };

    for data_slice in data_slices.iter_mut() {
        // SAFETY:
        // - `data_slice.as_mut_ptr()` is a valid pointer.
        // - `data_slice` memory remains valid for the entire lifetime of the created `CMBlockBuffer`.
        // - We pass `kCFAllocatorNull` to indicate that the `data_slice` memory is managed by the caller
        //   and must not be freed by the `CMBlockBuffer`.
        // - `custom_block_source` is null.
        let ret = unsafe {
            block_buffer.append_memory_block(
                data_slice.as_mut_ptr().cast(),
                data_slice.len(),
                kCFAllocatorNull,
                ptr::null(),
                0,
                data_slice.len(),
                0,
            )
        };
        check_status(ret).context("failed to append a memory block to the block buffer")?;
    }

    Ok(block_buffer)
}

/// Creates a new [CMSampleTimingInfo].
fn create_sample_timing_info(presentation_time: Duration) -> CMSampleTimingInfo {
    // SAFETY: Unsafe call with no preconditions.
    let mut timing = unsafe { kCMTimingInfoInvalid };

    // Matches:
    // CMTimeMake(..., presentationTime * 1_000_000_000.0, 1_000_000_000)
    //
    // Compute the PTS value in nanoseconds using integer arithmetic to avoid
    // floating-point precision loss for sessions longer than ~2.5 hours.
    let pts_value =
        presentation_time.whole_seconds() * 1_000_000_000 + i64::from(presentation_time.subsec_nanoseconds());
    // SAFETY: Unsafe call with no preconditions.
    timing.presentationTimeStamp = unsafe { CMTime::new(pts_value, 1_000_000_000) };

    // Matches the explicit overwrite with the global invalid CMTime constant.
    // SAFETY: Unsafe call with no preconditions.
    timing.decodeTimeStamp = unsafe { kCMTimeInvalid };

    // Matches:
    // CMTimeMake(1, 1)
    // SAFETY: Unsafe call with no preconditions.
    timing.duration = unsafe { CMTime::new(1, 1) };

    timing
}

/// Trims processed control bytes from the sample buffer's block buffer.
///
/// Creates a new `CMSampleBuffer` backed by a trimmed `CMBlockBuffer` that excludes
/// the `total_bytes_consumed` bytes ending at `offset_to_data`. The resulting buffer
/// contains:
/// - The prefix region: `[0, offset_to_data - total_bytes_consumed)`
/// - The tail region: `[offset_to_data, data_length)` (if any data exists past `offset_to_data`)
///
/// This mirrors AVConference's `TrimSampleBufferToLiveRegion` + `ReplaceSampleBufferData`.
pub(super) fn trim_sample_buffer_to_live_region(
    sample_buffer: &CMSampleBuffer,
    data_buffer: &CMBlockBuffer,
    offset_to_data: usize,
    total_bytes_consumed: usize,
    data_length: usize,
) -> SessionResult<ThreadSafeRetained<CMSampleBuffer>> {
    debug_assert!(total_bytes_consumed > 0);
    debug_assert!(offset_to_data >= total_bytes_consumed);

    let prefix_length = offset_to_data - total_bytes_consumed;

    // ---- 1. Create a new block buffer referencing [0, prefix_length) ----
    let mut trimmed_buffer_out_ptr = MaybeUninit::uninit();
    {
        // SAFETY: `trimmed_buffer_out_ptr.as_mut_ptr()` is non-null.
        let trimmed_buffer_out_ptr_non_null = unsafe { NonNull::new_unchecked(trimmed_buffer_out_ptr.as_mut_ptr()) };

        // SAFETY:
        // - `data_buffer` is a valid reference.
        // - `trimmed_buffer_out_ptr_non_null` is a valid pointer.
        let ret = unsafe {
            CMBlockBuffer::create_with_buffer_reference(
                None,
                data_buffer,
                0,
                prefix_length,
                0,
                trimmed_buffer_out_ptr_non_null,
            )
        };
        check_status(ret).context("failed to create trimmed block buffer prefix reference")?;
    }

    // SAFETY: `trimmed_buffer_out_ptr` is initialized by the successful call above.
    let trimmed_buffer_ptr = unsafe { trimmed_buffer_out_ptr.assume_init() };
    let Some(trimmed_buffer_ptr) = NonNull::new(trimmed_buffer_ptr) else {
        bail!("trimmed block buffer pointer is null");
    };
    // SAFETY: `trimmed_buffer_ptr` has +1 retain count from the create call.
    let trimmed_buffer = unsafe { CFRetained::from_raw(trimmed_buffer_ptr) };

    // ---- 2. If more data exists past offset_to_data, append that tail ----
    if offset_to_data < data_length {
        // SAFETY:
        // - `trimmed_buffer` and `data_buffer` are valid references.
        // - `data_length` of 0 means "to the end".
        let ret = unsafe {
            trimmed_buffer.append_buffer_reference(
                data_buffer,
                offset_to_data,
                0, // 0 = to the end of the buffer
                0,
            )
        };
        check_status(ret).context("failed to append tail region to trimmed block buffer")?;
    }

    // ---- 3. Wrap the trimmed block buffer in a new CMSampleBuffer ----
    replace_sample_buffer_data(sample_buffer, &trimmed_buffer)
}

/// Creates a new `CMSampleBuffer` with the given `block_buffer`, preserving all
/// metadata (format description, timing, sample attachments) from the source.
///
/// Mirrors AVConference's `ReplaceSampleBufferData`.
fn replace_sample_buffer_data(
    source_sample_buffer: &CMSampleBuffer,
    new_block_buffer: &CMBlockBuffer,
) -> SessionResult<ThreadSafeRetained<CMSampleBuffer>> {
    // SAFETY: FFI call with no outstanding preconditions.
    let data_length = unsafe { new_block_buffer.data_length() };

    // SAFETY: FFI call with no outstanding preconditions.
    let format_description = unsafe { source_sample_buffer.format_description() }
        .context("failed to get format description from source sample buffer")?;

    // Get timing info from the source sample buffer.
    let mut timing = MaybeUninit::<CMSampleTimingInfo>::uninit();
    // SAFETY: `timing.as_mut_ptr()` is non-null.
    let timing_ptr = unsafe { NonNull::new_unchecked(timing.as_mut_ptr()) };
    // SAFETY: FFI call with valid pointer.
    let timing_status = unsafe { source_sample_buffer.sample_timing_info(0, timing_ptr) };
    let timing = if timing_status == 0 {
        // SAFETY: `timing` is initialized by successful `sample_timing_info` call.
        unsafe { timing.assume_init() }
    } else {
        // Fall back to invalid/unit timestamps so the create call succeeds.
        // SAFETY: Accessing global constant with no preconditions.
        let mut fallback_timing = unsafe { kCMTimingInfoInvalid };
        // SAFETY: Unsafe call with no preconditions.
        fallback_timing.duration = unsafe { CMTime::new(1, 1) };
        fallback_timing
    };

    // Create the new sample buffer.
    let mut sample_buffer_out_ptr = MaybeUninit::uninit();
    {
        // SAFETY: `sample_buffer_out_ptr.as_mut_ptr()` is non-null.
        let sample_buffer_out_ptr_non_null = unsafe { NonNull::new_unchecked(sample_buffer_out_ptr.as_mut_ptr()) };

        // SAFETY:
        // - `&raw const timing` is a valid pointer.
        // - `&raw const data_length` is a valid pointer.
        // - `sample_buffer_out_ptr_non_null` is a valid pointer.
        let ret = unsafe {
            CMSampleBuffer::create_ready(
                None,
                Some(new_block_buffer),
                Some(&format_description),
                1,
                1,
                &raw const timing,
                1,
                &raw const data_length,
                sample_buffer_out_ptr_non_null,
            )
        };
        check_status(ret).context("failed to create replacement sample buffer with trimmed data")?;
    }

    // SAFETY: `sample_buffer_out_ptr` is initialized by the successful call above.
    let new_sample_buffer_ptr = unsafe { sample_buffer_out_ptr.assume_init() };
    let Some(new_sample_buffer_ptr) = NonNull::new(new_sample_buffer_ptr) else {
        bail!("replacement sample buffer pointer is null");
    };
    // SAFETY: `new_sample_buffer_ptr` has +1 retain count from the create call.
    let new_sample_buffer = unsafe { CFRetained::from_raw(new_sample_buffer_ptr) };

    // Copy sample attachments (e.g. sync/non-sync flags) from source to destination.
    // SAFETY: FFI call with no outstanding preconditions.
    let src_attachments = unsafe { source_sample_buffer.sample_attachments_array(true) };
    if let Some(src_attachments) = src_attachments
        && !src_attachments.is_empty()
    {
        // SAFETY: FFI call with no outstanding preconditions.
        let dst_attachments = unsafe { new_sample_buffer.sample_attachments_array(true) };
        if let Some(dst_attachments) = dst_attachments
            && !dst_attachments.is_empty()
        {
            // SAFETY: Index 0 is valid because src_dict_ptr's len > 0.
            let src_dict_ptr = unsafe { src_attachments.value_at_index(0) };
            // SAFETY: Index 0 is valid because dst_attachments's len > 0.
            let dst_dict_ptr = unsafe { dst_attachments.value_at_index(0) };
            if !src_dict_ptr.is_null() && !dst_dict_ptr.is_null() {
                // SAFETY: `dst_dict_ptr` is a valid pointer to a `CFMutableDictionary`.
                let src_dict = unsafe { &*src_dict_ptr.cast::<CFDictionary>() };

                unsafe extern "C-unwind" fn copy_entry(key: *const c_void, value: *const c_void, context: *mut c_void) {
                    // SAFETY: `context` is a valid `&CFMutableDictionary` pointer.
                    let dst = unsafe { &*context.cast::<CFMutableDictionary>() };
                    // SAFETY: `key` and `value` are valid CF object pointers from the source dictionary.
                    unsafe { CFMutableDictionary::set_value(Some(dst), key, value) };
                }

                // SAFETY:
                // `copy_entry` is a pointer to a function of the correct prototype.
                // `dst_dict_ptr` is correct argument expected by `apply_function` as a mutable pointer to a `CFMutableDictionary`.
                unsafe { src_dict.apply_function(Some(copy_entry), dst_dict_ptr.cast_mut()) };
            }
        }
    }

    Ok(ThreadSafeRetained::new(new_sample_buffer))
}
