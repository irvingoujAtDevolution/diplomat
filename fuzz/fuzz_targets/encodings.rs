#![no_main]

use ironard_mvs::ycbcr::YCbCr;
use ironard_mvs::MvsDecoder;
use ironvnc_core::PixelFormat;
use ironvnc_graphics::raw::RawDecoder;
use ironvnc_graphics::zlib::ZlibDecoder;
use ironvnc_graphics::{Framebuffer, PixelsDecoder, Rectangle};
use libfuzzer_sys::fuzz_target;

#[derive(Debug, Clone, arbitrary::Arbitrary)]
pub struct EncodingContext<'a> {
    pub pixel_format: PixelFormat,
    pub rectangle: Rectangle,
    pub framebuffer: Framebuffer,
    pub ycc: YCbCr,
    pub data: &'a [u8],
}

fn raw_encoding(context: EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        mut rectangle,
        framebuffer,
        data,
        ..
    } = context;

    let mut decoder = RawDecoder::new(pixel_format);
    let _ = decoder.decode(data, &framebuffer, &mut rectangle);
}

fn zlib_encoding(context: EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        mut rectangle,
        framebuffer,
        data,
        ..
    } = context;

    let mut decoder = ZlibDecoder::new(RawDecoder::new(pixel_format));
    let _ = decoder.decode(data, &framebuffer, &mut rectangle);
}

fn mvs_encoding(context: EncodingContext<'_>) {
    let EncodingContext {
        mut rectangle,
        framebuffer,
        data,
        ycc,
        ..
    } = context;

    // FIXME(RRRadicalEdward): MvsDecoder should be initialized with width and height of Framebuffer
    if let Ok(mut decoder) = MvsDecoder::new(rectangle.width().into(), rectangle.height().into()) {
        let _ = decoder.decode(data, &framebuffer, &mut rectangle);
    }
    let _ = ycc.into_rgb();
}

fuzz_target!(|context: EncodingContext<'_>| {
    raw_encoding(context.clone());
    zlib_encoding(context.clone());
    mvs_encoding(context);
});
