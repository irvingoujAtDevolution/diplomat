use bitflags::bitflags;
use ironvnc_core::{
    BitsPerPixel, CheckedPixelFormat, Encoding, EncodingId, Error, ErrorContext, PixelFormat, ReadCursor, StaticName,
    WriteCursor, cast_int, cast_length, check_size, ensure_size, impl_simple_pseudo_encoding,
};
use ironvnc_rfc6143_pdu::encoding::Raw;

pub const HEXTILE_TILE_SIZE: usize = 16;

/// The zlib encoding uses [zlib] to compress rectangles according to the [Raw] Encoding.
///
/// A single zlib "stream" object is used for a given RFB connection, so that zlib rectangles must
/// be encoded and decoded strictly in order.
///
/// [zlib]: http://zlib.net
/// [Raw]: ../../ironvnc_rfc6143_pdu/encoding/struct.Raw.html
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Zlib;

impl Encoding for Zlib {
    const ID: EncodingId = EncodingId::ZLIB;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 4 /* length */;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_u32(cast_length!(data.len(), "Zlib encoding", "length")?);
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: Self::TAG_LENGTH);

        let (tag, _) = bytes
            .split_first_chunk::<{ Self::TAG_LENGTH }>()
            .expect("`bytes` is checked to have at least Self::TAG_LENGTH bytes");

        // The tag only contains the length of the payload.
        let len: usize = cast_length!(u32::from_be_bytes(*tag), "Zlib encoding", "length")?;

        let Some(data_length) = Self::TAG_LENGTH.checked_add(len) else {
            return Err(Error::FieldTooBig {
                name: "ZlibEncoding",
                field: "data_length",
            });
        };
        Ok(Some(data_length))
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExtendedClipboard;

impl Encoding for ExtendedClipboard {
    const ID: EncodingId = EncodingId::EXTENDED_CLIPBOARD;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(_: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        Ok(Some(0))
    }
}

