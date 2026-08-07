use core::mem::MaybeUninit;
use core::ptr;
use core::ptr::NonNull;

use anyhow::{Context as _, bail};
use ironvnc_graphics::{BYTES_PER_PIXEL, Framebuffer, Region};
use ironvnc_session::SessionResult;
use objc2_core_foundation::{
    CFDictionary, CFEqual, CFMutableDictionary, CFNumber, CFRetained, CFString, CFType, kCFBooleanTrue,
};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetBaseAddress, CVPixelBufferGetBaseAddressOfPlane, CVPixelBufferGetBytesPerRow,
    CVPixelBufferGetHeight, CVPixelBufferGetPixelFormatType, CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress,
    CVPixelBufferLockFlags, CVPixelBufferPool, CVPixelBufferUnlockBaseAddress, kCVImageBufferCleanApertureHeightKey,
    kCVImageBufferCleanApertureHorizontalOffsetKey, kCVImageBufferCleanApertureKey,
    kCVImageBufferCleanApertureVerticalOffsetKey, kCVImageBufferCleanApertureWidthKey, kCVPixelBufferHeightKey,
    kCVPixelBufferIOSurfacePropertiesKey, kCVPixelBufferPixelFormatTypeKey, kCVPixelBufferWidthKey,
    kCVPixelFormatType_420YpCbCr10BiPlanarFullRange, kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange,
    kCVPixelFormatType_444YpCbCr10BiPlanarFullRange, kCVPixelFormatType_444YpCbCr10BiPlanarVideoRange,
};

use crate::hevc_video_decoder::macos::retained::ThreadSafeRetained;
use crate::hevc_video_decoder::macos::utils::check_status;
use crate::hevc_video_decoder::pixel_buffer::PixelBuffer;

impl PixelBuffer for ThreadSafeRetained<CVPixelBuffer> {
    fn width(&self) -> usize {
        CVPixelBufferGetWidth(self)
    }

    fn height(&self) -> usize {
        CVPixelBufferGetHeight(self)
    }

