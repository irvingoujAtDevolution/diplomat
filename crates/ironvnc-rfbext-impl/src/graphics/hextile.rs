use ironvnc_core::{
    CheckedPixelFormat, Encoding as _, Error, ErrorContext, ReadCursor, StaticName, cast_int, ensure_size,
};
use ironvnc_graphics::{COLOR_DARK, Framebuffer, PixelsDecoder, RGB8, Region, validate_region};
use ironvnc_rfbext_pdu::encoding::{HEXTILE_TILE_SIZE, HextileTileType};
use ironvnc_rfc6143_impl::raw::RawDecoder;
use ironvnc_rfc6143_pdu::encoding::Raw;

#[derive(Debug, Clone)]
pub struct HextileDecoder {
    raw_decoder: RawDecoder,
    bytes_per_pixel: usize,
}

impl HextileDecoder {
    pub fn new(pixel_format: CheckedPixelFormat) -> Result<Self, Error> {
        Ok(Self {
            raw_decoder: RawDecoder::new(pixel_format)?,
            bytes_per_pixel: usize::from(pixel_format.bytes_per_pixel()),
        })
    }

    fn decode_raw(
        &mut self,
        x_tile: usize,
        y_tile: usize,
        tile_width: usize,
        tile_height: usize,
        src: &mut ReadCursor<'_>,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), Error> {
        let Some(raw_length) = Raw::find_data_length(
            src.remaining(),
            self.raw_decoder.source_pixel_format().raw(),
            cast_int!(tile_width, "Hextile decoder", "tile_width")?,
            cast_int!(tile_height, "Hextile decoder", "tile_width")?,
        )?
        else {
            return Err(Error::NotEnoughBytes {
                name: "Hextile",
                received: src.len(),
                expected: 0,
            });
        };

        ensure_size!(in: src, size: raw_length);
        let payload = src.read_slice(raw_length);

        let region = Region {
            left: x_tile,
            top: y_tile,
            width: tile_width,
            height: tile_height,
        };

        self.raw_decoder.decode(payload, region, framebuffer)?;

        Ok(())
    }

    fn decode_subrects(
        &self,
        x_tile: usize,
        y_tile: usize,
        is_coloured: bool,
        src: &mut ReadCursor<'_>,
        foreground_color: &mut RGB8,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), Error> {
        ensure_size!(in: src, size: 1);
        let sub_rects_count = usize::from(src.read_u8());

        for _ in 0..sub_rects_count {
            if is_coloured {
                ensure_size!(in: src, size: self.bytes_per_pixel);
                *foreground_color = self.raw_decoder.decode_pixel(src);
            }

            let u8_low_part = |num: u8| -> u8 { num & 0x0F };
            let u8_high_part = |num: u8| -> u8 { (num >> 4) & 0x0F };

            ensure_size!(in: src, size: 2);
            let position = src.read_u8();
            let dimensions = src.read_u8();

            let sub_rect_left = usize::from(u8_high_part(position));
            let sub_rect_top = usize::from(u8_low_part(position));

            let sub_rect_width = usize::from(1 + u8_high_part(dimensions));
            let sub_rect_height = usize::from(1 + u8_low_part(dimensions));

            let left = x_tile + sub_rect_left;
            if left + sub_rect_width > framebuffer.width() {
                return Err(Error::Other {
                    context: ErrorContext::new("invalid left offset").with_reason(format!(
                        "can't decode Hextile tile as the left offset + tile width ({left} + {sub_rect_width}) is more than available {}",
                        framebuffer.width()
                    )),
                });
            }

            let top = y_tile + sub_rect_top;
            if top + sub_rect_height > framebuffer.height() {
                return Err(Error::Other {
                    context: ErrorContext::new("invalid top offset").with_reason(format!(
                        "can't decode Hextile tile as the top offset + tile high ({top} + {sub_rect_height}) is more than available ({})",
                        framebuffer.height()
                    )),
                });
            }

            framebuffer.fill_region_with_pixel(
                *foreground_color,
                Region {
                    left,
                    top,
                    width: sub_rect_width,
                    height: sub_rect_height,
                },
            )
        }

        Ok(())
    }
}

impl PixelsDecoder for HextileDecoder {
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        validate_region(&region, framebuffer)?;

        let mut x_tile = region.left;
        let mut y_tile = region.top;

        let max_height = region.top + region.height;
        let max_width = region.left + region.width;

        let mut src = ReadCursor::new(raw_data);
        let mut background_color = COLOR_DARK;
        let mut foreground_color = COLOR_DARK;

        while x_tile < max_width && y_tile < max_height {
            let tile_width = usize::min(HEXTILE_TILE_SIZE, max_width - x_tile);
            let tile_height = usize::min(HEXTILE_TILE_SIZE, max_height - y_tile);

            ensure_size!(in: src, size: 1);
            let sub_encoding = HextileTileType::from_bits_retain(src.read_u8());
            if sub_encoding.contains(HextileTileType::RAW) {
                self.decode_raw(x_tile, y_tile, tile_width, tile_height, &mut src, framebuffer)?;
            } else {
                if sub_encoding.contains(HextileTileType::BACKGROUND_SPECIFIED) {
                    ensure_size!(in: src, size: self.bytes_per_pixel);
                    background_color = self.raw_decoder.decode_pixel(&mut src);
                }

                framebuffer.fill_region_with_pixel(
                    background_color,
                    Region {
                        left: x_tile,
                        top: y_tile,
                        width: tile_width,
                        height: tile_height,
                    },
                );

                if sub_encoding.contains(HextileTileType::FOREGROUND_SPECIFIED) {
                    ensure_size!(in: src, size: self.bytes_per_pixel);
                    foreground_color = self.raw_decoder.decode_pixel(&mut src);
                }

                if sub_encoding.contains(HextileTileType::ANY_SUBRECTS) {
                    let is_coloured = sub_encoding.contains(HextileTileType::SUBRECTS_COLOURED);
                    self.decode_subrects(
                        x_tile,
                        y_tile,
                        is_coloured,
                        &mut src,
                        &mut foreground_color,
                        framebuffer,
                    )?;
                }
            }
            x_tile += tile_width;

            if x_tile >= max_width {
                y_tile += tile_height;

                if y_tile < max_height {
                    x_tile = region.left;
                }
            }
        }

        Ok(())
    }
}

impl StaticName for HextileDecoder {
    const NAME: &'static str = "HextileDecoder";
}
