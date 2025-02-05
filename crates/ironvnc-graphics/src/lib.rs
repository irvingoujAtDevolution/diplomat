#![doc = include_str!("../README.md")]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

mod framebuffer;
mod pixel;
mod pointer;

#[rustfmt::skip]
pub use crate::framebuffer::{ImgRegion, Framebuffer, Region, validate_region};
pub use imgref::{Img, ImgExt, ImgRef, ImgRefMut, ImgVec};
pub use pixel::{
    decode_pixel_from_bytes, decode_pixel_from_bytes_scaled, decode_pixel_from_reader, decode_pixel_from_reader_scaled,
    get_decode_pixel_fn, scale_pixel, DecodePixelFn, FromBytes, PixelsDecoder, PixelsEncoder, Primitive, ToBytes, BE,
    LE,
};
pub use rgb::{FromSlice, RGB, RGB8, RGBA8};

pub use crate::pointer::PointerIcon;

pub const COLOR_DARK: RGB8 = RGB8::new(0, 0, 0);
pub const COLOR_WHITE: RGB8 = RGB8::new(0xFF, 0xFF, 0xFF);