bitflags! {
    /// [Each Hextile tile begins with a subencoding type byte, which is a mask made up of a number of
    /// bits][Source]:
    ///
    /// | No. of bytes  |   Type   | [Value] | Description             |
    /// | :------------ | :------  | :------ | :-----------------------|
    /// | 1             |  ``U8``  |         | *subencoding-mask*:     |
    /// | ..            |          | 1       | **Raw**                 |
    /// | ..            |          | 2       | **BackgroundSpecified** |
    /// | ..            |          | 4       | **ForegroundSpecified** |
    /// | ..            |          | 8       | **AnySubrects**         |
    /// | ..            |          | 16      | **SubrectsColoured**    |
    ///
    /// [Source]: https://github.com/rfbproto/rfbproto/blob/513c651fff1b213188daa5069444145a63e71617/rfbproto.rst#L2911-L3027
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct HextileTileType: u8 {
        /// [If the **Raw** bit is set then the other bits are irrelevant; *width* * *height* pixel values
        /// follow (where *width* and *height* are the width and height of the tile)][source].
        ///
        /// [Source]: https://github.com/rfbproto/rfbproto/blob/513c651fff1b213188daa5069444145a63e71617/rfbproto.rst#L2955-L2957
        const RAW = 1 << 0;
        /// If set, a pixel value follows which specifies the background colour for this tile:
        ///
        /// | No. of bytes            |   Type      | Description               |
        /// | :---------------------- | :---------  | :------------------------ |
        /// | *bytesPerPixel*         |   ``PIXEL`` | *background-pixel-value*  |
        ///
        /// The first non-raw tile in a rectangle must have this bit set. If this bit isn't set then
        /// the background is the same as the last tile.
        ///
        /// [Source](https://github.com/rfbproto/rfbproto/blob/513c651fff1b213188daa5069444145a63e71617/rfbproto.rst#L2911-L3027)
        const BACKGROUND_SPECIFIED = 1 << 1;
        /// If set, a pixel value follows which specifies the foreground colour to be used for all
        /// subrectangles in this tile:
        ///
        /// | No. of bytes            |   Type      | Description               |
        /// | :---------------------- | :---------  | :------------------------ |
        /// | *bytesPerPixel*         |   ``PIXEL`` | *foreground-pixel-value*  |
        ///
        /// If this bit is set then the **SubrectsColoured** bit must be zero.
        ///
        /// [Source](https://github.com/rfbproto/rfbproto/blob/513c651fff1b213188daa5069444145a63e71617/rfbproto.rst#L2911-L3027)
        const FOREGROUND_SPECIFIED = 1 << 2;
        ///  If set, a single byte follows giving the number of subrectangles following:
        ///
        /// | No. of bytes            |   Type      | Description               |
        /// | :---------------------- | :---------  | :------------------------ |
        /// | 1                       |   ``U8``    | *number-of-subrectangles* |
        ///
        /// If not set, there are no subrectangles (i.e. the whole tile is just solid background colour).
        ///
        /// [Source](https://github.com/rfbproto/rfbproto/blob/513c651fff1b213188daa5069444145a63e71617/rfbproto.rst#L2911-L3027)
        const ANY_SUBRECTS = 1 << 3;
        /// If set then each subrectangle is preceded by a pixel value giving the colour of that
        /// subrectangle, so a subrectangle is:
        ///
        /// | No. of bytes            |   Type      | Description               |
        /// | :---------------------- | :---------  | :------------------------ |
        /// | *bytesPerPixel*         |   ``PIXEL`` | *subrect-pixel-value*     |
        /// | 1                       |   ``U8``    | *x-and-y-position*        |
        /// | 1                       |   ``U8``    | *width-and-height*         |
        ///
        /// If not set, all subrectangles are the same colour, the foreground colour;
        /// if the **ForegroundSpecified** bit wasn't set then the foreground is the same as the last tile.
        /// A subrectangle is:
        ///
        /// | No. of bytes            |   Type      | Description               |
        /// | :---------------------- | :---------  | :------------------------ |
        /// | 1                       |   ``U8``    | *x-and-y-position*        |
        /// | 1                       |   ``U8``    | *width-and-height*         |
        ///
        /// The position and size of each subrectangle is specified in two bytes, *x-and-y-position*
        /// and *width-and-height*. The most-significant four bits of *x-and-y-position* specify the X position,
        /// the least-significant specify the Y position. The most-significant four bits of *width-and-height*
        /// specify the width minus one, the least-significant specify the height minus one.
        ///
        /// [Source](https://github.com/rfbproto/rfbproto/blob/513c651fff1b213188daa5069444145a63e71617/rfbproto.rst#L2911-L3027)
        const SUBRECTS_COLOURED = 1 << 4;

        const _ = !0;
    }
}

/// [Hextile is a variation on the RRE idea. Rectangles are split up into  16x16 tiles, allowing
/// the dimensions of the subrectangles to be specified in 4 bits each, 16 bits in total][Source].
///
/// [Source]: https://github.com/rfbproto/rfbproto/blob/513c651fff1b213188daa5069444145a63e71617/rfbproto.rst#L2911-L3027
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hextile;

