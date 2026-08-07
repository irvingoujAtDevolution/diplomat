use core::ptr;

use anyhow::{Context as _, bail};
use ironard_avc_pdu::TilesPerFrame;
use ironvnc_session::SessionResult;
use objc2_core_foundation::Type as _;
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetBytesPerRowOfPlane, CVPixelBufferGetHeight, CVPixelBufferGetHeightOfPlane,
    CVPixelBufferGetWidth, CVPixelBufferGetWidthOfPlane, CVPixelBufferLockFlags,
};

use crate::hevc_video_decoder::macos::pixel_buffer_utils::CVPixelBufferLockGuard;
use crate::hevc_video_decoder::macos::retained::ThreadSafeRetained;

#[derive(Default)]
pub(crate) struct TileSlot {
    pixel_buffer: Option<ThreadSafeRetained<CVPixelBuffer>>,
    x_offset: u16,
    y_offset: u16,
}

impl TileSlot {
    pub(crate) fn pixel_buffer(&self) -> Option<&CVPixelBuffer> {
        self.pixel_buffer.as_ref().map(|buffer| buffer.as_ref())
    }

    pub(crate) fn x_offset(&self) -> u16 {
        self.x_offset
    }

    pub(crate) fn y_offset(&self) -> u16 {
        self.y_offset
    }
}

pub(crate) struct TileManager {
    tile_slots: Vec<TileSlot>,
    tiles_bitset: u8,
}

impl TileManager {
    pub(crate) fn new(number_of_tiles: TilesPerFrame) -> Self {
        let tile_slots = core::iter::repeat_with(TileSlot::default)
            .take(usize::from(number_of_tiles))
            .collect();

        Self {
            tile_slots,
            tiles_bitset: 0,
        }
    }

    pub(crate) fn add_tile(&mut self, tile_id: u8, pixel_buffer: &CVPixelBuffer, x_offset: u16, y_offset: u16) {
        let tile_slot = &mut self.tile_slots[usize::from(tile_id)];
        tile_slot.pixel_buffer = Some(ThreadSafeRetained::new(pixel_buffer.retain()));
        tile_slot.x_offset = x_offset;
        tile_slot.y_offset = y_offset;
    }

    pub(crate) fn release_pixel_buffers(&mut self) {
        for slot in &mut self.tile_slots {
            slot.pixel_buffer = None;
        }
    }

