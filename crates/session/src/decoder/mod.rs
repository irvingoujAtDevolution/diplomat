mod raw;
mod zlib;

use alloc::boxed::Box;
use alloc::format;

use ironard_mvs::MvsDecoder;
use ironvnc_graphics::PixelsDecoder;
use ironvnc_pdu::encoding::EncodingType;
use ironvnc_pdu::pixel_format::PixelFormat;

// move RawDecoder and ZlibDecoder to ironvnc_graphics?
#[rustfmt::skip]
pub use raw::RawDecoder;
pub use zlib::ZlibDecoder;

use crate::{Error, SessionResult};

const RAW_ENCODING: &str = "raw";
const ZLIB_ENCODING: &str = "zlib";
const MVS_ENCODING: &str = "mvs";

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum ImageEncoding {
    Raw,
    Zlib,
    Mvs,
}

impl TryFrom<EncodingType> for ImageEncoding {
    type Error = Error;

    fn try_from(value: EncodingType) -> Result<Self, Self::Error> {
        match value {
            EncodingType::RAW => Ok(Self::Raw),
            EncodingType::ZLIB => Ok(Self::Zlib),
            EncodingType::MVS => Ok(Self::Mvs),
            other => Err(Error::new("Unknown image encoding type")
                .with_reason(format!("{other:?} can not present an image encoding").into())),
        }
    }
}

impl From<ImageEncoding> for EncodingType {
    fn from(value: ImageEncoding) -> Self {
        match value {
            ImageEncoding::Raw => EncodingType::RAW,
            ImageEncoding::Zlib => EncodingType::ZLIB,
            ImageEncoding::Mvs => EncodingType::MVS,
        }
    }
}

impl TryFrom<&str> for ImageEncoding {
    type Error = Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            RAW_ENCODING => Ok(Self::Raw),
            ZLIB_ENCODING => Ok(Self::Zlib),
            MVS_ENCODING => Ok(Self::Mvs),
            _ => Err(Error::new("Unknown image encoding type")
                .with_reason(format!("{value} is not a known an image encoding").into())),
        }
    }
}

impl From<ImageEncoding> for &str {
    fn from(value: ImageEncoding) -> Self {
        match value {
            ImageEncoding::Raw => RAW_ENCODING,
            ImageEncoding::Zlib => ZLIB_ENCODING,
            ImageEncoding::Mvs => MVS_ENCODING,
        }
    }
}

pub fn decoder(
    encoding_type: ImageEncoding,
    pixel_format: PixelFormat,
    width: usize,
    height: usize,
) -> SessionResult<Box<dyn PixelsDecoder>> {
    match encoding_type {
        ImageEncoding::Raw => Ok(Box::new(RawDecoder::new(pixel_format))),
        ImageEncoding::Zlib => Ok(Box::new(ZlibDecoder::new(RawDecoder::new(pixel_format)))),
        ImageEncoding::Mvs => Ok(Box::new(MvsDecoder::new(width, height)?)),
    }
}