impl Encoding for Hextile {
    const ID: EncodingId = EncodingId::HEXTILE;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(
        bytes: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<Option<usize>, Error> {
        let bpp = usize::from(pixel_format.bytes_per_pixel());

        let mut src = ReadCursor::new(bytes);
        let start_pos = src.pos();

        // https://github.com/rfbproto/rfbproto/blob/513c651fff1b213188daa5069444145a63e71617/rfbproto.rst#L2911-L3027
        // > The rectangle is split into tiles starting at the top left going in left-to-right, top-to-bottom
        // > order. The encoded contents of the tiles simply follow one another in the predetermined order.
        // > If the width of the whole rectangle is not an exact multiple of 16 then the width of the last tile
        // > in each row will be correspondingly smaller. Similarly if the height of the whole rectangle
        // > is not an exact multiple of 16 then the height of each tile in the final row will also be smaller.
        let mut x_tile = 0usize;
        let mut y_tile = 0usize;

        let max_height = usize::from(rect_height);
        let max_width = usize::from(rect_width);
        while x_tile < max_width && y_tile < max_height {
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "`x_tile` is always smaller than `max_width`"
            )]
            let tile_width = usize::min(HEXTILE_TILE_SIZE, max_width - x_tile);
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "`y_tile` is always smaller than `max_height`"
            )]
            let tile_height = usize::min(HEXTILE_TILE_SIZE, max_height - y_tile);

            check_size!(in: src, size: 1);
            let sub_encoding = HextileTileType::from_bits_retain(src.read_u8());

            if sub_encoding.contains(HextileTileType::RAW) {
                let Some(raw_length) = Raw::find_data_length(
                    src.remaining(),
                    pixel_format,
                    cast_int!(tile_width, "Hextile decoder", "tile_width")?,
                    cast_int!(tile_height, "Hextile decoder", "tile_width")?,
                )?
                else {
                    return Ok(None);
                };

                check_size!(in: src, size: raw_length);
                src.advance(raw_length);
            } else {
                let mut bg_fg_size = 0;
                if sub_encoding.contains(HextileTileType::BACKGROUND_SPECIFIED) {
                    #[expect(clippy::arithmetic_side_effects, reason = "`bpp` can't larger than u8::MAX")]
                    {
                        bg_fg_size += bpp;
                    }
                }

                if sub_encoding.contains(HextileTileType::FOREGROUND_SPECIFIED) {
                    #[expect(clippy::arithmetic_side_effects, reason = "`bpp` can't larger than u8::MAX")]
                    {
                        bg_fg_size += bpp;
                    }
                }

                check_size!(in: src, size: bg_fg_size);
                src.advance(bg_fg_size);

                if sub_encoding.contains(HextileTileType::ANY_SUBRECTS) {
                    check_size!(in: src, size: 1);
                    let sub_rects_count = usize::from(src.read_u8());

                    let mut sub_rects_size = 0;
                    if sub_encoding.contains(HextileTileType::SUBRECTS_COLOURED) {
                        #[expect(
                            clippy::arithmetic_side_effects,
                            reason = "`sub_rects_count` * `bpp` max is u16::MAX which can't overflow usize"
                        )]
                        {
                            sub_rects_size += sub_rects_count * bpp;
                        }
                    }

                    #[expect(
                        clippy::arithmetic_side_effects,
                        reason = "`sub_rects_count` * 2 max is 612 which can't overflow `sub_rects_size`\
                    as it's max value at this point is u16::MAX"
                    )]
                    {
                        sub_rects_size += sub_rects_count * 2;
                    }
                    check_size!(in: src, size: sub_rects_size);
                    src.advance(sub_rects_size);
                }
            }

            #[expect(
                clippy::arithmetic_side_effects,
                reason = "`x_tile` max value is u16::MAX, while `tile_width`\
             max value is `HEXTILE_TILE_SIZE`(16) thus it can't overflow usize."
            )]
            {
                x_tile += tile_width;
            }

            if x_tile >= max_width {
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "`y_tile` max value is u16::MAX, while `tile_height`\
             max value is `HEXTILE_TILE_SIZE`(16) thus it can't overflow usize."
                )]
                {
                    y_tile += tile_height;
                }

                if y_tile < max_height {
                    x_tile = 0;
                }
            }
        }

        let Some(size) = src.pos().checked_sub(start_pos) else {
            return Err(Error::FieldTooBig {
                name: "HextileEncoding",
                field: "too much data",
            });
        };

        Ok(Some(size))
    }
}

impl_simple_pseudo_encoding!(JpegQualityLevel0, EncodingId::JPEG_QUALITY_LEVEL_0);
impl_simple_pseudo_encoding!(JpegQualityLevel1, EncodingId::JPEG_QUALITY_LEVEL_1);
impl_simple_pseudo_encoding!(JpegQualityLevel2, EncodingId::JPEG_QUALITY_LEVEL_2);
impl_simple_pseudo_encoding!(JpegQualityLevel3, EncodingId::JPEG_QUALITY_LEVEL_3);
impl_simple_pseudo_encoding!(JpegQualityLevel4, EncodingId::JPEG_QUALITY_LEVEL_4);
impl_simple_pseudo_encoding!(JpegQualityLevel5, EncodingId::JPEG_QUALITY_LEVEL_5);
impl_simple_pseudo_encoding!(JpegQualityLevel6, EncodingId::JPEG_QUALITY_LEVEL_6);
impl_simple_pseudo_encoding!(JpegQualityLevel7, EncodingId::JPEG_QUALITY_LEVEL_7);
impl_simple_pseudo_encoding!(JpegQualityLevel8, EncodingId::JPEG_QUALITY_LEVEL_8);
impl_simple_pseudo_encoding!(JpegQualityLevel9, EncodingId::JPEG_QUALITY_LEVEL_9);

