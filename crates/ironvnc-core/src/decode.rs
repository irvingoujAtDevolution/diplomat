use crate::{Error, FindLength, NeedsContext, ReadCursor, StaticName, TypeTag};

// TODO(@CBenoit): rename `PduDecode` to `Decode` (rely on the `Pdu` trait marker for the PDU semantic)

/// PDU that can be decoded from a binary input.
pub trait PduDecode<'de>: Sized {
    fn decode(src: &'de [u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_cursor(&mut cursor)
    }

    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>;
}

/// Similar to `PduDecode` but unconditionally returns an owned type.
pub trait PduDecodeOwned: Sized {
    fn decode_owned(src: &[u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_owned_cursor(&mut cursor)
    }

    fn decode_owned_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error>;
}

// TODO(@CBenoit): rename to `DecodeBody`
pub trait TypedPduDecode<'de>: Sized {
    fn decode_body(src: &'de [u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_body_cursor(&mut cursor)
    }

    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>;
}

impl<'de, T> PduDecode<'de> for T
where
    T: TypedPduDecode<'de> + TypeTag + FindLength + StaticName,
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
pub trait PduDecodeWithContext<'de>: Sized + NeedsContext {
    fn decode_with_context<'ctx>(src: &'de [u8], ctx: Self::Context<'ctx>) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_cursor_with_context(&mut cursor, ctx)
    }

    fn decode_cursor_with_context<'ctx>(src: &mut ReadCursor<'de>, ctx: Self::Context<'ctx>) -> Result<Self, Error>;
}

/// Decodes a PDU from the given buffer.
///
/// If more bytes are required to form the next frame, `Ok(None)` is returned.
/// If a full frame is available, the bytes are consumed and `Ok(Some(frame))` is returned.
#[cfg(feature = "bytes")]
pub fn decode_frame<F>(src: &mut bytes::BytesMut, find_frame_length_fn: F) -> Result<Option<bytes::Bytes>, Error>
where
    F: FnOnce(&[u8]) -> Result<usize, Error>,
{
    let expected_frame_length = match find_frame_length_fn(src) {
        Ok(length) => length,
        Err(Error::NotEnoughBytes { received, expected, .. }) => {
            // Not enough bytes to find the frame length, reserve more space immediately
            src.reserve(expected - received);
            return Ok(None);
        }
        Err(e) => return Err(e),
    };

    if src.len() < expected_frame_length {
        // The full packet has not arrived yet.
        // Reserve enough space in the buffer to fit the whole frame (good performance-wise).
        src.reserve(expected_frame_length - src.len());

        // Inform the caller that more bytes are required to form the next frame.
        return Ok(None);
    }

    // `split_to` is modifying `src` such that it no longer contains this frame (`advance` could have been used as well)
    let packet_frame = src.split_to(expected_frame_length).freeze();

    // Hands the frame
    Ok(Some(packet_frame))
}
