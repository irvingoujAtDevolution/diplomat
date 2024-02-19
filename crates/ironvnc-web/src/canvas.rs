use std::num::NonZeroU32;

use anyhow::anyhow;
use ironvnc::graphics::ImgRegion;
use web_sys::HtmlCanvasElement;

type Surface = softbuffer::Surface<softbuffer::NoDisplayHandle, softbuffer::NoWindowHandle>;

pub(crate) struct Canvas {
    width: u32,
    is_resizable: bool,
    surface: Surface,
}

impl Canvas {
    pub(crate) fn new(render_canvas: HtmlCanvasElement, width: u32, height: u32) -> anyhow::Result<Self> {
        render_canvas.set_width(width);
        render_canvas.set_height(height);

        #[cfg(target_arch = "wasm32")]
        let mut surface = {
            use softbuffer::SurfaceExtWeb as _;
            softbuffer::Surface::from_canvas(render_canvas).expect("surface")
        };

        #[cfg(not(target_arch = "wasm32"))]
        let mut surface = {
            fn stub(_: HtmlCanvasElement) -> Surface {
                unimplemented!()
            }

            stub(render_canvas)
        };

        surface
            .resize(NonZeroU32::new(width).unwrap(), NonZeroU32::new(height).unwrap())
            .expect("surface resize");

        Ok(Self {
            width,
            surface,
            is_resizable: false,
        })
    }

    pub(crate) fn draw(&mut self, region: &ImgRegion) -> anyhow::Result<()> {
        let mut dst = self.surface.buffer_mut().expect("surface buffer");

        // NOTE: Since softbuffer is using u32, we really mean the width, not the stride
        let surface_width = usize::try_from(self.width).unwrap();

        for (dst_row, src_row) in dst
            .chunks_exact_mut(surface_width)
            .skip(region.top())
            .zip(region.pixels().rows())
        {
            // TODO(@CBenoit): if softbuffer allows us to work with &[u8] instead,
            //     we can use `rgb::AsPixels` trait to get a nice performance boost
            //     https://docs.rs/rgb/latest/rgb/trait.AsPixels.html
            //     We need to stay tuned for softbuffer API updates.
            //     Relevant issue: https://github.com/rust-windowing/softbuffer/issues/98
            // See also: https://github.com/Devolutions/IronVNC/pull/212#discussion_r1418026517

            dst_row
                .iter_mut()
                .skip(region.left())
                .zip(src_row)
                .for_each(|(dst, src)| {
                    // Alpha is expected to be always 0.
                    // From softbuffer(https://docs.rs/softbuffer/latest/softbuffer/struct.Buffer.html) documentation:
                    //     Within each u32 the highest order 8 bits are to be set to 0.
                    //     The next highest order 8 bits are the red channel, then the green channel, and
                    //     then the blue channel in the lowest-order 8 bits. See the examples for
                    //     one way to build this format using bitwise operations.
                    //
                    //     Pixel format (u32):
                    //     00000000RRRRRRRRGGGGGGGGBBBBBBBB
                    //     0: Bit is 0 R: Red channel G: Green channel B: Blue channel

                    *dst = u32::from_be_bytes([0, src.r, src.g, src.b]);
                });
        }

        let damage_region = softbuffer::Rect {
            x: u32::try_from(region.left()).unwrap(),
            y: u32::try_from(region.top()).unwrap(),
            width: NonZeroU32::new(u32::try_from(region.width()).unwrap()).unwrap(),
            height: NonZeroU32::new(u32::try_from(region.height()).unwrap()).unwrap(),
        };

        // Present the buffer, actually drawing into the window
        dst.present_with_damage(&[damage_region]).expect("buffer present");

        Ok(())
    }

    pub fn set_resizable(&mut self, enabled: bool) {
        self.is_resizable = enabled;
    }

    pub fn resize(&mut self, width: NonZeroU32, height: NonZeroU32) -> anyhow::Result<()> {
        if self.is_resizable {
            self.surface
                .resize(width, height)
                .map_err(|err| anyhow!("canvas resize failed: {err}"))?;
            self.width = width.get();
        }

        Ok(())
    }
}