impl_simple_pseudo_encoding!(CompressionLevel0, EncodingId::COMPRESSION_LEVEL_0);
impl_simple_pseudo_encoding!(CompressionLevel1, EncodingId::COMPRESSION_LEVEL_1);
impl_simple_pseudo_encoding!(CompressionLevel2, EncodingId::COMPRESSION_LEVEL_2);
impl_simple_pseudo_encoding!(CompressionLevel3, EncodingId::COMPRESSION_LEVEL_3);
impl_simple_pseudo_encoding!(CompressionLevel4, EncodingId::COMPRESSION_LEVEL_4);
impl_simple_pseudo_encoding!(CompressionLevel5, EncodingId::COMPRESSION_LEVEL_5);
impl_simple_pseudo_encoding!(CompressionLevel6, EncodingId::COMPRESSION_LEVEL_6);
impl_simple_pseudo_encoding!(CompressionLevel7, EncodingId::COMPRESSION_LEVEL_7);
impl_simple_pseudo_encoding!(CompressionLevel8, EncodingId::COMPRESSION_LEVEL_8);
impl_simple_pseudo_encoding!(CompressionLevel9, EncodingId::COMPRESSION_LEVEL_9);

// =============================================================================
// RRE / CoRRE / ZRLE
// =============================================================================

/// Helper shared by RRE and CoRRE length calculation.
fn rre_family_data_length<const COORD_BYTES: usize>(
    bytes: &[u8],
    pixel_format: &PixelFormat,
) -> Result<Option<usize>, Error> {
    // U32 number-of-subrectangles + PIXEL background-pixel-value
    // + N × (PIXEL subrect-pixel-value + geometry)
    check_size!(in: bytes, size: 4);
    let n_subrects: usize = cast_length!(
        u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        "RRE",
        "nsubrects"
    )?;
    let bpp = usize::from(pixel_format.bytes_per_pixel());
    let Some(per_subrect) = bpp.checked_add(COORD_BYTES) else {
        return Err(Error::FieldTooBig {
            name: "RRE",
            field: "subrect_size",
        });
    };
    let Some(body) = n_subrects.checked_mul(per_subrect).and_then(|v| v.checked_add(bpp)) else {
        return Err(Error::FieldTooBig {
            name: "RRE",
            field: "payload_size",
        });
    };
    let Some(total) = 4usize.checked_add(body) else {
        return Err(Error::FieldTooBig {
            name: "RRE",
            field: "total_size",
        });
    };
    check_size!(in: bytes, size: total);
    Ok(Some(total))
}

/// Rise-and-Run-length Encoding (RRE).
///
/// Wire format (RFC 6143 §7.7.3):
/// ```text
/// U32  number-of-subrectangles
/// PIXEL background-pixel-value
/// repeated number-of-subrectangles times:
///   PIXEL subrect-pixel-value
///   U16 x-position
///   U16 y-position
///   U16 width
///   U16 height
/// ```
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rre;

impl Encoding for Rre {
    const ID: EncodingId = EncodingId::RRE;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(
        bytes: &[u8],
        pixel_format: &PixelFormat,
        _rect_width: u16,
        _rect_height: u16,
    ) -> Result<Option<usize>, Error> {
        // Each subrect geometry is 4 × U16 = 8 bytes.
        rre_family_data_length::<8>(bytes, pixel_format)
    }
}

/// Compact RRE (CoRRE) encoding.
///
/// Same layout as RRE, but each subrectangle uses U8 geometry instead of U16.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CoRre;

impl Encoding for CoRre {
    const ID: EncodingId = EncodingId::CO_RRE;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(
        bytes: &[u8],
        pixel_format: &PixelFormat,
        _rect_width: u16,
        _rect_height: u16,
    ) -> Result<Option<usize>, Error> {
        // Each subrect geometry is 4 × U8 = 4 bytes.
        rre_family_data_length::<4>(bytes, pixel_format)
    }
}