    fn draw(&self, framebuffer: &mut Framebuffer) -> anyhow::Result<Region> {
        let decoded_frame_stride = CVPixelBufferGetBytesPerRow(self);

        // Use the visible rect to determine the actual content region within the pixel buffer.
        let region = get_visible_region(self);

        let pixel_buffer_lock_guard = CVPixelBufferLockGuard::new(self, CVPixelBufferLockFlags::ReadOnly)?;
        // SAFETY: `base_addr` is only dereferenced while `pixel_buffer_lock_guard` is alive.
        let base_addr = unsafe { pixel_buffer_lock_guard.base_address() };

        let framebuffer_width = framebuffer.width();
        let framebuffer_height = framebuffer.height();
        let region_right = region
            .left
            .checked_add(region.width)
            .context("visible rect width overflow")?;
        let region_bottom = region
            .top
            .checked_add(region.height)
            .context("visible rect height overflow")?;
        if region_right > framebuffer_width || region_bottom > framebuffer_height {
            bail!(
                "visible rect ({},{}) {}x{} is out of framebuffer bounds {}x{}",
                region.left,
                region.top,
                region.width,
                region.height,
                framebuffer_width,
                framebuffer_height,
            );
        }

        let dst = framebuffer.as_native_bytes_mut();
        let framebuffer_stride = framebuffer_width * BYTES_PER_PIXEL;
        let region_stride = region.width * BYTES_PER_PIXEL;

        match CVPixelBufferGetPixelFormatType(self) {
            objc2_core_video::kCVPixelFormatType_32BGRA => {
                // Framebuffer contains data in BGRA format.
                for y in 0..region.height {
                    // SAFETY: The entire range from `base_addr` to this offset is within the pixel buffer allocation.
                    let src_row_ptr = unsafe {
                        base_addr.add((region.top + y) * decoded_frame_stride + region.left * BYTES_PER_PIXEL)
                    };
                    let dst_row_start = (region.top + y) * framebuffer_stride + region.left * BYTES_PER_PIXEL;

                    debug_assert!(decoded_frame_stride >= (region.left + region.width) * BYTES_PER_PIXEL);

                    let dst_ptr = dst.as_mut_ptr();

                    // SAFETY: The entire range from `dst_ptr` to this offset is within the pixel buffer allocation.
                    let dst_ptr = unsafe { dst_ptr.add(dst_row_start) };
                    // SAFETY:
                    // * `src_row_ptr` is valid for reads of `region.width * BYTES_PER_PIXEL` bytes.
                    // * `dst` slice has enough space for this row segment due to bounds check above.
                    // * The source and destination regions do not overlap.
                    unsafe { ptr::copy_nonoverlapping(src_row_ptr, dst_ptr, region_stride) };
                }
            }
            objc2_core_video::kCVPixelFormatType_24RGB => {
                // Framebuffer contains data in RGBA format.
                for y in 0..region.height {
                    // SAFETY: The entire range from `base_addr` to this offset is within the pixel buffer allocation.
                    let src_row_ptr =
                        unsafe { base_addr.add((region.top + y) * decoded_frame_stride + region.left * 3) };
                    let dst_row_start = (region.top + y) * framebuffer_stride + region.left * BYTES_PER_PIXEL;

                    debug_assert!(decoded_frame_stride >= (region.left + region.width) * 3);

                    // SAFETY: `src_row_ptr` points to a row inside the locked pixel buffer and
                    // `decoded_frame_stride` guarantees that `region.width * 3` bytes are readable.
                    let src_row = unsafe { core::slice::from_raw_parts(src_row_ptr, region.width * 3) };
                    let dst_row = &mut dst[dst_row_start..][..region_stride];

                    for (src_pixel, dst_pixel) in src_row.chunks_exact(3).zip(dst_row.chunks_exact_mut(BYTES_PER_PIXEL))
                    {
                        dst_pixel[0] = src_pixel[0];
                        dst_pixel[1] = src_pixel[1];
                        dst_pixel[2] = src_pixel[2];
                        dst_pixel[3] = u8::MAX; // Alpha channel.
                    }
                }
            }
            other => {
                bail!("unsupported pixel format for draw: {}", fourcc_to_string(other));
            }
        }

        Ok(region)
    }
}

/// Formats a Core Video pixel format type as a human-readable string.
pub(super) fn fourcc_to_string(value: u32) -> String {
    // Most pixel format types are FourCC codes (4 printable ASCII bytes packed into a `u32`),
    // e.g. `0x42475241` → `"BGRA"`. However, some legacy formats are plain integers
    // (e.g. `kCVPixelFormatType_16BE555 = 16`), whose bytes are not printable ASCII.
    // In that case this function falls back to `"0x{value:08X}"`.
    let bytes = value.to_be_bytes();
    if bytes.iter().all(|b| b.is_ascii_graphic()) {
        str::from_utf8(&bytes)
            .expect("all bytes are printable ASCII")
            .to_owned()
    } else {
        format!("0x{value:08X}")
    }
}

/// RAII guard that locks the BaseAddress of the [`CVPixelBuffer`] on creation to ensure
/// that the memory is accessible and unlocks it on drop.
pub(super) struct CVPixelBufferLockGuard<'a> {
    pixel_buffer: &'a CVPixelBuffer,
    flags: CVPixelBufferLockFlags,
}

impl<'a> CVPixelBufferLockGuard<'a> {
    pub(super) fn new(pixel_buffer: &'a CVPixelBuffer, flags: CVPixelBufferLockFlags) -> SessionResult<Self> {
        // SAFETY: FFI call with no outstanding preconditions.
        let ret = unsafe { CVPixelBufferLockBaseAddress(pixel_buffer, flags) };
        check_status(ret).context("failed to lock the base address of the pixel buffer")?;
        Ok(Self { pixel_buffer, flags })
    }

    /// Returns the base address of PixelBuffer.
    ///
    /// # Safety
    ///
    /// The pointer is only valid for the lifetime of this guard. Dereferencing it
    /// after the guard is dropped is considered undefined behavior.
    pub(super) unsafe fn base_address(&self) -> *mut u8 {
        CVPixelBufferGetBaseAddress(self.pixel_buffer).cast()
    }

