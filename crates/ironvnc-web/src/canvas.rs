use core::num::NonZeroU32;

use anyhow::{Context as _, anyhow};
use ironvnc::graphics::ImgRegion;
use wasm_bindgen::{Clamped, JsCast as _};
#[cfg(feature = "bench")]
use web_sys::Performance;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageData};

/// Render-stage accumulators (milliseconds + counts) collected by the production render path
/// itself when compiled with the `bench` feature. `extract_ms` is fed by the session event drain
/// (`session::poll_session_events`); the rest by [`Canvas::draw`] and [`Canvas::resize`].
#[cfg(feature = "bench")]
#[derive(Default, Clone, Copy)]
pub(crate) struct RenderStats {
    /// `extract_partial_image` sub-image copy of the dirty region.
    pub extract_ms: f64,
    /// RGB8 → RGBA (alpha 255) pack into the scratch buffer.
    pub convert_ms: f64,
    /// `ImageData` construction + `put_image_data` blit.
    pub present_ms: f64,
    pub rects: u64,
    pub pixels: u64,
    pub resizes: u64,
}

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
    #[cfg(feature = "bench")]
    perf: Performance,
    #[cfg(feature = "bench")]
    pub(crate) stats: RenderStats,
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
            #[cfg(feature = "bench")]
            perf: web_sys::window()
                .context("no window")?
                .performance()
                .context("no performance")?,
            #[cfg(feature = "bench")]
            stats: RenderStats::default(),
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

        #[cfg(feature = "bench")]
        let t0 = self.perf.now();
        convert_rgba(&mut self.rgba[..needed], region);
        #[cfg(feature = "bench")]
        let t1 = self.perf.now();
        blit(&self.ctx, &self.rgba[..needed], region)?;
        #[cfg(feature = "bench")]
        {
            self.stats.convert_ms += t1 - t0;
            self.stats.present_ms += self.perf.now() - t1;
            self.stats.rects += 1;
            self.stats.pixels += u64::try_from(region.width().get() * region.height().get()).unwrap_or(u64::MAX);
        }

        Ok(())
    }

    /// Setting width/height resets the backing store; the 2D context persists.
    pub(crate) fn resize(&mut self, width: NonZeroU32, height: NonZeroU32) -> anyhow::Result<()> {
        self.canvas.set_width(width.get());
        self.canvas.set_height(height.get());
        #[cfg(feature = "bench")]
        {
            self.stats.resizes += 1;
        }
        Ok(())
    }

    /// `performance.now()` for stage timing outside `Canvas` (e.g. the extract step in the session
    /// event drain), so callers don't need their own `Performance` handle.
    #[cfg(feature = "bench")]
    pub(crate) fn now(&self) -> f64 {
        self.perf.now()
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