/// ZRLE (Zlib Run-Length Encoding).
///
/// Wire format (rfbproto):
/// ```text
/// U32 length
/// length bytes of zlib-compressed tile data
/// ```
///
/// Like Zlib encoding, the U32 length is treated as a tag and stripped by
/// [`Encoding::unpack_payload`] before the decoder runs.
///

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Zrle;

impl Zrle {
    // The zlibData when uncompressed represents tiles of 64x64 pixels.
    //
    // Reference: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zrle-encoding
    pub const TILE_SIZE: usize = 64;

    // ZRLE makes use of a new type CPIXEL (compressed pixel).
    // This is the same as a PIXEL for the agreed pixel format, except where true-colour-flag is non-zero,
    // bits-per-pixel is 32, depth is 24 or less and all of the bits making up the red, green and blue
    // intensities fit in either the least significant 3 bytes or the most significant 3 bytes.
    pub const CPIXEL_SIZE: u8 = 3;
    const RAW: u8 = 0;
    const SOLID: u8 = 1;
    const PACKET_PALETTE_LOWER: u8 = 2;
    const PACKET_PALETTE_UPPER: u8 = 16;
    const PLAIN_RLE: u8 = 128;
    const PALETTE_RLE_LOWER: u8 = 130;
    const PALETTE_RLE_UPPER: u8 = 255;

    pub fn bytes_per_pixel(pixel_format: &CheckedPixelFormat) -> u8 {
        if pixel_format.bits_per_pixel() != BitsPerPixel::Bpp32 || pixel_format.depth() > 24 {
            return pixel_format.bytes_per_pixel();
        }

        let max_pixel = (u32::from(pixel_format.red_max()) << pixel_format.red_shift())
            | (u32::from(pixel_format.green_max()) << pixel_format.green_shift())
            | (u32::from(pixel_format.blue_max()) << pixel_format.blue_shift());
        let fits_ls_3_bytes = max_pixel < (1 << 24);
        let fits_ms_3_bytes = (max_pixel & 0xff) == 0;

        if !fits_ls_3_bytes && !fits_ms_3_bytes {
            return pixel_format.bytes_per_pixel();
        }

        Zrle::CPIXEL_SIZE
    }
}

impl Encoding for Zrle {
    const ID: EncodingId = EncodingId::ZRLE;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 4 /* length */;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_u32(cast_length!(data.len(), "ZRLE encoding", "length")?);
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: Self::TAG_LENGTH);

        let (tag, _) = bytes
            .split_first_chunk::<{ Self::TAG_LENGTH }>()
            .expect("`bytes` is checked to have at least Self::TAG_LENGTH bytes");

        let len: usize = cast_length!(u32::from_be_bytes(*tag), "ZRLE encoding", "length")?;

        let Some(data_length) = Self::TAG_LENGTH.checked_add(len) else {
            return Err(Error::FieldTooBig {
                name: "ZrleEncoding",
                field: "data_length",
            });
        };
        Ok(Some(data_length))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ZrleSubencoding {
    Raw,
    Solid,
    Packed(u8),
    Plain,
    Palette(u8),
}

impl TryFrom<u8> for ZrleSubencoding {
    type Error = Error;

    fn try_from(subencoding: u8) -> Result<Self, Self::Error> {
        match subencoding {
            // 0 -> Raw pixel data.
            // 1 -> A solid tile consisting of a single colour.
            // 2 to 16 -> Packed palette types.
            // 17 to 127 -> Unused (no advantage over palette RLE).
            // 128 -> Plain RLE.
            // 129 -> Unused.
            // 130 to 255 -> Palette RLE. Where paletteSize = (subencoding - 128)
            //
            // Reference: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zrle-encoding
            Zrle::RAW => Ok(Self::Raw),
            Zrle::SOLID => Ok(Self::Solid),
            Zrle::PACKET_PALETTE_LOWER..=Zrle::PACKET_PALETTE_UPPER => Ok(Self::Packed(subencoding)),
            Zrle::PLAIN_RLE => Ok(Self::Plain),
            Zrle::PALETTE_RLE_LOWER..=Zrle::PALETTE_RLE_UPPER => Ok(Self::Palette(subencoding - 128)),
            value => Err(Error::Other {
                context: ErrorContext::new("unknown ZRLE sub-encoding type")
                    .with_reason(alloc::format!("{value} is unknown ZRLE sub-encoding type")),
            }),
        }
    }
}

