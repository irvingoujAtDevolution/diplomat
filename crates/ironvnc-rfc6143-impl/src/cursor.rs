use anyhow::{Context as _, bail};
use ironvnc_core::{EncodingId, ReadCursor, RectangleHeader};
use ironvnc_graphics::{Framebuffer, PixelLayout, PixelsDecoder as _, PointerIcon, Region};
use ironvnc_rfc6143_pdu::encoding::CursorImage;
use ironvnc_session::{DisplayCtx, RectangleHandler, SessionEvent};
use rgb::{RGB8, RGBA8};
use tracing::{trace, warn};

use crate::raw::RawDecoder;

/// Handler for the cursor pseudo-encoding (rectangle handler). Decodes cursor image internally and
/// notifies the client via the session event.
pub(crate) struct CursorImageDecoder {
    decoder: RawDecoder,
}

impl CursorImageDecoder {
    pub(crate) fn new(decoder: RawDecoder) -> Self {
        Self { decoder }
    }

    fn decode_cursor_image(
        &mut self,
        header: &RectangleHeader,
        image: &CursorImage<'_>,
        out: &mut PointerIcon,
    ) -> anyhow::Result<()> {
        let hotspot_x = header.x_position;
        let hotspot_y = header.y_position;
        let width = header.width;
        let height = header.height;
        let pixels_rgb = image.pixels();
        let bitmask = image.bitmask();

        let bitmask_stride = usize::from(width).div_ceil(8);

        assert_eq!(
            header.encoding_type,
            EncodingId::CURSOR,
            "Unexpected encoding type in header"
        );

        // This check is required because `Framebuffer::new` could panic with zeroed dimensions.
        if width == 0 || height == 0 {
            bail!("Cursor image has zero width or height");
        }

        let mut framebuffer = Framebuffer::new(width.into(), height.into(), PixelLayout::Rgba, RGB8::default());

        self.decoder
            .decode(
                pixels_rgb,
                Region {
                    left: 0,
                    top: 0,
                    width: width.into(),
                    height: height.into(),
                },
                &mut framebuffer,
            )
            .context("Failed to decode cursor image")?;

        let out_buffer = out.init_with_capacity(usize::from(width) * usize::from(height));

        let sprite = framebuffer.to_rgb_image();
        let sprite = sprite.as_ref();
        sprite.rows().enumerate().for_each(|(row, stride)| {
            stride.iter().copied().enumerate().for_each(|(col, pixel)| {
                let bitmask_bit = col % 8;

                // INVARIANT: 0 <= bitmask_stride * row + col / 8 < bitmask.len()
                let bitmask_idx = row
                    .checked_mul(bitmask_stride)
                    .expect("row * bitmask_stride is expected to always fit usize")
                    .checked_add(col / 8)
                    .expect("row * bitmask_stride + col / 8 is expected to always fit usize");

                let pixel_visible = bitmask[bitmask_idx] & (0x80 >> bitmask_bit) != 0;
                out_buffer.push(RGBA8::new(pixel.r, pixel.g, pixel.b, 0xFF * u8::from(pixel_visible)));
            });
        });

        out.commit(hotspot_x, hotspot_y, width, height);

        Ok(())
    }
}

impl RectangleHandler for CursorImageDecoder {
    fn interest(&self) -> EncodingId {
        EncodingId::CURSOR
    }

    fn handle(
        &mut self,
        ctx: &mut ironvnc_session::SessionCtx,
        header: RectangleHeader,
        payload: &[u8],
        _out: &mut ironvnc_core::WriteBuf,
    ) -> anyhow::Result<()> {
        let DisplayCtx { pixel_format, .. } = &ctx.current_display();

        if header.width == 0 || header.height == 0 {
            // Some servers (e.g. TightVNC) could sent empty cursor image PDU.
            ctx.event_queue.enqueue(SessionEvent::PointerHidden);
            return Ok(());
        }

        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#cursor-pseudo-encoding
        // > The server sets the cursor shape by sending a pseudo-rectangle with the Cursor pseudo-encoding
        // > as part of an update.

        let mut payload = ReadCursor::new(payload);
        let pdu = match CursorImage::decode(&mut payload, pixel_format, header.width, header.height) {
            Ok(cursor_image) => {
                trace!(
                    cursor_bitmask_len = cursor_image.bitmask().len(),
                    cursor_pixels_len = cursor_image.pixels().len(),
                    "Got a cursor image",
                );

                cursor_image
            }
            Err(error) => {
                warn!(%error, "Got invalid cursor image");
                return Ok(());
            }
        };

        match self.decode_cursor_image(&header, &pdu, &mut ctx.pointer_icon) {
            Ok(()) => ctx.event_queue.enqueue(SessionEvent::PointerIconChanged),
            Err(error) => warn!(%error, "Failed to decode cursor image"),
        };

        Ok(())
    }
}
