use ironard_mvs::MvsDecoder;
use ironvnc_graphics::raw::RawDecoder;
use ironvnc_graphics::zlib::ZlibDecoder;
use ironvnc_graphics::PixelsDecoder;

use crate::generators::EncodingContext;

fn raw_encoding(context: &EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        rectangle,
        framebuffer,
        data,
        ..
    } = context;

    let mut rectangle = rectangle.clone();

    let mut decoder = RawDecoder::new(*pixel_format);
    let _ = decoder.decode(data, framebuffer, &mut rectangle);
}

fn zlib_encoding(context: &EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        rectangle,
        framebuffer,
        data,
        ..
    } = context;

    let mut rectangle = rectangle.clone();

    let mut decoder = ZlibDecoder::new(RawDecoder::new(*pixel_format));
    let _ = decoder.decode(data, framebuffer, &mut rectangle);
}

fn mvs_encoding(context: &EncodingContext<'_>) {
    let EncodingContext {
        rectangle,
        framebuffer,
        data,
        ..
    } = context;

    let mut rectangle = rectangle.clone();

    let Ok(mut decoder) = MvsDecoder::new(framebuffer.width().into(), framebuffer.height().into()) else {
        return;
    };

    let _ = decoder.decode(data, framebuffer, &mut rectangle);
}

pub fn oracle(context: EncodingContext<'_>) {
    raw_encoding(&context);
    zlib_encoding(&context);
    mvs_encoding(&context);
}
