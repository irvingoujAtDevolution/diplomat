use ironvnc_core::{
    Encoding, EncodingId, Error, PixelFormat, ReadCursor, WriteCursor, define_encoding_set, ensure_size,
};

define_encoding_set! {
    /// Encoding set defined in RFC 6143
    ///
    /// This is provided for convenience, but in most cases you probably want to define your
    /// own set of supported encodings using the [`define_encoding_set`] macro (or manually implementing
    /// [`EncodingSet`]/[`EncodingType`] on your own types).
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct Rfc6143EncodingSet => enum Rfc6143Encoding {
        Raw,
        Cursor,
    }
}

/// The simplest encoding type: raw pixel data.
///
/// In this case the data consists of width * height
/// pixel values (where width and height are the width and height of the rectangle). The values simply
/// represent each pixel in left-to-right scanline order. All RFB clients must be able to cope with
/// pixel data in this raw encoding, and RFB servers should only produce raw encoding unless the client
/// specifically asks for some other encoding type.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Raw;

impl Encoding for Raw {
    const ID: EncodingId = EncodingId::RAW;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(
        _: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<Option<usize>, Error> {
        let width = usize::from(rect_width);
        let height = usize::from(rect_height);
        let bytes_per_pixel = usize::from(pixel_format.bits_per_pixel.bytes_per_pixel());

        let pixels_count = width.checked_mul(height).ok_or(Error::FieldTooBig {
            name: "RawEncoding",
            field: "width * height",
        })?;

        let len = pixels_count.checked_mul(bytes_per_pixel).ok_or(Error::FieldTooBig {
            name: "RawEncoding",
            field: "pixels_count * bytes_per_pixel",
        })?;
        Ok(Some(len))
    }
}

/// [Cursor Pseudo-encoding][spec].
///
/// A client which requests the Cursor pseudo-encoding is declaring that it is capable of drawing
/// a mouse cursor locally.
/// This can significantly improve perceived performance over slow links.
///
/// [spec]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#cursor-pseudo-encoding
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cursor;

impl Encoding for Cursor {
    const ID: EncodingId = EncodingId::CURSOR;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(
        _: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<Option<usize>, Error> {
        let width = usize::from(rect_width);
        let height = usize::from(rect_height);
        let bytes_per_pixel = usize::from(pixel_format.bits_per_pixel.bytes_per_pixel());

        let pixels_count = width.checked_mul(height).ok_or(Error::FieldTooBig {
            name: "Cursor",
            field: "width * height",
        })?;
        let pixels_size = pixels_count.checked_mul(bytes_per_pixel).ok_or(Error::FieldTooBig {
            name: "Cursor",
            field: "pixels_size",
        })?;

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`width` and `height` are checked above to be good"
        )]
        let bitmask_size = width.div_ceil(8) * height;

        let size = pixels_size.checked_add(bitmask_size).ok_or(Error::FieldTooBig {
            name: "CursorImage",
            field: "size",
        })?;

        Ok(Some(size))
    }
}

/// Helper for the [Cursor pseudo-encoding].
///
/// The pseudo-rectangle's x-position and y-position indicate the hotspot of
/// the cursor, and width and height indicate the width and height of the cursor in pixels.
///
/// [Cursor pseudo-encoding]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#cursor-pseudo-encoding
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct CursorImage<'data> {
    data: &'data [u8],
    bitmask_pos: usize,
}

impl CursorImage<'_> {
    pub fn pixels(&self) -> &[u8] {
        &self.data[0..self.bitmask_pos]
    }

    pub fn bitmask(&self) -> &[u8] {
        &self.data[self.bitmask_pos..]
    }
}

impl<'de> CursorImage<'de> {
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * The calculated total data size exceeds `usize::MAX`.
    /// * The `src` does not contain enough bytes to read the complete image data.
    pub fn decode(
        src: &mut ReadCursor<'de>,
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<Self, Error> {
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#cursor-pseudo-encoding
        // The data consists of width * height pixel values followed by a bitmask.
        // The bitmask consists of left-to-right, top-to-bottom scanlines, where each scanline is padded to
        // a whole number of bytes floor((width + 7) / 8).

        let width = usize::from(rect_width);
        let height = usize::from(rect_height);
        let bytes_per_pixel = usize::from(pixel_format.bits_per_pixel.bytes_per_pixel());

        let pixels_count = width.checked_mul(height).ok_or(Error::FieldTooBig {
            name: "CursorImage",
            field: "pixels_count",
        })?;
        let pixels_size = pixels_count.checked_mul(bytes_per_pixel).ok_or(Error::FieldTooBig {
            name: "CursorImage",
            field: "width * height",
        })?;

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`width` and `height` are checked above to be good"
        )]
        let bitmask_size = width.div_ceil(8) * height;

        let size = pixels_size.checked_add(bitmask_size).ok_or(Error::FieldTooBig {
            name: "CursorImage",
            field: "size",
        })?;

        ensure_size!(name: "CursorImage", in: src, size: size);
        let data = src.read_slice(size);

        Ok(Self {
            data,
            bitmask_pos: pixels_size,
        })
    }
}
