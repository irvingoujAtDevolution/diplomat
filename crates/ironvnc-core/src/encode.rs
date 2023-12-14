use alloc::vec::Vec;

use crate::{Error, TypeTag, WriteBuf, WriteCursor};

// TODO(@CBenoit): rename `PduEncode` to `Encode` (rely on the `Pdu` trait marker for the PDU semantic)

/// PDU that can be encoded into its binary form.
///
/// This trait is object-safe and may be used in a dynamic context.
pub trait PduEncode {
    /// Encodes this PDU in-place into the provided buffer and returns the number of bytes written.
    fn encode(&self, dst: &mut [u8]) -> Result<usize, Error> {
        let mut cursor = WriteCursor::new(dst);
        self.encode_cursor(&mut cursor)?;
        Ok(cursor.pos())
    }

    /// Encodes this PDU in-place using the provided `WriteCursor`.
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error>;

    /// Same as `encode` but resizes the buffer when it is too small to fit the PDU.
    fn encode_buf(&self, buf: &mut WriteBuf) -> Result<usize, Error> {
        let frame_length = self.frame_length();
        let dst = buf.unfilled_to(frame_length);
        let written = self.encode(dst)?;
        debug_assert_eq!(written, frame_length);
        buf.advance(written);
        Ok(written)
    }

    /// Same as `encode` but allocates and returns a new buffer each time.
    fn encode_vec(&self) -> Result<Vec<u8>, Error> {
        let frame_length = self.frame_length();
        let mut buf = ::alloc::vec![0; frame_length];
        let written = self.encode(&mut buf)?;
        debug_assert_eq!(written, frame_length);
        Ok(buf)
    }

    /// Computes the size in bytes for this PDU.
    fn frame_length(&self) -> usize;
}

// TODO(@CBenoit): rename to `EncodeBody`
pub trait TypedPduEncode {
    fn encode_body(&self, dst: &mut [u8]) -> Result<(), Error> {
        let mut cursor = WriteCursor::new(dst);
        self.encode_body_cursor(&mut cursor)
    }

    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error>;

    fn body_length(&self) -> usize;
}

impl<T> PduEncode for T
where
    T: TypedPduEncode + TypeTag,
{
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(T::MESSAGE_TYPE);
        self.encode_body_cursor(dst)
    }

    fn frame_length(&self) -> usize {
        1 /* message-type */ + self.body_length() /* body */
    }
}

/// Encodes and appends the PDU to the provided buffer.
#[cfg(feature = "bytes")]
pub fn encode_frame<T: PduEncode>(item: &T, buf: &mut bytes::BytesMut) -> Result<(), Error> {
    let initial_buf_len = buf.len();
    let frame_length = item.frame_length();

    // Resize the destination buffer such that the whole frame can be written to it.
    buf.resize(initial_buf_len + frame_length, 0);

    // Encode in-place at the end.
    let dst = &mut buf[initial_buf_len..];
    let written = item.encode(dst)?;
    debug_assert_eq!(written, frame_length);

    Ok(())
}
