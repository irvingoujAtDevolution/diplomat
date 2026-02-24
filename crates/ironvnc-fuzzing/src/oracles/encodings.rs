use ironard_impl::{Zlib16GrayDecoder, ZlibHalftoneDecoder, ZlibThousandsDecoder};
use ironard_mvs::MvsDecoder;
use ironvnc_core::CheckedPixelFormat;
use ironvnc_graphics::PixelsDecoder as _;
use ironvnc_rfbext_impl::{HextileDecoder, TightDecoder, ZlibDecoder};
use ironvnc_rfc6143_impl::raw::RawDecoder;
use ironvnc_vmware_impl::VmrcCursorUpdateDecoder;

use crate::generators::EncodingContext;

fn raw_encoding(context: &mut EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        region,
        framebuffer,
        data,
    } = context;

    let Ok(source_pixel_format) = CheckedPixelFormat::new(*pixel_format) else {
        return;
    };

    let Ok(mut decoder) = RawDecoder::new(source_pixel_format) else {
        return;
    };

    let _ = decoder.decode(data, *region, framebuffer);
}

fn zlib_encoding(context: &mut EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        region,
        framebuffer,
        data,
    } = context;

    let Ok(source_pixel_format) = CheckedPixelFormat::new(*pixel_format) else {
        return;
    };

    let Ok(raw_decoder) = RawDecoder::new(source_pixel_format) else {
        return;
    };

    let mut decoder = ZlibDecoder::new(raw_decoder);
    let _ = decoder.decode(data, *region, framebuffer);
}

fn zlib_halftone_encoding(context: &mut EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        region,
        framebuffer,
        data,
    } = context;

    let Ok(source_pixel_format) = CheckedPixelFormat::new(*pixel_format) else {
        return;
    };

    let mut decoder = ZlibHalftoneDecoder::new(source_pixel_format);
    let _ = decoder.decode(data, *region, framebuffer);
}

fn zlib_16gray_encoding(context: &mut EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        region,
        framebuffer,
        data,
    } = context;

    let Ok(source_pixel_format) = CheckedPixelFormat::new(*pixel_format) else {
        return;
    };

    let mut decoder = Zlib16GrayDecoder::new(source_pixel_format);
    let _ = decoder.decode(data, *region, framebuffer);
}

fn zlib_thousands_encoding(context: &mut EncodingContext<'_>) {
    let EncodingContext {
        pixel_format,
        region,
        framebuffer,
        data,
    } = context;

    let Ok(source_pixel_format) = CheckedPixelFormat::new(*pixel_format) else {
        return;
    };

    let Ok(mut decoder) = ZlibThousandsDecoder::new(source_pixel_format) else {
        return;
    };

    let _ = decoder.decode(data, *region, framebuffer);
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

    let _ = decoder.decode(data, *region, framebuffer);
}

fn hextile_encoding(context: &mut EncodingContext<'_>) {
    let EncodingContext {
        region,
        framebuffer,
        data,
        pixel_format,
    } = context;

    let Ok(source_pixel_format) = CheckedPixelFormat::new(*pixel_format) else {
        return;
    };

    let Ok(mut decoder) = HextileDecoder::new(source_pixel_format) else {
        return;
    };

    let _ = decoder.decode(data, *region, framebuffer);
}

fn tight_encoding(context: &mut EncodingContext<'_>) {
    let EncodingContext {
        region,
        framebuffer,
        data,
        pixel_format,
    } = context;

    let Ok(source_pixel_format) = CheckedPixelFormat::new(*pixel_format) else {
        return;
    };

    let Ok(mut decoder) = TightDecoder::new(source_pixel_format) else {
        return;
    };
    let _ = decoder.decode(data, *region, framebuffer);
}

fn vmrc_cursor_encoding(context: &mut EncodingContext<'_>) {
    let EncodingContext {
        region,
        framebuffer,
        data,
        pixel_format,
    } = context;

    let Ok(source_pixel_format) = CheckedPixelFormat::new(*pixel_format) else {
        return;
    };

    let Ok(raw_decoder) = RawDecoder::new(source_pixel_format) else {
        return;
    };

    let mut decoder = VmrcCursorUpdateDecoder::new(raw_decoder);
    let _ = decoder.decode(data, *region, framebuffer);
}

pub fn oracle(mut context: EncodingContext<'_>) {
    raw_encoding(&mut context);
    zlib_encoding(&mut context);
    zlib_halftone_encoding(&mut context);
    zlib_16gray_encoding(&mut context);
    zlib_thousands_encoding(&mut context);
    mvs_encoding(&mut context);
    hextile_encoding(&mut context);
    tight_encoding(&mut context);
    vmrc_cursor_encoding(&mut context);
}
