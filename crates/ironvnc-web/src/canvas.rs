use core::num::NonZeroU32;

use anyhow::{Context as _, anyhow};
use ironvnc::graphics::ImgRegion;
use wasm_bindgen::{Clamped, JsCast as _};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageData};

/// Production web render surface. Owns the canvas's 2D context and a reusable RGBA scratch buffer:
/// each dirty region's RGB8 pixels are packed to RGBA (alpha 255) in a single pass into the scratch,
/// then blitted with `put_image_data`.
///
/// This replaced a softbuffer-backed path that did RGB8 → u32 `0RGB` (our convert) and then let
/// softbuffer repack u32 → RGBA per frame into a freshly allocated buffer — two pixel passes plus a
/// per-frame allocation. The direct path is roughly 2.6× faster overall (present/blit ~15×) with
/// byte-identical output.
pub(crate) struct Canvas {
    canvas: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
    rgba: Vec<u8>,
}

impl Canvas {
    pub(crate) fn new(render_canvas: HtmlCanvasElement, width: NonZeroU32, height: NonZeroU32) -> anyhow::Result<Self> {
        render_canvas.set_width(width.get());
        render_canvas.set_height(height.get());
        let ctx = context_2d(&render_canvas)?;
        Ok(Self {
            canvas: render_canvas,
            ctx,
            rgba: Vec::new(),
        })
    }

    pub(crate) fn draw(&mut self, region: &ImgRegion) -> anyhow::Result<()> {
        let needed = region
            .width()
            .get()
            .checked_mul(region.height().get())
            .and_then(|pixels| pixels.checked_mul(4))
            .context("dirty region size overflows usize")?;
        if self.rgba.len() < needed {
            self.rgba.resize(needed, 0);
        }
        convert_rgba(&mut self.rgba[..needed], region);
        blit(&self.ctx, &self.rgba[..needed], region)
    }

    /// Setting width/height resets the backing store; the 2D context persists.
    pub(crate) fn resize(&mut self, width: NonZeroU32, height: NonZeroU32) -> anyhow::Result<()> {
        self.canvas.set_width(width.get());
        self.canvas.set_height(height.get());
        Ok(())
    }
}

/// Packs the region's RGB8 pixels into `dst` as RGBA (alpha 255), one pass. `dst` must be exactly
/// `region.width() * region.height() * 4` bytes.
fn convert_rgba(dst: &mut [u8], region: &ImgRegion) {
    for (out, src) in dst.chunks_exact_mut(4).zip(region.pixels().rows().flatten()) {
        out[0] = src.r;
        out[1] = src.g;
        out[2] = src.b;
        out[3] = 255;
    }
}

/// Acquires the canvas 2D context.
fn context_2d(canvas: &HtmlCanvasElement) -> anyhow::Result<CanvasRenderingContext2d> {
    canvas
        .get_context("2d")
        .map_err(|err| anyhow!("get_context(\"2d\") failed: {err:?}"))?
        .ok_or_else(|| anyhow!("canvas has no 2d context"))?
        .dyn_into::<CanvasRenderingContext2d>()
        .map_err(|_| anyhow!("2d context is not a CanvasRenderingContext2d"))
}

/// Blits `rgba` (a `region`-sized RGBA buffer) onto the canvas at the region's origin.
fn blit(ctx: &CanvasRenderingContext2d, rgba: &[u8], region: &ImgRegion) -> anyhow::Result<()> {
    let width = u32::try_from(region.width().get()).context("region width exceeds u32")?;
    let height = u32::try_from(region.height().get()).context("region height exceeds u32")?;
    let left = u32::try_from(region.left()).context("region left exceeds u32")?;
    let top = u32::try_from(region.top()).context("region top exceeds u32")?;

    let image = ImageData::new_with_u8_clamped_array_and_sh(Clamped(rgba), width, height)
        .map_err(|err| anyhow!("ImageData::new failed: {err:?}"))?;
    ctx.put_image_data(&image, f64::from(left), f64::from(top))
        .map_err(|err| anyhow!("put_image_data failed: {err:?}"))?;
    Ok(())
}
