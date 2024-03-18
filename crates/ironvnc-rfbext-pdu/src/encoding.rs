use bitflags::bitflags;
use ironvnc_core::{
    cast_int, cast_length, check_size, Encoding, EncodingId, Error, PixelFormat, ReadCursor, WriteCursor,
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

        // TODO(@CBenoit): use `split_array_ref` when stabilized: https://github.com/rust-lang/rust/issues/90091
        // Alternatively, `split_first_chunk`: https://github.com/rust-lang/rust/pull/117561
        let tag: [u8; Self::TAG_LENGTH] = bytes[..Self::TAG_LENGTH].try_into().unwrap();

        // The tag only contains the length of the payload.
        let len: usize = cast_length!(u32::from_be_bytes(tag), "Zlib encoding", "length")?;

        Ok(Some(Self::TAG_LENGTH + len))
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
        width: u16,
        height: u16,
    ) -> Result<Option<usize>, Error> {
        let bpp = usize::from(pixel_format.bits_per_pixel.bytes_per_pixel());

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

        let max_height = usize::from(height);
        let max_width = usize::from(width);
        while x_tile < max_width && y_tile < max_height {
            let tile_width = usize::min(HEXTILE_TILE_SIZE, max_width - x_tile);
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
                    bg_fg_size += bpp;
                }

                if sub_encoding.contains(HextileTileType::FOREGROUND_SPECIFIED) {
                    bg_fg_size += bpp;
                }

                check_size!(in: src, size: bg_fg_size);
                src.advance(bg_fg_size);

                if sub_encoding.contains(HextileTileType::ANY_SUBRECTS) {
                    check_size!(in: src, size: 1);
                    let sub_rects_count = usize::from(src.read_u8());

                    let mut sub_rects_size = 0;
                    if sub_encoding.contains(HextileTileType::SUBRECTS_COLOURED) {
                        sub_rects_size += sub_rects_count * bpp;
                    }

                    sub_rects_size += sub_rects_count * 2;

                    check_size!(in: src, size: sub_rects_size);
                    src.advance(sub_rects_size);
                }
            }

            x_tile += tile_width;

            if x_tile >= max_width {
                y_tile += tile_height;

                if y_tile < max_height {
                    x_tile = 0;
                }
            }
        }

        let size = src.pos() - start_pos;

        Ok(Some(size))
    }
}