    /// Returns the base address of the plane at `plane_index` in the PixelBuffer.
    ///
    /// # Safety
    ///
    /// The pointer is only valid for the lifetime of this guard. Dereferencing it
    /// after the guard is dropped is considered undefined behavior.
    pub(super) unsafe fn base_address_of_plane(&self, plane_index: usize) -> *mut u8 {
        CVPixelBufferGetBaseAddressOfPlane(self.pixel_buffer, plane_index).cast()
    }
}

impl Drop for CVPixelBufferLockGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: `self.flags` matches the flags used in `CVPixelBufferLockBaseAddress`.
        let status = unsafe { CVPixelBufferUnlockBaseAddress(self.pixel_buffer, self.flags) };
        debug_assert_eq!(status, 0, "CVPixelBufferUnlockBaseAddress failed: status={status}");
    }
}

/// Creates a new [CVPixelBufferPool].
pub(super) fn create_pixel_buffer_pool(
    width: i32,
    height: i32,
    mut pixel_format_type: u32,
) -> SessionResult<ThreadSafeRetained<CVPixelBufferPool>> {
    let pixel_buffer_attributes = CFMutableDictionary::with_capacity(4);

    if pixel_format_type == u32::from_be_bytes(*b"p420") {
        pixel_format_type = kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange;
    } else if pixel_format_type == u32::from_be_bytes(*b"p444") {
        pixel_format_type = kCVPixelFormatType_444YpCbCr10BiPlanarVideoRange;
    } else if pixel_format_type == u32::from_be_bytes(*b"pf44") {
        pixel_format_type = kCVPixelFormatType_444YpCbCr10BiPlanarFullRange;
    } else if pixel_format_type == u32::from_be_bytes(*b"pf20") {
        pixel_format_type = kCVPixelFormatType_420YpCbCr10BiPlanarFullRange;
    }

    // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
    let pixel_format_key = unsafe { kCVPixelBufferPixelFormatTypeKey };
    let pixel_format_type = CFNumber::new_i64(i64::from(pixel_format_type));
    pixel_buffer_attributes.set(pixel_format_key, &**pixel_format_type);

    // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
    let width_key = unsafe { kCVPixelBufferWidthKey };
    let width = CFNumber::new_i32(width);
    pixel_buffer_attributes.set(width_key, &**width);

    // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
    let height_key = unsafe { kCVPixelBufferHeightKey };
    let height = CFNumber::new_i32(height);
    pixel_buffer_attributes.set(height_key, &**height);

    // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
    let io_surface_properties_key = unsafe { kCVPixelBufferIOSurfacePropertiesKey };
    let io_surface_properties: CFRetained<CFMutableDictionary<CFType, CFType>> = CFMutableDictionary::empty();
    pixel_buffer_attributes.set(io_surface_properties_key, &***io_surface_properties);

    let mut pixel_buffer_pool_out_ptr = MaybeUninit::uninit();

    {
        // SAFETY: `pixel_buffer_pool_out_ptr.as_mut_ptr()` obtains a non-null pointer.
        let pixel_buffer_pool_out_ptr_non_null =
            unsafe { NonNull::new_unchecked(pixel_buffer_pool_out_ptr.as_mut_ptr()) };

        // SAFETY:
        // - `pool_attributes` is None.
        // - `pixel_buffer_attributes` is None.
        // - `pixel_buffer_pool_out_ptr_non_null` is a valid pointer.
        let ret = unsafe {
            CVPixelBufferPool::create(
                None,
                None,
                Some(&**pixel_buffer_attributes.as_opaque()),
                pixel_buffer_pool_out_ptr_non_null,
            )
        };
        check_status(ret).context("failed to create a pixel buffer pool")?;
    }

    // SAFETY: `pixel_buffer_pool_out_ptr` is initialized by `CVPixelBufferPool::create` call.
    let pixel_buffer_pool_ptr = unsafe { pixel_buffer_pool_out_ptr.assume_init() };

    let Some(pixel_buffer_pool_ptr) = NonNull::new(pixel_buffer_pool_ptr) else {
        bail!("pixel buffer pool pointer is null");
    };

    // SAFETY:
    // - `pixel_buffer_pool_ptr` is a valid as a reference because it was obtained from
    //   a successful call to the `CVPixelBufferPool::create`.
    // - `pixel_buffer_pool_ptr` has +1 retain count because `CVPixelBufferPool::create`
    //   returns a retained pointer.
    Ok(ThreadSafeRetained::new(unsafe {
        CFRetained::from_raw(pixel_buffer_pool_ptr)
    }))
}

