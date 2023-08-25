#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;
mod framebuffer;

pub use crate::framebuffer::{Color, Framebuffer, Rectangle};

/// Encoding decoder trait
pub trait PixelsDecoder: Send + Sync {
    /// Decode input data and set the decoded pixels into the passed rectangle.
    ///
    /// Params:
    /// * `raw_data`: byte slice to the data to decode. `raw_data` is all encoded data for the given rectangle.
    /// * `rectangle`: destination rectangle for the pixels.
    /// * `framebuffer`: current framebuffer. Some encodings (like `RRE`) can require framebuffer data.
    fn decode(
        &mut self,
        raw_data: &[u8],
        framebuffer: &Framebuffer,
        rectangle: &mut Rectangle,
    ) -> Result<(), ironvnc_pdu::Error>;
}
