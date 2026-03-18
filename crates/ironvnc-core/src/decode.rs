use crate::{Error, FindLength, NeedsContext, ReadCursor, StaticName, TypeTag};

/// PDU that can be decoded from a binary input.
pub trait Decode<'de>: Sized {
    /// Decodes a PDU from a binary input.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to decode the message
    /// (e.g., too little data passed).
    fn decode(src: &'de [u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_cursor(&mut cursor)
    }

    /// Decodes a PDU from a cursor.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to decode the message
    /// (e.g., too little data passed).
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>;
}

/// Similar to [`Decode`] but unconditionally returns an owned type.
pub trait DecodeOwned: Sized {
    /// Decodes an owned PDU from a binary input.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to decode the message
    /// (e.g., too little data passed).
    fn decode_owned(src: &[u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_owned_cursor(&mut cursor)
    }

    /// Decodes an owned PDU from a cursor.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to decode the message
    /// (e.g., too little data passed).
    fn decode_owned_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error>;
}

/// PDU whose body can be decoded.
pub trait DecodeBody<'de>: Sized {
    /// Decodes the body of a PDU from a binary input.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to decode the message
    /// (e.g., too little data passed).
    fn decode_body(src: &'de [u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_body_cursor(&mut cursor)
    }

    /// Decodes the body of a PDU from a [`ReadCursor`].
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to decode the message
    /// (e.g., too little data passed).
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>;
}

impl<'de, T> Decode<'de> for T
where
    T: DecodeBody<'de> + TypeTag + FindLength + StaticName,
{
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let message_type = src.read_u8();

        if message_type != T::MESSAGE_TYPE {
            return Err(Error::UnexpectedMessageType {
                name: Self::NAME,
                got: message_type,
            });
        }

        Self::decode_body_cursor(src)
    }
}

/// PDU that can be decoded from a binary input and provided context.
pub trait DecodeWithContext<'de>: Sized + NeedsContext {
    /// Decodes PDU from a binary input with provided context.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to decode the message
    /// (e.g., too little data passed).
    fn decode_with_context(src: &'de [u8], ctx: Self::Context<'_>) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_cursor_with_context(&mut cursor, ctx)
    }

    /// Decodes PDU from a [`ReadCursor`] with provided context.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to decode the message
    /// (e.g., too little data passed).
    fn decode_cursor_with_context(src: &mut ReadCursor<'de>, ctx: Self::Context<'_>) -> Result<Self, Error>;
}

/// Decodes a PDU from the given buffer.
///
/// If more bytes are required to form the next frame, `Ok(None)` is returned.
/// If a full frame is available, the bytes are consumed and `Ok(Some(frame))` is returned.
///
/// # Errors
///
/// Returns an error in case finding a frame length using `find_frame_length_fn` failed.
#[cfg(feature = "bytes")]
pub fn decode_frame<F>(src: &mut bytes::BytesMut, find_frame_length_fn: F) -> Result<Option<bytes::Bytes>, Error>
where
    F: FnOnce(&[u8]) -> Result<Option<usize>, Error>,
{
    let Some(expected_frame_length) = find_frame_length_fn(src)? else {
        return Ok(None);
    };

    if src.len() < expected_frame_length {
        // The full packet has not arrived yet.
        // Reserve enough space in the buffer to fit the whole frame (good performance-wise).
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`expected_frame_length` > `src.len()`, so it can't underflow"
        )]
        let reserve_amount = expected_frame_length - src.len();
        src.reserve(reserve_amount);

        // Inform the caller that more bytes are required to form the next frame.
        return Ok(None);
    }

    // `split_to` is modifying `src` such that it no longer contains this frame (`advance` could have been used as well)
    let packet_frame = src.split_to(expected_frame_length).freeze();

    // Hands the frame
    Ok(Some(packet_frame))
}
