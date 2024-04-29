#![doc = include_str!("../README.md")]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

mod framebuffer;
mod pointer;

use alloc::vec::Vec;

use ironvnc_core::Error;

#[rustfmt::skip]
pub use crate::framebuffer::{ImgRegion, Framebuffer, Region, validate_region};
pub use imgref::{Img, ImgExt, ImgRef, ImgRefMut, ImgVec};
pub use rgb::{FromSlice, RGB, RGB8, RGBA8};

pub use crate::pointer::PointerIcon;

pub const COLOR_DARK: RGB8 = RGB8::new(0, 0, 0);
pub const COLOR_WHITE: RGB8 = RGB8::new(0xFF, 0xFF, 0xFF);

/// Encoding decoder trait
pub trait PixelsDecoder: Send + Sync {
    /// Decode input data and set the decoded pixels into the passed rectangle.
    ///
    /// Params:
    /// * `raw_data`: byte slice to the data to decode. `raw_data` is all encoded data for the given rectangle.
    /// * `rectangle`: destination rectangle for the pixels.
    /// * `framebuffer`: current framebuffer. Some encodings (like `RRE`) can require framebuffer data.
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error>;
}

/// Encoding encoder trait
pub trait PixelsEncoder: Send + Sync {
    /// Different encodings encode different information in the result byte vector.
    /// The `Data` associated type specifies what data it needs to encode.
    type Data<'d>;

    /// Takes the input data and encodes it in the result byte vector.
    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error>;
}
