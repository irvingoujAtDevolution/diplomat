#![no_main]

use ironard_mvs::ycbcr::YCbCr;
use ironard_mvs::MvsDecoder;
use ironard_pdu::{ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2};
use ironvnc_graphics::{raw::RawDecoder, zlib::ZlibDecoder, Framebuffer, PixelsDecoder, Rectangle};
use ironvnc_pdu::pixel_format::PixelFormat;
use ironvnc_pdu::PduDecode;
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

    if let Ok(mut decoder) = MvsDecoder::new(rectangle.width().into(), rectangle.height().into()) {
        let _ = decoder.decode(data, &framebuffer, &mut rectangle);
    }
    let _ = ycc.into_rgb();
}

fn display_info(data: &[u8]) {
    let _ = ArdDisplayInfo::decode(data);
    let _ = ArdDisplayInfo2::decode(data);
}

fn ard_cursor_image_alpha(data: &[u8]) {
    let _ = ArdCursorImageAlpha::decode(data);
}

fn ard_cursor_position(data: &[u8]) {
    let _ = ArdCursorPosition::decode(data);
}

fuzz_target!(|context: EncodingContext<'_>| {
    raw_encoding(context.clone());
    zlib_encoding(context.clone());
    mvs_encoding(context.clone());
    display_info(context.data);
    ard_cursor_image_alpha(context.data);
    ard_cursor_position(context.data)
});
