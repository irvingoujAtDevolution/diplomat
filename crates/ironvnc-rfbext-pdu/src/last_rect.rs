use ironvnc_core::{
    impl_pdu_pod, Encoding, EncodingId, Error, FindLength, Hint, PduDecode, PduEncode, PixelFormat, ReadCursor,
    StaticHint, WriteCursor,
};

#[derive(Debug, Copy, Clone)]
pub struct LastRectHint;

impl Hint for LastRectHint {
    fn as_str(&self) -> &'static str {
        "LastRect"
    }
}

/// A client which requests the [LastRect] pseudo-encoding is declaring that it does not need the exact number of
///  rectangles in a FramebufferUpdate message. Instead, it will stop parsing when it reaches a [LastRect] rectangle.
///
/// A server may thus start transmitting the FramebufferUpdate message before it knows exactly
/// how many rectangles it is going to transmit, and the server typically advertises this situation
/// by saying that it is going to send 65535 rectangles, but it then stops with a LastRect instead of sending all of them.
/// There is no further data associated with the pseudo-rectangle.
///
/// [LastRect]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#775lastrect-pseudo-encoding
#[derive(Default, Debug, PartialEq, Clone, Copy)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct LastRect;

impl_pdu_pod!(LastRect);

impl StaticHint for LastRect {
    const HINT: &'static dyn Hint = &LastRectHint;
}

impl FindLength for LastRect {
    const FIXED_PART_SIZE: usize = 0;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl<'de> PduDecode<'de> for LastRect {
    fn decode_cursor(_: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(Self)
    }
}

impl PduEncode for LastRect {
    fn encode_cursor(&self, _: &mut WriteCursor<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Encoding for LastRect {
    const ID: EncodingId = EncodingId::LAST_RECT;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        Self::find_frame_length(bytes)
    }
}