impl TryFrom<ZrleSubencoding> for u8 {
    type Error = Error;

    fn try_from(value: ZrleSubencoding) -> Result<Self, Self::Error> {
        match value {
            ZrleSubencoding::Raw => Ok(Zrle::RAW),
            ZrleSubencoding::Solid => Ok(Zrle::SOLID),
            ZrleSubencoding::Packed(num) => {
                if (Zrle::PACKET_PALETTE_LOWER..=Zrle::PACKET_PALETTE_UPPER).contains(&num) {
                    Ok(num)
                } else {
                    Err(Error::Other {
                        context: ErrorContext::new("packed palette size is out of bounds").with_reason(alloc::format!(
                            "{num} is out of bounds, allowed range is from ({}) to ({})",
                            Zrle::PACKET_PALETTE_LOWER,
                            Zrle::PACKET_PALETTE_UPPER
                        )),
                    })
                }
            }
            ZrleSubencoding::Plain => Ok(Zrle::PLAIN_RLE),
            ZrleSubencoding::Palette(num) => {
                // `num` is the palette size (raw subencoding byte minus 128).
                // Valid palette sizes are 2..=127, corresponding to raw bytes 130..=255.
                let min_size = Zrle::PALETTE_RLE_LOWER - 128; // 2
                let max_size = Zrle::PALETTE_RLE_UPPER - 128; // 127
                if (min_size..=max_size).contains(&num) {
                    Ok(num + 128)
                } else {
                    Err(Error::Other {
                        context: ErrorContext::new("palette RLE palette size is out of bounds").with_reason(
                            alloc::format!(
                                "{num} is out of bounds, allowed range is from ({min_size}) to ({max_size})",
                            ),
                        ),
                    })
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TightPng;

impl Encoding for TightPng {
    const ID: EncodingId = EncodingId::TIGHT_PNG;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);

        Ok(())
    }

    fn find_data_length(
        bytes: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<Option<usize>, Error> {
        Tight::find_data_length(bytes, pixel_format, rect_width, rect_height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TightFilter {
    Copy,
    Palette,
    Gradient,
}

impl TryFrom<u8> for TightFilter {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            Tight::COPY_FILTER_MARKER => Ok(Self::Copy),
            Tight::PALETTE_FILTER_MARKER => Ok(Self::Palette),
            Tight::GRADIENT_FILTER_MARKER => Ok(Self::Gradient),
            _ => Err(Error::Other {
                context: ErrorContext::new("unknown filter value")
                    .with_reason(alloc::format!("{value} is unknown filter value")),
            }),
        }
    }
}

impl From<TightFilter> for u8 {
    fn from(value: TightFilter) -> Self {
        match value {
            TightFilter::Copy => Tight::COPY_FILTER_MARKER,
            TightFilter::Palette => Tight::PALETTE_FILTER_MARKER,
            TightFilter::Gradient => Tight::GRADIENT_FILTER_MARKER,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TightCompressionMethod {
    Fill,
    Jpeg,
    Png,
    Basic,
}

impl TryFrom<u8> for TightCompressionMethod {
    type Error = Error;

    fn try_from(compression_control: u8) -> Result<Self, Self::Error> {
        let value = (compression_control >> 4) & 0x0F;
        match value {
            Tight::FILL_COMPRESSION_MARKER => Ok(Self::Fill),
            Tight::JPEG_COMPRESSION_MARKER => Ok(Self::Jpeg),
            Tight::PNG_COMPRESSION_MARKER => Ok(Self::Png),
            value if (value & Tight::BASIC_COMPRESSION_MASK) == 0 => Ok(Self::Basic),
            _ => Err(Error::Other {
                context: ErrorContext::new("unknown tight compression method")
                    .with_reason(alloc::format!("{value} is unknown tight compression method")),
            }),
        }
    }
}

impl From<TightCompressionMethod> for u8 {
    fn from(value: TightCompressionMethod) -> Self {
        match value {
            TightCompressionMethod::Fill => Tight::FILL_COMPRESSION_MARKER << 4,
            TightCompressionMethod::Jpeg => Tight::JPEG_COMPRESSION_MARKER << 4,
            TightCompressionMethod::Png => Tight::PNG_COMPRESSION_MARKER << 4,
            TightCompressionMethod::Basic => 0,
        }
    }
}

/// [Tight encoding provides efficient compression for pixel data][Source].
///
/// [Source]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tight;

impl Tight {
    // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
    // > The Tight encoding makes use of a new type TPIXEL (Tight pixel). This is the same as a PIXEL for the agreed pixel format,
    // > except where true-colour-flag is non-zero, bits-per-pixel is 32, depth is 24 and all of the bits making up the red, green and
    // > blue intensities are exactly 8 bits wide.
    pub const TPIXEL_SIZE: usize = 3;
    pub const FILTER_ID_MASK: u8 = 0x40;
    pub const MIN_COMPRESSED_SIZE: usize = 12;

    const FILL_COMPRESSION_MARKER: u8 = 0x08;
    const JPEG_COMPRESSION_MARKER: u8 = 0x09;
    const PNG_COMPRESSION_MARKER: u8 = 0x0A;
    const BASIC_COMPRESSION_MASK: u8 = 0x08;

    const COPY_FILTER_MARKER: u8 = 0;
    const PALETTE_FILTER_MARKER: u8 = 0x01;
    const GRADIENT_FILTER_MARKER: u8 = 0x02;

    /// Read size of compressed Tight data.
    ///
    /// # Errors
    ///
    /// Returns an error if the `src` does not contain enough bytes to read the size of compressed Tight data.
    pub fn read_size(src: &mut ReadCursor<'_>) -> Result<usize, Error> {
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
        // > length is compactly represented in one, two or three bytes, according to the following scheme:
        // > Value 	                        Description
        // > 0xxxxxxx 	                    for values 0..127
        // > 1xxxxxxx 0yyyyyyy 	            for values 128..16383
        // > 1xxxxxxx 1yyyyyyy zzzzzzzz 	for values 16384..4194303
        // >
        // > Here each character denotes one bit, xxxxxxx are the least significant 7 bits of the value (bits 0-6),
        // > yyyyyyy are bits 7-13, and zzzzzzzz are the most significant 8 bits (bits 14-21). For example,
        // > decimal value 10000 should be represented as two bytes: binary 10010000 01001110, or hexadecimal 90 4E.
        ensure_size!(in: src, size: 1);
        let byte = src.read_u8();
        let mut size = usize::from(byte) & 0x7F;

        if byte & 0x80 != 0 {
            ensure_size!(in: src, size: 1);
            let byte = usize::from(src.read_u8());
            size |= (byte & 0x7F) << 7;

            if byte & 0x80 != 0 {
                ensure_size!(in: src, size: 1);
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "u8::MAX << 4 = 4_194_304 which can't overflow usize"
                )]
                {
                    size += usize::from(src.read_u8()) << 14;
                }
            }
        }

        Ok(size)
    }

    // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
    // > The Tight encoding makes use of a new type TPIXEL (Tight pixel). This is the same as a PIXEL for the agreed pixel format,
    // > except where true-colour-flag is non-zero, bits-per-pixel is 32, depth is 24 and all of the bits making up the red, green and
    // > blue intensities are exactly 8 bits wide.
    /// Returns a number of bytes needed to decode a pixel in Tight session. The max possible value is 4.
    pub fn bytes_per_pixel(pixel_format: &PixelFormat) -> usize {
        if pixel_format.depth == 24
            && pixel_format.red_max == 255
            && pixel_format.green_max == 255
            && pixel_format.blue_max == 255
        {
            Tight::TPIXEL_SIZE
        } else {
            usize::from(pixel_format.bytes_per_pixel())
        }
    }
}

impl Encoding for Tight {
    const ID: EncodingId = EncodingId::TIGHT;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(
        bytes: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<Option<usize>, Error> {
        let mut src = ReadCursor::new(bytes);
        let start_pos = src.pos();

        check_size!(in: src, size: 1);

        let compression_control = src.read_u8();
        let compression_type = TightCompressionMethod::try_from(compression_control)?;

        let bpp = Tight::bytes_per_pixel(pixel_format);

        let size = match compression_type {
            TightCompressionMethod::Fill => bpp,
            TightCompressionMethod::Jpeg | TightCompressionMethod::Png => match Tight::read_size(&mut src) {
                Ok(size) => size,
                Err(Error::NotEnoughBytes { .. }) => return Ok(None),
                Err(err) => return Err(err),
            },
            TightCompressionMethod::Basic => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
                // > If the compression type is BasicCompression and bit 6 (the read-filter-id bit) of
                // > the compression-control byte was set to 1, then the next (second) byte specifies filter-id which
                // > tells the decoder what filter type was used by the encoder to pre-process pixel data before the compression.
                // > If bit 6 of the compression-control byte is set to 0 (no filter-id byte), then the CopyFilter is used.
                let filter = if (compression_control & Tight::FILTER_ID_MASK) != 0 {
                    check_size!(in: src, size: 1);
                    TightFilter::try_from(src.read_u8())?
                } else {
                    TightFilter::Copy
                };

                let read_compressed_data_size =
                    |src: &mut ReadCursor<'_>, expected_data_length: usize| -> Result<Option<usize>, Error> {
                        if expected_data_length < Tight::MIN_COMPRESSED_SIZE {
                            Ok(Some(expected_data_length))
                        } else {
                            match Tight::read_size(src) {
                                Ok(size) => Ok(Some(size)),
                                Err(Error::NotEnoughBytes { .. }) => Ok(None),
                                Err(err) => Err(err),
                            }
                        }
                    };

                match filter {
                    TightFilter::Copy | TightFilter::Gradient => {
                        let Some(number_of_pixels) = usize::from(rect_height).checked_mul(usize::from(rect_width))
                        else {
                            return Err(Error::FieldTooBig {
                                name: "TightEncoding",
                                field: "number_of_pixels",
                            });
                        };
                        let Some(expected_data_length) = number_of_pixels.checked_mul(bpp) else {
                            return Err(Error::FieldTooBig {
                                name: "TightEncoding",
                                field: "expected_data_length",
                            });
                        };
                        let Some(size) = read_compressed_data_size(&mut src, expected_data_length)? else {
                            return Ok(None);
                        };
                        size
                    }
                    TightFilter::Palette => {
                        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
                        // > The palette begins with an unsigned byte which value is the number of colors
                        // > in the palette minus 1 (i.e. 1 means 2 colors, 255 means 256 colors in the palette).
                        check_size!(in: src, size: 1);

                        let palettes_count = usize::from(src.read_u8()) + 1;

                        let palettes_size = palettes_count * bpp;
                        check_size!(in: src, size: palettes_size);
                        let _palette = src.read_slice(palettes_size);

                        let rect_width = usize::from(rect_width);
                        let rect_height = usize::from(rect_height);

                        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
                        // > If the number of colors is 2, then each pixel is encoded in 1 bit, otherwise 8 bits are used to encode one pixel.
                        let indexes_length = if palettes_count == 2 {
                            #[expect(
                                clippy::arithmetic_side_effects,
                                reason = "(u16::MAX / 8) * u16::MAX can't overflow usize"
                            )]
                            {
                                rect_width.div_ceil(8) * rect_height
                            }
                        } else {
                            let Some(indexes_length) = rect_height.checked_mul(rect_width) else {
                                return Err(Error::FieldTooBig {
                                    name: "TightEncoding",
                                    field: "indexes_length",
                                });
                            };
                            indexes_length
                        };

                        let Some(size) = read_compressed_data_size(&mut src, indexes_length)? else {
                            return Ok(None);
                        };
                        size
                    }
                }
            }
        };

        let Some(additional) = src.pos().checked_sub(start_pos) else {
            return Err(Error::FieldTooBig {
                name: "TightEncoding",
                field: "additional",
            });
        };

        let Some(data_length) = size.checked_add(additional) else {
            return Err(Error::FieldTooBig {
                name: "TightEncoding",
                field: "data_length",
            });
        };

        Ok(Some(data_length))
    }
}

impl StaticName for Tight {
    const NAME: &'static str = "Tight";
}