pub(super) fn create_pixel_buffer_from_pixel_buffer_pool(
    pixel_buffer_pool: &CVPixelBufferPool,
) -> SessionResult<ThreadSafeRetained<CVPixelBuffer>> {
    let mut pixel_buffer_out_ptr = MaybeUninit::uninit();

    // SAFETY: `pixel_buffer_out_ptr.as_mut_ptr()` obtains a non-null pointer.
    let pixel_buffer_out_ptr_non_null = unsafe { NonNull::new_unchecked(pixel_buffer_out_ptr.as_mut_ptr()) };

    // SAFETY: `pixel_buffer_out_ptr_non_null` is a valid pointer.
    let ret = unsafe { CVPixelBufferPool::create_pixel_buffer(None, pixel_buffer_pool, pixel_buffer_out_ptr_non_null) };
    check_status(ret).context("failed to create a pixel buffer from the pixel buffer pool")?;

    // SAFETY: `pixel_buffer_out_ptr` is initialized by `CVPixelBufferPool::create_pixel_buffer` call.
    let pixel_buffer_ptr = unsafe { pixel_buffer_out_ptr.assume_init() };

    let Some(pixel_buffer_ptr) = NonNull::new(pixel_buffer_ptr) else {
        bail!("pixel buffer pointer is null");
    };

    // SAFETY:
    // - `pixel_buffer_ptr` is a valid as a reference because it was obtained from
    //   a successful call to the `CVPixelBufferPool::create_pixel_buffer`.
    // - `pixel_buffer_ptr` has +1 retain count because `CVPixelBufferPool::create_pixel_buffer`
    //   returns a retained pointer.
    Ok(unsafe { ThreadSafeRetained::new(CFRetained::from_raw(pixel_buffer_ptr)) })
}

pub(super) fn is_pixel_buffer_ml_enhanced(pixel_buffer: &CVPixelBuffer) -> bool {
    // NOTE: Apple has the key with the typo.
    const FRAME_ML_ENHANCED_KEY: &str = "FrameMLEnahnced";
    // SAFETY: `pixel_buffer` is a valid, non-null reference guaranteed by Rust's type system.
    let frame_ml_enhanced =
        unsafe { pixel_buffer.attachment(&CFString::from_static_str(FRAME_ML_ENHANCED_KEY), ptr::null_mut()) };
    if let Some(frame_ml_enhanced) = frame_ml_enhanced {
        // SAFETY: This static item is provided by CoreFoundation framework as an immutable constant.
        let cf_true = unsafe { kCFBooleanTrue }.map(|b| {
            #[expect(
                clippy::as_conversions,
                reason = "CFEqual expects a pointer to CFType, and kCFBooleanTrue is a CFBoolean, which is a CFType.\
             Using `as` here is safe because we are just casting to the expected type for the function call."
            )]
            {
                b as &CFType
            }
        });
        if CFEqual(Some(&frame_ml_enhanced), cf_true) {
            return true;
        }
    }

    false
}

/// Extracts the visible rectangle from a pixel buffer's clean aperture attachment.
///
/// Returns `[x_offset, y_offset, width, height]`. If the clean aperture attachment
/// is not present or cannot be fully parsed, falls back to the full pixel buffer dimensions.
pub(super) fn get_visible_region(pixel_buffer: &CVPixelBuffer) -> Region {
    let buf_width = CVPixelBufferGetWidth(pixel_buffer);
    let buf_height = CVPixelBufferGetHeight(pixel_buffer);

    get_clean_aperture_region(pixel_buffer, buf_width, buf_height).unwrap_or(Region {
        left: 0,
        top: 0,
        width: buf_width,
        height: buf_height,
    })
}

