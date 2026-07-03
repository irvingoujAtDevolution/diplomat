#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

mod framebuffer;
mod pixel;
mod pointer;

#[rustfmt::skip]
pub use crate::framebuffer::{
    BYTES_PER_PIXEL, Framebuffer, ImgRegion, PixelLayout, Region, validate_region,
};
pub use imgref::{Img, ImgExt, ImgRef, ImgRefMut, ImgVec};
pub use pixel::{
    BE, DecodePixelFn, FromBytes, LE, PixelsDecoder, PixelsEncoder, Primitive, ToBytes, decode_pixel_from_bytes,
    decode_pixel_from_bytes_scaled, decode_pixel_from_reader, decode_pixel_from_reader_scaled, get_decode_pixel_fn,
    scale_pixel,
};
pub use rgb::{ComponentBytes, FromSlice, RGB, RGB8, RGBA8};

pub use crate::pointer::PointerIcon;

pub const COLOR_DARK: RGB8 = RGB8::new(0, 0, 0);
pub const COLOR_GRAY1: RGB8 = RGB8::new(0x10, 0x10, 0x10);
pub const COLOR_GRAY2: RGB8 = RGB8::new(0x20, 0x20, 0x20);
pub const COLOR_GRAY3: RGB8 = RGB8::new(0x30, 0x30, 0x30);
pub const COLOR_GRAY4: RGB8 = RGB8::new(0x40, 0x40, 0x40);
pub const COLOR_GRAY5: RGB8 = RGB8::new(0x50, 0x50, 0x50);
pub const COLOR_GRAY6: RGB8 = RGB8::new(0x60, 0x60, 0x60);
pub const COLOR_GRAY7: RGB8 = RGB8::new(0x70, 0x70, 0x70);
pub const COLOR_GRAY8: RGB8 = RGB8::new(0x80, 0x80, 0x80);
pub const COLOR_GRAY9: RGB8 = RGB8::new(0x90, 0x90, 0x90);
pub const COLOR_GRAY10: RGB8 = RGB8::new(0xA0, 0xA0, 0xA0);
pub const COLOR_GRAY11: RGB8 = RGB8::new(0xB0, 0xB0, 0xB0);
pub const COLOR_GRAY12: RGB8 = RGB8::new(0xC0, 0xC0, 0xC0);
pub const COLOR_GRAY13: RGB8 = RGB8::new(0xD0, 0xD0, 0xD0);
pub const COLOR_GRAY14: RGB8 = RGB8::new(0xE0, 0xE0, 0xE0);
pub const COLOR_WHITE: RGB8 = RGB8::new(0xFF, 0xFF, 0xFF);
