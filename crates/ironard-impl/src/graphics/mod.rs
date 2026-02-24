mod zlib_16gray;
mod zlib_halftone;
mod zlib_thousands;

use ironvnc_core::CheckedPixelFormat;
use ironvnc_graphics::ImgRefMut;
use rgb::RGB8;
pub use zlib_16gray::{ZLIB_16GRAY_COLOR_PALETTE_BPP32, Zlib16GrayDecoder, Zlib16GrayEncoder};
pub use zlib_halftone::{ZLIB_HALFTONE_COLOR_PALETTE_BPP32, ZlibHalftoneDecoder, ZlibHalftoneEncoder};
pub use zlib_thousands::{ZlibThousandsDecoder, ZlibThousandsEncoder};

type PixelsScaleFn = fn(ImgRefMut<'_, RGB8>, CheckedPixelFormat);
type PixelScaleFn = fn(RGB8, CheckedPixelFormat) -> RGB8;