fn get_clean_aperture_region(pixel_buffer: &CVPixelBuffer, buf_width: usize, buf_height: usize) -> Option<Region> {
    // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
    let clean_aperture_key = unsafe { kCVImageBufferCleanApertureKey };
    // SAFETY: `pixel_buffer` is a valid, non-null reference guaranteed by Rust's type system.
    let attachment = unsafe { pixel_buffer.attachment(clean_aperture_key, ptr::null_mut()) }?;

    // The attachment is expected to be a CFDictionary.
    let dict = attachment.downcast_ref::<CFDictionary>()?;

    let dict_ptr = ptr::from_ref(dict).cast::<CFDictionary<CFString, CFType>>();
    // SAFETY: `dict_ptr` is not null, because we got it from a reference.
    let dict: &CFDictionary<CFString, CFType> = unsafe { &*dict_ptr };

    // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
    let width_key = unsafe { kCVImageBufferCleanApertureWidthKey };
    // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
    let height_key = unsafe { kCVImageBufferCleanApertureHeightKey };
    // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
    let h_offset_key = unsafe { kCVImageBufferCleanApertureHorizontalOffsetKey };
    // SAFETY: This static item is provided by CoreVideo framework as an immutable constant.
    let v_offset_key = unsafe { kCVImageBufferCleanApertureVerticalOffsetKey };

    let w = get_cfdict_f64(dict, width_key)?;
    let h = get_cfdict_f64(dict, height_key)?;
    let h_off = get_cfdict_f64(dict, h_offset_key)?;
    let v_off = get_cfdict_f64(dict, v_offset_key)?;

    if !w.is_finite() || !h.is_finite() || !h_off.is_finite() || !v_off.is_finite() || w <= 0.0 || h <= 0.0 {
        return None;
    }

    // Core Video's clean-aperture offsets locate the aperture center
    // relative to the image-buffer center. Derive top-left position
    // from buffer and aperture dimensions. The vertical offset uses
    // Core Video's bottom-up convention, so we subtract it.
    #[expect(
        clippy::as_conversions,
        reason = "usize to f64 conversion is safe for realistic frame dimensions"
    )]
    let buf_w = buf_width as f64;
    #[expect(
        clippy::as_conversions,
        reason = "usize to f64 conversion is safe for realistic frame dimensions"
    )]
    let buf_h = buf_height as f64;
    let left = (buf_w - w) / 2.0 + h_off;
    let top = (buf_h - h) / 2.0 - v_off;

    if left < 0.0 || top < 0.0 {
        return None;
    }

    #[expect(
        clippy::as_conversions,
        reason = "f64 to usize conversion is safe: values are validated non-negative and finite"
    )]
    let left_usize = left as usize;
    #[expect(
        clippy::as_conversions,
        reason = "f64 to usize conversion is safe: values are validated non-negative and finite"
    )]
    let top_usize = top as usize;
    #[expect(
        clippy::as_conversions,
        reason = "f64 to usize conversion is safe: values are validated positive and finite"
    )]
    let w_usize = w as usize;
    #[expect(
        clippy::as_conversions,
        reason = "f64 to usize conversion is safe: values are validated positive and finite"
    )]
    let h_usize = h as usize;

    if left_usize + w_usize > buf_width || top_usize + h_usize > buf_height {
        return None;
    }

    Some(Region {
        left: left_usize,
        top: top_usize,
        width: w_usize,
        height: h_usize,
    })
}

/// Extracts an `f64` value from a `CFDictionary` by key, assuming the value is a `CFNumber`.
fn get_cfdict_f64(dict: &CFDictionary<CFString, CFType>, key: &CFString) -> Option<f64> {
    let value = dict.get(key)?;
    let number = value.downcast::<CFNumber>().ok()?;
    number.as_f64()
}

pub(super) fn cfdictionary_get_cfnumber_value_sint_32(
    dict: &CFDictionary<CFString, CFType>,
    key: &CFString,
) -> Option<i32> {
    let value = dict.get(key)?;
    let value = value.downcast::<CFNumber>().ok()?;
    value.as_i32()
}
