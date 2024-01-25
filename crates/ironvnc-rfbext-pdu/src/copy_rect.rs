use ironvnc_core::{
    ensure_fixed_part_size, ensure_size, impl_pdu_pod, Encoding, EncodingId, Error, FindLength, Hint, PduDecode,
    PduEncode, PixelFormat, ReadCursor, StaticHint, WriteCursor,
};

#[derive(Debug, Copy, Clone)]
pub struct CopyRectHint;

impl Hint for CopyRectHint {
    fn as_str(&self) -> &'static str {
        "CopyRect"
    }
}

/// The [CopyRect] (copy rectangle) encoding is a very simple and efficient encoding which can be used when the client
///  already has the same pixel data elsewhere in its framebuffer.
///
/// The encoding on the wire simply consists of an X,Y coordinate. This gives a position in the framebuffer from which
/// the client can copy the rectangle of pixel data. This can be used in a variety of situations,
/// the most obvious of which are when the user moves a window across the screen, and when the contents of a window are scrolled.
/// A less obvious use is for optimising drawing of text or other repeating patterns.
/// An intelligent server may be able to send a pattern explicitly only once, and knowing the previous position of the pattern in the framebuffer,
///  send subsequent occurrences of the same pattern using the CopyRect encoding.
///
/// [CopyRect]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#copyrect-encoding
#[derive(Debug, PartialEq, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct CopyRect {
    pub src_x_position: u16,
    pub src_y_position: u16,
}

impl_pdu_pod!(CopyRect);

impl StaticHint for CopyRect {
    const HINT: &'static dyn Hint = &CopyRectHint;
}

impl FindLength for CopyRect {
    const FIXED_PART_SIZE: usize = 2 /* src-x-position */ + 2 /* src-y-position */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl<'de> PduDecode<'de> for CopyRect {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            src_x_position: src.read_u16(),
            src_y_position: src.read_u16(),
        })
    }
}

impl PduEncode for CopyRect {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u16(self.src_x_position);

        dst.write_u16(self.src_y_position);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Encoding for CopyRect {
    const ID: EncodingId = EncodingId::COPY_RECT;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        CopyRect::find_frame_length(bytes)
    }
}
