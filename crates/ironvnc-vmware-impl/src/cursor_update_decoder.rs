use ironvnc_core::{EncodingId, Error, RectangleHeader, WriteBuf};
use ironvnc_graphics::{Framebuffer, PixelLayout, PixelsDecoder, RGB8, RGBA8, Region, validate_region};
use ironvnc_rfc6143_impl::raw::RawDecoder;
use ironvnc_session::{RectangleHandler, SessionCtx, SessionEvent, SessionResult};
use ironvnc_vmware_pdu::server_messages::VmrcCursorUpdate;
use tracing::{trace, warn};

pub struct VmrcCursorUpdateDecoder {
    decoder: RawDecoder,
}

impl VmrcCursorUpdateDecoder {
    pub fn new(decoder: RawDecoder) -> Self {
        Self { decoder }
    }
}

impl PixelsDecoder for VmrcCursorUpdateDecoder {
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        validate_region(&region, framebuffer)?;

        let size = usize::from(self.decoder.source_pixel_format().bytes_per_pixel()) * region.width * region.height;

        let cursor_update = VmrcCursorUpdate::decode_cursor(raw_data, size)?;

        match cursor_update {
            VmrcCursorUpdate::Classic { inner } => {
                // FreeVNC uses only and_mask to create a picture of a cursor
                // which is passed to a callback alongside a xor_mask.
                // Meanwhile, in NativeSession xor_mask is ignored.
                //
                // FreeVNC reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/dotnet/DevolutionsVnc.c#L330-L361
                // NativeSession reference: https://github.com/Devolutions/NativeSessions/blob/11fa5a04ee1b2356f4b5876dbb8e03f1917ba905/Protocols/Vnc/Devolutions.Vnc.Windows/VncSession.Cursor.cs#L13-L16
                self.decoder.decode(inner.and_mask(), region, framebuffer)?;
            }
            VmrcCursorUpdate::Alpha { inner } => {
                self.decoder.decode(inner.cursor_bytes(), region, framebuffer)?;
            }
        }

        Ok(())
    }
}

impl RectangleHandler for VmrcCursorUpdateDecoder {
    fn interest(&self) -> EncodingId {
        EncodingId::VMWARE_CURSOR
    }

    fn handle(
        &mut self,
        ctx: &mut SessionCtx,
        header: RectangleHeader,
        payload: &[u8],
        _: &mut WriteBuf,
    ) -> SessionResult<()> {
        if header.width == 0 || header.height == 0 {
            ctx.event_queue.enqueue(SessionEvent::PointerHidden);
            return Ok(());
        }

        let hotspot_x = header.x_position;
        let hotspot_y = header.y_position;
        let width = header.width;
        let height = header.height;

        let mut framebuffer = Framebuffer::new(width.into(), height.into(), PixelLayout::Rgba, RGB8::default());

        match self.decode(
            payload,
            Region {
                left: 0,
                top: 0,
                width: width.into(),
                height: height.into(),
            },
            &mut framebuffer,
        ) {
            Ok(_) => {
                trace!(width = header.width, height = header.height, "Got VMRC cursor image");
            }
            Err(error) => {
                warn!(%error, "Got invalid VMRC cursor image");
                return Ok(());
            }
        }

        let buf = ctx.pointer_icon.init_with_capacity(usize::from(width * height));
        let sprite = framebuffer.to_rgb_image();
        sprite
            .as_ref()
            .pixels()
            .for_each(|item| buf.push(RGBA8::new(item.r, item.g, item.b, 255)));

        ctx.pointer_icon.commit(hotspot_x, hotspot_y, width, height);
        ctx.event_queue.enqueue(SessionEvent::PointerIconChanged);

        Ok(())
    }
}
