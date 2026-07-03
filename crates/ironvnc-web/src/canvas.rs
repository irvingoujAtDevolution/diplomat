use core::num::NonZeroU32;

use anyhow::{Context as _, anyhow};
use ironvnc::graphics::{BYTES_PER_PIXEL, Framebuffer, PixelLayout, Region};
use wasm_bindgen::{Clamped, JsCast as _};
#[cfg(feature = "bench")]
use web_sys::Performance;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageData};

/// Render-stage accumulators (milliseconds + counts) collected by the production render path
/// itself when compiled with the `bench` feature. `extract_ms` and `convert_ms` are zero-filled
/// stubs retained for bench output schema compatibility.
#[cfg(feature = "bench")]
#[derive(Default, Clone, Copy)]
pub(crate) struct RenderStats {
    pub extract_ms: f64,
    pub convert_ms: f64,
    /// Row packing (sub-width regions) plus `ImageData` construction and `put_image_data` blit.
    pub present_ms: f64,
    pub rects: u64,
    pub pixels: u64,
    pub resizes: u64,
}

/// Web render surface. Owns the HTML canvas element's 2D context and a reusable scratch buffer
/// for sub-width dirty regions.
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

    /// Blits `region` of `framebuffer` onto the canvas. `framebuffer` must use
    /// [`PixelLayout::Rgba`] — the full-width fast path hands the native bytes straight to
    /// `ImageData`, which is RGBA, so any other layout would swap R and B.
    ///
    /// Errors when `region` does not lie within `framebuffer`; a resize can be processed while
    /// updates for the old geometry are still queued, so stale regions must be skippable rather
    /// than silently blit with a wrong stride.
    pub(crate) fn draw(&mut self, framebuffer: &Framebuffer, region: Region) -> anyhow::Result<()> {
        let in_bounds = region
            .left
            .checked_add(region.width)
            .zip(region.top.checked_add(region.height))
            .is_some_and(|(right, bottom)| right <= framebuffer.width() && bottom <= framebuffer.height());
        anyhow::ensure!(in_bounds, "draw region lies outside the framebuffer");
        debug_assert_eq!(framebuffer.layout(), PixelLayout::Rgba, "canvas ImageData is RGBA");

        #[cfg(feature = "bench")]
        let t0 = self.perf.now();

        if region.left == 0 && region.width == framebuffer.width() {
            // Full-width rows are contiguous in the RGBA8 backing buffer, so a single slice of
            // as_native_bytes() feeds ImageData directly: zero copy, zero conversion.
            let bytes_per_row = framebuffer
                .width()
                .checked_mul(BYTES_PER_PIXEL)
                .context("framebuffer row byte width overflows")?;
            let start = region
                .top
                .checked_mul(bytes_per_row)
                .context("region byte offset overflows")?;
            let end = start
                .checked_add(
                    region
                        .height
                        .checked_mul(bytes_per_row)
                        .context("region byte length overflows")?,
                )
                .context("region byte end overflows")?;
            blit(&self.ctx, &framebuffer.as_native_bytes()[start..end], &region)?;
        } else {
            let needed = region
                .width
                .checked_mul(region.height)
                .and_then(|px| px.checked_mul(BYTES_PER_PIXEL))
                .context("dirty region size overflows usize")?;
            if self.rgba.len() < needed {
                self.rgba.resize(needed, 0);
            }
            framebuffer
                .copy_sub_image(
                    region.left,
                    region.top,
                    region.width,
                    region.height,
                    &mut self.rgba[..needed],
                )
                .context("copy dirty region")?;
            blit(&self.ctx, &self.rgba[..needed], &region)?;
        }

        #[cfg(feature = "bench")]
        {
            self.stats.present_ms += self.perf.now() - t0;
            self.stats.rects += 1;
            self.stats.pixels +=
                u64::try_from(region.width).unwrap_or(u64::MAX) * u64::try_from(region.height).unwrap_or(u64::MAX);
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

    /// Returns the current high-resolution timestamp in milliseconds via `performance.now()`.
    #[cfg(feature = "bench")]
    pub(crate) fn now(&self) -> f64 {
        self.perf.now()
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
fn blit(ctx: &CanvasRenderingContext2d, rgba: &[u8], region: &Region) -> anyhow::Result<()> {
    let width = u32::try_from(region.width).context("region width exceeds u32")?;
    let height = u32::try_from(region.height).context("region height exceeds u32")?;
    let left = u32::try_from(region.left).context("region left exceeds u32")?;
    let top = u32::try_from(region.top).context("region top exceeds u32")?;

    let image = ImageData::new_with_u8_clamped_array_and_sh(Clamped(rgba), width, height)
        .map_err(|err| anyhow!("ImageData::new failed: {err:?}"))?;
    ctx.put_image_data(&image, f64::from(left), f64::from(top))
        .map_err(|err| anyhow!("put_image_data failed: {err:?}"))?;
    Ok(())
}
