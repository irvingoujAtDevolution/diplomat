use std::collections::BTreeMap;

use anyhow::{Context as _, bail};
use ironard_pdu::ArdCursorImageAlpha;
use ironvnc_compression::zlib;
use ironvnc_core::{Decode as _, EncodingId, RectangleHeader, WriteBuf};
use ironvnc_graphics::{Framebuffer, PixelLayout, PixelsDecoder as _, PointerIcon, Region};
use ironvnc_rfc6143_impl::raw::RawDecoder;
use ironvnc_session::{RectangleHandler, SessionEvent};
use rgb::{RGB8, RGBA8};
use tracing::{error, trace, warn};

/// Handler for the ARD cursor pseudo-encoding (rectangle handler). Decodes cursor image internally
/// and notifies the client via the session event.
pub(crate) struct ArdCursorImageDecoder {
    decoder: RawDecoder,
    cache: BTreeMap<u32, PointerIcon>,
}

impl ArdCursorImageDecoder {
    pub(crate) fn new(decoder: RawDecoder) -> Self {
        Self {
            decoder,
            cache: Default::default(),
        }
    }

    fn decode_cursor_image(
        &mut self,
        header: &RectangleHeader,
        bytes_per_pixel: usize,
        buffer: &[u8],
        out: &mut PointerIcon,
    ) -> anyhow::Result<()> {
        let hotspot_x = header.x_position;
        let hotspot_y = header.y_position;
        let width = usize::from(header.width);
        let height = usize::from(header.height);

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "already checked in the `ArdCursorImageDecoder::handle`"
        )]
        let num_pixels = width * height;

        let color_data_length = num_pixels
            .checked_mul(bytes_per_pixel)
            .context("cursor color data buffer length is too big")?;
        // Alpha channel represented separately from color data.
        let bitmask_data_length = num_pixels;

        let expected_buffer_length = color_data_length
            .checked_add(bitmask_data_length)
            .context("cursor image buffer length is too big")?;
        if buffer.len() < expected_buffer_length {
            let actual_buffer_length = buffer.len();
            error!(
                expected_buffer_length,
                actual_buffer_length, "Received ARD cursor image with invalid buffer length"
            );
            bail!("Invalid cursor image buffer length");
        }

        let mut framebuffer = Framebuffer::new(width, height, PixelLayout::Rgba, RGB8::default());

        self.decoder.decode(
            &buffer[..color_data_length],
            Region {
                left: 0,
                top: 0,
                width,
                height,
            },
            &mut framebuffer,
        )?;

        let out_buffer = out.init_with_capacity(num_pixels);

        let sprite = framebuffer.to_rgb_image();
        let sprite = sprite.as_ref();
        sprite.rows().enumerate().for_each(|(row, stride)| {
            stride.iter().copied().enumerate().for_each(|(col, pixel)| {
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "the calculated index is always within the buffer length, so it can't overflow"
                )]
                let alpha = buffer[color_data_length + row * width + col];

                // Avoid division by zero
                let alpha_div = if alpha == 0 { 1 } else { alpha };

                // ARD cursor image format uses premultiplied alpha, therefore we need to reverse
                // this operation to avoid alpha blending artifacts.
                let reverse_alpha_premultiplied = |color: u8| {
                    // INVARIANT: 0 <= color * 255 / alpha_div <= 255
                    #[expect(clippy::as_conversions, reason = "`f64 as u8` cast is safe due the INVARIANT above")]
                    {
                        (f64::from(color) * 255.0 / f64::from(alpha_div)) as u8
                    }
                };

                out_buffer.push(RGBA8::new(
                    reverse_alpha_premultiplied(pixel.r),
                    reverse_alpha_premultiplied(pixel.g),
                    reverse_alpha_premultiplied(pixel.b),
                    alpha,
                ));
            });
        });

        out.commit(hotspot_x, hotspot_y, header.width, header.height);

        Ok(())
    }
}

impl RectangleHandler for ArdCursorImageDecoder {
    fn interest(&self) -> EncodingId {
        EncodingId::ARD_CURSOR_IMAGE_ALPHA
    }

    fn handle(
        &mut self,
        ctx: &mut ironvnc_session::SessionCtx,
        header: RectangleHeader,
        payload: &[u8],
        _out: &mut WriteBuf,
    ) -> anyhow::Result<()> {
        let cursor_image = match ArdCursorImageAlpha::decode(payload) {
            Ok(cursor_image) => {
                trace!(
                    cursor_id = cursor_image.cursor_id,
                    encoded_cursor_len = cursor_image.cursor.len(),
                    width = header.width,
                    height = header.height,
                    "Got ARD cursor image",
                );

                cursor_image
            }
            Err(error) => {
                warn!(%error, "Got invalid ARD cursor image");
                return Ok(());
            }
        };

        // Special case for handling cached cursor images.
        if cursor_image.cursor.is_empty() {
            match self.cache.get(&cursor_image.cursor_id) {
                Some(icon) => {
                    ctx.pointer_icon = icon.clone();
                    ctx.event_queue.enqueue(SessionEvent::PointerIconChanged);
                    return Ok(());
                }
                None => {
                    warn!(cursor_id = cursor_image.cursor_id, "Missing cached ARD cursor image");
                    return Ok(());
                }
            }
        }

        if header.width == 0 || header.height == 0 {
            // In theory, ARD could not send a cursor image PDU with zero dimensions, but just to
            // be sure, we handle this case gracefully.
            ctx.event_queue.enqueue(SessionEvent::PointerHidden);

            warn!("ARD sent cursor image with zero dimensions");
            return Ok(());
        }

        // Create new empty icon or reuse the existing one to reduce allocations.
        let mut pointer_icon = self
            .cache
            .remove(&cursor_image.cursor_id)
            .unwrap_or_else(PointerIcon::new_empty);

        let bytes_per_pixel = usize::from(ctx.current_display().pixel_format.bytes_per_pixel());

        let num_pixels = usize::from(header.width)
            .checked_mul(usize::from(header.height))
            .context("cursor width and height are too big")?;

        let color_buffer_size = num_pixels
            .checked_mul(bytes_per_pixel)
            .context("cursor color buffer size is too big")?;
        let alpha_buffer_size = num_pixels;

        let buffer_size = color_buffer_size
            .checked_add(alpha_buffer_size)
            .context("cursor image buffer size is too big")?;

        let mut zlib_decompressor = zlib::Decompressor::new(zlib::DecompressionConfig::default().with_header());

        let mut decompressed = WriteBuf::from_vec(Vec::with_capacity(buffer_size));

        zlib_decompressor
            .decompress(cursor_image.cursor.as_bytes(), &mut decompressed)
            .context("ARD cursor image decompression")?;

        match self.decode_cursor_image(&header, bytes_per_pixel, decompressed.filled(), &mut pointer_icon) {
            Ok(()) => {
                // Update cache and session.
                self.cache.insert(cursor_image.cursor_id, pointer_icon.clone());
                ctx.pointer_icon = pointer_icon;
                ctx.event_queue.enqueue(SessionEvent::PointerIconChanged)
            }
            Err(error) => {
                // We keep cache entry empty at this point, and do not update the cursor.
                warn!(%error, "Failed to decode cursor image");
            }
        };

        Ok(())
    }
}
