use core::str::FromStr;

use alloc::boxed::Box;
use alloc::format;

use ironard_mvs::MvsDecoder;
use ironvnc_graphics::raw::RawDecoder;
use ironvnc_graphics::zlib::ZlibDecoder;
use ironvnc_graphics::PixelsDecoder;
use ironvnc_pdu::encoding::EncodingType;
use ironvnc_pdu::pixel_format::PixelFormat;

use crate::{Error, SessionResult};

const RAW_ENCODING_NAME: &str = "raw";
const ZLIB_ENCODING_NAME: &str = "zlib";
const MVS_ENCODING_NAME: &str = "mvs";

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
            other => {
                Err(Error::new("Unknown image encoding type").with_reason(format!("{other:?} is not supported").into()))
            }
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

impl FromStr for ImageEncoding {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            RAW_ENCODING_NAME => Ok(Self::Raw),
            ZLIB_ENCODING_NAME => Ok(Self::Zlib),
            MVS_ENCODING_NAME => Ok(Self::Mvs),
            _ => Err(Error::new("Unknown image encoding type for name").with_reason(s.into())),
        }
    }
}

impl ImageEncoding {
    pub fn name(self) -> &'static str {
        match self {
            ImageEncoding::Raw => RAW_ENCODING_NAME,
            ImageEncoding::Zlib => ZLIB_ENCODING_NAME,
            ImageEncoding::Mvs => MVS_ENCODING_NAME,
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
