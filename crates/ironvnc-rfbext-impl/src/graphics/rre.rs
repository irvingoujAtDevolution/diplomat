use ironvnc_core::{CheckedPixelFormat, Error, ErrorContext, ReadCursor, StaticName, ensure_size};
use ironvnc_graphics::{Framebuffer, PixelsDecoder, Region, validate_region};
use ironvnc_rfc6143_impl::raw::RawDecoder;

/// Rise-and-Run-length Encoding (RRE) decoder.
///
/// [RFC 6143 §7.7.3](https://datatracker.ietf.org/doc/html/rfc6143#section-7.7.3)
#[derive(Debug, Clone)]
pub struct RreDecoder {
    raw_decoder: RawDecoder,
    bytes_per_pixel: usize,
}

impl RreDecoder {
    pub fn new(pixel_format: CheckedPixelFormat) -> Self {
        Self {
            raw_decoder: RawDecoder::new(pixel_format),
            bytes_per_pixel: usize::from(pixel_format.bytes_per_pixel()),
        }
    }
}

impl PixelsDecoder for RreDecoder {
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        validate_region(&region, framebuffer)?;

        let mut src = ReadCursor::new(raw_data);

        ensure_size!(in: src, size: 4);
        let n_subrects = usize::try_from(src.read_u32()).map_err(|_| Error::Other {
            context: ErrorContext::new("RRE").with_reason("number-of-subrectangles is too large"),
        })?;

        ensure_size!(in: src, size: self.bytes_per_pixel);
        let background = self.raw_decoder.decode_pixel(&mut src);
        framebuffer.fill_region_with_pixel(background, region);

        for _ in 0..n_subrects {
            ensure_size!(in: src, size: self.bytes_per_pixel + 8);
            let color = self.raw_decoder.decode_pixel(&mut src);
            let x = usize::from(src.read_u16());
            let y = usize::from(src.read_u16());
            let width = usize::from(src.read_u16());
            let height = usize::from(src.read_u16());

            let left = region.left.checked_add(x).ok_or_else(|| Error::Other {
                context: ErrorContext::new("RRE").with_reason("subrect x overflow"),
            })?;
            let top = region.top.checked_add(y).ok_or_else(|| Error::Other {
                context: ErrorContext::new("RRE").with_reason("subrect y overflow"),
            })?;

            if width == 0 || height == 0 {
                return Err(Error::Other {
                    context: ErrorContext::new("RRE").with_reason("subrect has zero width or height"),
                });
            }

            if left
                .checked_add(width)
                .is_none_or(|right| right > region.left + region.width)
                || top
                    .checked_add(height)
                    .is_none_or(|bottom| bottom > region.top + region.height)
            {
                return Err(Error::Other {
                    context: ErrorContext::new("RRE").with_reason(format!(
                        "subrect ({left},{top},{width}x{height}) outside rectangle ({region:?})"
                    )),
                });
            }

            framebuffer.fill_region_with_pixel(
                color,
                Region {
                    left,
                    top,
                    width,
                    height,
                },
            );
        }

        Ok(())
    }
}

impl StaticName for RreDecoder {
    const NAME: &'static str = "RreDecoder";
}
