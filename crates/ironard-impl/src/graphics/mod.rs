mod zlib_16gray;
mod zlib_halftone;
mod zlib_thousands;

use ironvnc_core::PixelFormat;
use ironvnc_graphics::ImgRefMut;
use rgb::RGB8;
pub use zlib_16gray::{ZLIB_16GRAY_COLOR_PALETTE_BPP32, Zlib16GrayDecoder, Zlib16GrayEncoder};
pub use zlib_halftone::{ZLIB_HALFTONE_COLOR_PALETTE_BPP32, ZlibHalftoneDecoder, ZlibHalftoneEncoder};
pub use zlib_thousands::{ZLIB_THOUSANDS_SOURCE_PIXEL_FORMAT, ZlibThousandsDecoder, ZlibThousandsEncoder};

type PixelsScaleFn = fn(ImgRefMut<'_, RGB8>, PixelFormat);
type PixelScaleFn = fn(RGB8, PixelFormat) -> RGB8;
