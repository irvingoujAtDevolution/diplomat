use arbitrary::Arbitrary;
use ironvnc_core::{CheckedPixelFormat, PixelFormat};
use ironvnc_graphics::{Framebuffer, Region};

#[derive(Debug, Clone, Arbitrary)]
pub struct EncodingContext<'a> {
    pub pixel_format: CheckedPixelFormat,
    pub region: Region,
    pub framebuffer: Framebuffer,
    pub data: &'a [u8],
}

#[derive(Debug, Clone, Arbitrary)]
pub struct EncodingContextOld<'a> {
    pub pixel_format: PixelFormat,
    pub region: Region,
    pub framebuffer: Framebuffer,
    pub data: &'a [u8],
}

impl<'a> EncodingContext<'a> {
    pub fn from_old_format(old: EncodingContextOld<'a>) -> Option<Self> {
        Some(Self {
            pixel_format: CheckedPixelFormat::new(old.pixel_format).ok()?,
            region: old.region,
            framebuffer: old.framebuffer,
            data: old.data,
        })
    }
}
