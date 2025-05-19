mod zlib_16gray;
mod zlib_halftone;

use ironvnc_core::PixelFormat;
use ironvnc_graphics::ImgRefMut;
use rgb::RGB8;

#[rustfmt::skip]
pub use zlib_16gray::*;
pub use zlib_halftone::*;

type PixelsScaleFn = fn(ImgRefMut<RGB8>, PixelFormat);
type PixelScaleFn = fn(RGB8, PixelFormat) -> RGB8;
