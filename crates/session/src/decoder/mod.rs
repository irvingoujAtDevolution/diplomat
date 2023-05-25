mod raw;
mod zlib;

use alloc::boxed::Box;

use ironvnc_pdu::encoding::EncodingType;
use ironvnc_pdu::pixel_format::PixelFormat;
pub use raw::RawDecoder;
pub use zlib::ZlibDecoder;

use crate::framebuffer::{Framebuffer, Rectangle};
use crate::Error;

/// Encoding decoder trait
pub trait PixelsDecoder: Send + Sync {
    /// Decode input data and set the decoded pixels into the passed rectangle.
    ///
    /// Params:
    /// * `raw_data`: byte slice to the data to decode. `raw_data` is all encoded data for the given rectangle.
    /// * `rectangle`: destination rectangle for the pixels.
    /// * `framebuffer`: current framebuffer. Some encodings (like `RRE`) can require framebuffer data.
    fn decode(&mut self, raw_data: &[u8], framebuffer: &Framebuffer, rectangle: &mut Rectangle) -> Result<(), Error>;
}

pub fn decoder(encoding_type: EncodingType, pixel_format: PixelFormat) -> Box<dyn PixelsDecoder> {
    match encoding_type {
        EncodingType::Raw => Box::new(RawDecoder::new(pixel_format)),
        EncodingType::Zlib => Box::new(ZlibDecoder::new(RawDecoder::new(pixel_format))),
    }
}
