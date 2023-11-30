#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

mod framebuffer;
pub mod raw; // TODO(@CBenoit): move to ironvnc-rfc6143-impl
pub mod zlib; // TODO(@CBenoit): move to ironvnc-rfbext-impl

#[rustfmt::skip]
pub use crate::framebuffer::{Color, Framebuffer, Rectangle};

use alloc::vec::Vec;

use ironvnc_pdu::Error;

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

/// Encoding encoder trait
pub trait PixelsEncoder: Send + Sync {
    /// Different encodings encode different information in the result byte vector.
    /// The `Data` associated type specifies what data it needs to encode.
    type Data<'d>;

    /// Takes the input data and encodes it in the result byte vector.
    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error>;
}
