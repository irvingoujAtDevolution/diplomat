#![no_main]

use ironard_mvs::{MvsDecoder, YCbCr};
use ironard_pdu::{ArdDisplayInfo, ArdDisplayInfo2};
use ironvnc_graphics::{Framebuffer, PixelsDecoder, Rectangle};
use ironvnc_pdu::cursor::ReadCursor;
use ironvnc_pdu::pixel_format::PixelFormat;
use ironvnc_pdu::PduDecode;
use ironvnc_session::decoder::{RawDecoder, ZlibDecoder};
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

    let mut decoder = RawDecoder::new(pixel_format.clone());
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

    let mut decoder = ZlibDecoder::new(RawDecoder::new(pixel_format.clone()));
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

fn display_info(context: EncodingContext<'_>) {
    let EncodingContext { data, .. } = context;

    let _ = ArdDisplayInfo::decode_cursor(&mut ReadCursor::new(data));
    let _ = ArdDisplayInfo2::decode_cursor(&mut ReadCursor::new(data));
}

fuzz_target!(|context: EncodingContext<'_>| {
    raw_encoding(context.clone());
    zlib_encoding(context.clone());
    mvs_encoding(context.clone());
    display_info(context);
});
