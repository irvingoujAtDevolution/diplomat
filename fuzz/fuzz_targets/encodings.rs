#![no_main]

use ironvnc_pdu::pixel_format::PixelFormat;
use ironvnc_session::decoder::{PixelsDecoder, RawDecoder, ZlibDecoder};
use ironvnc_session::encoder::{PixelsEncoder, RawEncoder, ZlibEncoder};
use ironvnc_session::framebuffer::{Framebuffer, Rectangle};
use libfuzzer_sys::fuzz_target;

#[derive(Debug, Clone, arbitrary::Arbitrary)]
pub struct EncodingContext<'a> {
    pub pixel_format: PixelFormat,
    pub rectangle: Rectangle,
    pub framebuffer: Framebuffer,
    pub data: &'a [u8],
}

fn raw_encoding(context: EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        mut rectangle,
        framebuffer,
        data,
    } = context;

    let mut decoder = RawDecoder::new(pixel_format.clone());

    if decoder.decode(data, &framebuffer, &mut rectangle).is_ok() {
        let mut encoder = RawEncoder::new(pixel_format);

        let encoded = encoder.encode(rectangle.pixels()).unwrap();

        assert_eq!(data, encoded.as_slice());
    }
}

fn zlib_encoding(context: EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        mut rectangle,
        framebuffer,
        data,
    } = context;

    let mut decoder = ZlibDecoder::new(RawDecoder::new(pixel_format.clone()));

    if decoder.decode(data, &framebuffer, &mut rectangle).is_ok() {
        let mut encoder = ZlibEncoder::new(RawEncoder::new(pixel_format));

        let encoded = encoder.encode(rectangle.pixels()).unwrap();

        assert_eq!(data, encoded.as_slice());
    }
}

fuzz_target!(|context: EncodingContext<'_>| {
    raw_encoding(context.clone());
    zlib_encoding(context);
});