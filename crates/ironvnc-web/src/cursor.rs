//! This module provides utilities for converting decoded VNC cursor images into format, suitable
//! for web usage (namely, base64-encoded PNG with optional scaling).
//!
//! NOTE: This module was ported from `IronRDP` project.

use anyhow::Context;
use base64::Engine;
use ironvnc::graphics::PointerIcon;
use rgb::AsPixels as _;
use wasm_bindgen::JsValue;

#[derive(Debug)]
pub enum CursorStyle {
    Default,
    Hidden,
    Url {
        data: String,
        hotspot_x: u16,
        hotspot_y: u16,
    },
}

/// Convenient wrapper for JS callback for setting cursor style.
pub struct JsSetCursorStyleCallback {
    pub set_cursor_style_callback: js_sys::Function,
    pub set_cursor_style_callback_context: JsValue,
}

impl JsSetCursorStyleCallback {
    pub fn call(&self, style: CursorStyle) {
        let (kind, data, hotspot_x, hotspot_y) = match style {
            CursorStyle::Default => ("default", None, None, None),
            CursorStyle::Hidden => ("hidden", None, None, None),
            CursorStyle::Url {
                data,
                hotspot_x,
                hotspot_y,
            } => ("url", Some(data), Some(hotspot_x), Some(hotspot_y)),
        };

        let args = js_sys::Array::from_iter([
            JsValue::from_str(kind),
            JsValue::from(data),
            JsValue::from_f64(hotspot_x.unwrap_or_default().into()),
            JsValue::from_f64(hotspot_y.unwrap_or_default().into()),
        ]);

        let ret = self
            .set_cursor_style_callback
            .apply(&self.set_cursor_style_callback_context, &args);

        if ret.is_err() {
            error!("Failed to call set_cursor_style_callback");
        }
    }
}

/// Encodes VNC cursor image into format suitable for web usage.
pub fn encode_cursor(pointer: &PointerIcon) -> anyhow::Result<CursorStyle> {
    // Maximum allowed cursor size for browsers is 32x32, because bigger sizes
    // will cause the following issues:
    // - cursors bigger than 128x128 are not supported in browsers.
    // - cursors bigger than 32x32 will default to the system cursor if their
    //   sprite does not fit in the browser's viewport, introducing an abrupt
    //   cursor style change when the cursor is moved to the edge of the
    //   browser window.
    //
    // Therefore, we need to scale the cursor sprite down to 32x32 if it is
    // bigger than that.
    const MAX_CURSOR_SIZE: u16 = 32;
    // INVARIANT: 0 < scale <= 1.0
    // INVARIANT: pointer.width * scale <= MAX_CURSOR_SIZE
    // INVARIANT: pointer.height * scale <= MAX_CURSOR_SIZE
    let scale = if pointer.width() >= pointer.height() && pointer.width() > MAX_CURSOR_SIZE {
        Some(f64::from(MAX_CURSOR_SIZE) / f64::from(pointer.width()))
    } else if pointer.height() > MAX_CURSOR_SIZE {
        Some(f64::from(MAX_CURSOR_SIZE) / f64::from(pointer.height()))
    } else {
        None
    };

    let (png_width, png_height, hotspot_x, hotspot_y, rgba_buffer) = if let Some(scale) = scale {
        // Per invariants: Following conversions will never saturate.
        let scaled_width = f64_to_u16_saturating_cast(f64::from(pointer.width()) * scale);
        let scaled_height = f64_to_u16_saturating_cast(f64::from(pointer.height()) * scale);
        let hotspot_x = f64_to_u16_saturating_cast(f64::from(pointer.hotspot_x()) * scale);
        let hotspot_y = f64_to_u16_saturating_cast(f64::from(pointer.hotspot_y()) * scale);

        // Per invariants: scaled_width * scaled_height * 4 <= 32 * 32 * 4 < usize::MAX
        #[allow(clippy::arithmetic_side_effects)]
        let resized_rgba_buffer_size = usize::from(scaled_width * scaled_height * 4);

        let mut rgba_resized = vec![0u8; resized_rgba_buffer_size];
        let mut resizer = resize::new(
            usize::from(pointer.width()),
            usize::from(pointer.height()),
            usize::from(scaled_width),
            usize::from(scaled_height),
            resize::Pixel::RGBA8P,
            resize::Type::Lanczos3,
        )
        .context("failed to initialize cursor resizer")?;

        resizer
            .resize(pointer.pixels_rgba(), rgba_resized.as_pixels_mut())
            .context("failed to resize cursor")?;

        (scaled_width, scaled_height, hotspot_x, hotspot_y, rgba_resized)
    } else {
        (
            pointer.width(),
            pointer.height(),
            pointer.hotspot_x(),
            pointer.hotspot_y(),
            pointer
                .pixels_rgba()
                .iter()
                .flat_map(|pixel| [pixel.r, pixel.g, pixel.b, pixel.a])
                .collect::<Vec<u8>>(),
        )
    };

    // Encode PNG.
    let mut png_buffer = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_buffer, u32::from(png_width), u32::from(png_height));

        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().context("PNG encoder header write failed")?;
        writer
            .write_image_data(rgba_buffer.as_ref())
            .context("failed to encode pointer PNG")?;
    }

    // Encode PNG into Base64 data URL.
    let mut style = "data:image/png;base64,".to_owned();
    base64::engine::general_purpose::STANDARD.encode_string(png_buffer, &mut style);

    Ok(CursorStyle::Url {
        data: style,
        hotspot_x,
        hotspot_y,
    })
}

#[allow(clippy::cast_sign_loss)]
#[allow(clippy::cast_possible_truncation)]
fn f64_to_u16_saturating_cast(value: f64) -> u16 {
    value as u16
}
