use ironard_mvs::MvsDecoder;
use ironvnc_graphics::raw::RawDecoder;
use ironvnc_graphics::zlib::ZlibDecoder;
use ironvnc_graphics::PixelsDecoder;

use crate::generators::EncodingContext;

fn raw_encoding(context: &mut EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        region,
        framebuffer,
        data,
        ..
    } = context;

    let mut decoder = RawDecoder::new(*pixel_format);
    let _ = decoder.decode(data, framebuffer, *region);
}

fn zlib_encoding(context: &mut EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        region,
        framebuffer,
        data,
        ..
    } = context;

    let mut decoder = ZlibDecoder::new(RawDecoder::new(*pixel_format));
    let _ = decoder.decode(data, framebuffer, *region);
}

fn mvs_encoding(context: &mut EncodingContext<'_>) {
    let EncodingContext {
        region,
        framebuffer,
        data,
        ..
    } = context;

    let Ok(mut decoder) = MvsDecoder::new(framebuffer.width(), framebuffer.height()) else {
        return;
    };

    let _ = decoder.decode(data, framebuffer, *region);
}

pub fn oracle(mut context: EncodingContext<'_>) {
    raw_encoding(&mut context);
    zlib_encoding(&mut context);
    mvs_encoding(&mut context);
}
