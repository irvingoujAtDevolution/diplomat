use ironvnc_core::{BitsPerPixel, Error, PixelFormat};
use ironvnc_graphics::{Framebuffer, ImgRef, PixelsDecoder, PixelsEncoder, Region};
use ironvnc_rfbext_impl::{ZlibDecoder, ZlibEncoder};
use ironvnc_rfc6143_impl::raw::{RawDecoder, RawEncoder};
use rgb::RGB8;

pub const ZLIB_THOUSANDS_SOURCE_PIXEL_FORMAT: PixelFormat = PixelFormat {
    bits_per_pixel: BitsPerPixel::Bpp16,
    depth: 15,
    big_endian: true,
    true_color: true,
    red_max: 31,
    green_max: 31,
    blue_max: 31,
    red_shift: 10,
    green_shift: 5,
    blue_shift: 0,
};

pub struct ZlibThousandsDecoder(ZlibDecoder);

impl ZlibThousandsDecoder {
    pub fn new(display_pixel_format: PixelFormat) -> Result<Self, Error> {
        Ok(Self(ZlibDecoder::new(RawDecoder::new_with_display_pixel_format(
            ZLIB_THOUSANDS_SOURCE_PIXEL_FORMAT,
            display_pixel_format,
        )?)))
    }
}

impl Default for ZlibThousandsDecoder {
    fn default() -> Self {
        Self::new(PixelFormat::BPP32_COMMON).expect("PixelFormat::BPP32_COMMON is well-defined")
    }
}

impl PixelsDecoder for ZlibThousandsDecoder {
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        self.0.decode(raw_data, region, framebuffer)
    }
}

pub struct ZlibThousandsEncoder(ZlibEncoder);

impl ZlibThousandsEncoder {
    pub fn new_with_display_pixel_format(display_pixel_format: PixelFormat) -> Self {
        Self(ZlibEncoder::new(RawEncoder::new_with_display_pixel_format(
            display_pixel_format,
            ZLIB_THOUSANDS_SOURCE_PIXEL_FORMAT,
        )))
    }
}

impl Default for ZlibThousandsEncoder {
    fn default() -> Self {
        Self::new_with_display_pixel_format(PixelFormat::BPP32_COMMON)
    }
}

impl PixelsEncoder for ZlibThousandsEncoder {
    type Data<'d> = ImgRef<'d, RGB8>;

    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error> {
        self.0.encode(data)
    }
}