    pub(crate) fn number_of_tiles(&self) -> u8 {
        #[expect(
            clippy::as_conversions,
            reason = "`tile_slots.len()` max value is 8, which fits into `u8`"
        )]
        {
            self.tile_slots.len() as u8
        }
    }

    pub(crate) fn tiles(&mut self) -> &mut [TileSlot] {
        &mut self.tile_slots
    }

    pub(crate) fn mark_tile_as_complete(&mut self, tile_id: u8) {
        self.tiles_bitset |= 1 << tile_id;
    }

    pub(crate) fn stitch_tile(&mut self, tile_id: u8, stitched_pixel_buffer: &CVPixelBuffer) -> SessionResult<()> {
        // TODO: Implement pixel copying via Metal API.

        {
            let tile_slot = &self.tile_slots[usize::from(tile_id)];
            let pixel_buffer = tile_slot
                .pixel_buffer()
                .context("pixel buffer is not set for the tile slot")?;
            let x_offset = usize::from(tile_slot.x_offset());
            let y_offset = usize::from(tile_slot.y_offset());

            let tile_pixel_buffer_lock_guard =
                CVPixelBufferLockGuard::new(pixel_buffer, CVPixelBufferLockFlags::ReadOnly)?;
            let stitched_pixel_buffer_lock_guard =
                CVPixelBufferLockGuard::new(stitched_pixel_buffer, CVPixelBufferLockFlags::empty())?;

            let stitched_width = CVPixelBufferGetWidth(stitched_pixel_buffer);
            let stitched_height = CVPixelBufferGetHeight(stitched_pixel_buffer);
            let stitched_y_stride = CVPixelBufferGetBytesPerRowOfPlane(stitched_pixel_buffer, 0);
            let stitched_cbcr_stride = CVPixelBufferGetBytesPerRowOfPlane(stitched_pixel_buffer, 1);
            // SAFETY: `stitched_y_plane_base` is only dereferenced while `stitched_pixel_buffer_lock_guard` is alive.
            let stitched_y_plane_base = unsafe { stitched_pixel_buffer_lock_guard.base_address_of_plane(0) };
            // SAFETY: `stitched_cbcr_plane_base` is only dereferenced while `stitched_pixel_buffer_lock_guard` is alive.
            let stitched_cbcr_plane_base = unsafe { stitched_pixel_buffer_lock_guard.base_address_of_plane(1) };

            let tile_width = CVPixelBufferGetWidth(pixel_buffer);
            let tile_height = CVPixelBufferGetHeight(pixel_buffer);
            let tile_y_stride = CVPixelBufferGetBytesPerRowOfPlane(pixel_buffer, 0);
            let tile_cbcr_stride = CVPixelBufferGetBytesPerRowOfPlane(pixel_buffer, 1);
            // SAFETY: `tile_y_plane_base` is only dereferenced while `tile_pixel_buffer_lock_guard` is alive.
            let tile_y_plane_base = unsafe { tile_pixel_buffer_lock_guard.base_address_of_plane(0) };
            // SAFETY: `tile_cbcr_plane_base` is only dereferenced while `tile_pixel_buffer_lock_guard` is alive.
            let tile_cbcr_plane_base = unsafe { tile_pixel_buffer_lock_guard.base_address_of_plane(1) };

            if stitched_width < x_offset {
                bail!("stitched buffer width ({stitched_width}) is less than the tile x_offset ({x_offset})");
            }

            if stitched_height < y_offset {
                bail!("stitched buffer height ({stitched_height}) is less than the tile y_offset ({y_offset})");
            }

            let copy_width = tile_width.min(stitched_width - x_offset);
            let copy_height = tile_height.min(stitched_height - y_offset);

            let offset = stitched_y_stride * y_offset + x_offset;
            if offset > usize::try_from(isize::MAX).unwrap_or(usize::MAX) {
                bail!("offset of stitched_y_plane_base exceeds isize::MAX");
            }

            // SAFETY:
            // - `offset` fits isize.
            // - [stitched_y_plane_base .. stitched_y_plane_base + offset] is within the
            //    Y-plane allocation of the locked stitched pixel buffer.
            let dst_y = unsafe { stitched_y_plane_base.add(offset) };

            // SAFETY:
            // - The entire range [tile_y_plane_base .. tile_y_plane_base + copy_height * tile_y_stride]
            //   is within the Y-plane allocation of the locked tile pixel buffer and is valid for reads.
            // - The entire range [dst_y .. dst_y + copy_height * stitched_y_stride]
            //   is within the Y-plane allocation of the locked stitched pixel buffer and is valid for writes.
            // - The tile and stitched pixel buffers are distinct allocations, so the ranges do not overlap.
            unsafe {
                copy_plane(
                    copy_width,
                    copy_height,
                    tile_y_plane_base,
                    tile_y_stride,
                    dst_y,
                    stitched_y_stride,
                );
            }

            let stitched_cbcr_plane_width = CVPixelBufferGetWidthOfPlane(stitched_pixel_buffer, 1);
            let stitched_cbcr_plane_height = CVPixelBufferGetHeightOfPlane(stitched_pixel_buffer, 1);
            let chroma_w_shift = usize::from(stitched_cbcr_plane_width < stitched_width);
            let chroma_h_shift = usize::from(stitched_cbcr_plane_height < stitched_height);

            let copy_width = (2 * copy_width) >> chroma_w_shift;
            let copy_height = copy_height >> chroma_h_shift;

            let offset = stitched_cbcr_stride * (y_offset >> chroma_h_shift) + x_offset;
            if offset > usize::try_from(isize::MAX).unwrap_or(usize::MAX) {
                bail!("offset of stitched_cbcr_stride exceeds isize::MAX");
            }

            // SAFETY:
            // - `offset` fits isize.
            // - [stitched_cbcr_plane_base .. stitched_cbcr_plane_base + offset] is within the
            //     CbCr-plane allocation of the locked stitched pixel buffer.
            let dst_cbcr = unsafe { stitched_cbcr_plane_base.add(offset) };

            // SAFETY:
            // - The entire range [tile_cbcr_plane_base .. tile_cbcr_plane_base + copy_height * tile_cbcr_stride]
            //   is within the CbCr-plane allocation of the locked tile pixel buffer and is valid for reads.
            // - The entire range [dst_cbcr .. dst_cbcr + copy_height * stitched_cbcr_stride]
            //   is within the CbCr-plane allocation of the locked stitched pixel buffer and is valid for writes.
            // - The tile and stitched pixel buffers are distinct allocations, so the ranges do not overlap.
            unsafe {
                copy_plane(
                    copy_width,
                    copy_height,
                    tile_cbcr_plane_base,
                    tile_cbcr_stride,
                    dst_cbcr,
                    stitched_cbcr_stride,
                );
            }
        }

        self.mark_tile_as_complete(tile_id);

        Ok(())
    }

    #[expect(clippy::unused_self, reason = "TO BE DONE")]
    pub(crate) fn filter_frame(&self, _stitched_pixel_buffer: &CVPixelBuffer) -> SessionResult<()> {
        // TODO: Implement stitching_filter.
        // In real session, I haven't seen the filter being applied to the buffer.

        Ok(())
    }
}

/// # Safety
///
/// * The entire range from `src_plane_base` to `src_plane_base + copy_height * src_plane_stride`
///   must be in bound of the same allocation and valid for reads.
/// * The entire range from `dst_plane_base` to `dst_plane_base + copy_height * dst_plane_stride`
///   must be in bound of the same allocation and valid for writes.
/// * Memory regions defined by the above ranges must not overlap.
unsafe fn copy_plane(
    copy_width: usize,
    copy_height: usize,
    src_plane_base: *const u8,
    src_plane_stride: usize,
    dst_plane_base: *mut u8,
    dst_plane_stride: usize,
) {
    for row in 0..copy_height {
        // SAFETY: The entire range from `src_plane_base` to `src_plane_base + copy_height * src_plane_stride`
        // is in bound of the same allocation.
        let src = unsafe { src_plane_base.add(row * src_plane_stride) };
        // SAFETY: The entire range from `dst_plane_base` to `dst_plane_base + copy_height * dst_plane_stride`
        // is in bound of the same allocation.
        let dst = unsafe { dst_plane_base.add(row * dst_plane_stride) };

        // SAFETY:
        // - `src` is valid for reads of `copy_width` bytes.
        // - `dst` is a valid for writes of `copy_width` bytes.
        // - The memory regions defined by `src` and `dst` do not overlap.
        unsafe {
            ptr::copy_nonoverlapping(src, dst, copy_width);
        }
    }
}
