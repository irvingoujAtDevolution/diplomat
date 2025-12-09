use alloc::vec::Vec;

use crate::{Error, TypeTag, WriteBuf, WriteCursor};

/// PDU that can be encoded into its binary form.
///
/// This trait is object-safe and may be used in a dynamic context.
pub trait Encode {
    /// Encodes this PDU in-place into the provided buffer and returns the number of bytes written.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to encode the message
    /// (e.g., the provided buffer is too small).
    fn encode(&self, dst: &mut [u8]) -> Result<usize, Error> {
        let mut cursor = WriteCursor::new(dst);
        self.encode_cursor(&mut cursor)?;
        Ok(cursor.pos())
    }

    /// Encodes this PDU in-place using the provided [`WriteCursor`].
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to encode the message
    /// (e.g., the provided buffer is too small).
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error>;

    /// Same as [`Encode::encode`] but resizes the buffer when it is too small to fit the PDU.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to encode the message
    /// (e.g., the provided buffer is too small).
    fn encode_buf(&self, buf: &mut WriteBuf) -> Result<usize, Error> {
        let frame_length = self.frame_length();
        let dst = buf.unfilled_to(frame_length);
        let written = self.encode(dst)?;
        debug_assert_eq!(written, frame_length);
        buf.advance(written);
        Ok(written)
    }

    /// Same as [`Encode::encode`] but allocates and returns a new buffer each time.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to encode the message
    /// (e.g., the provided buffer is too small).
    fn encode_vec(&self) -> Result<Vec<u8>, Error> {
        let frame_length = self.frame_length();
        let mut buf = ::alloc::vec![0; frame_length];
        let written = self.encode(&mut buf)?;
        debug_assert_eq!(written, frame_length);
        Ok(buf)
    }

    /// Computes size in bytes required for encoding of this PDU.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to encode the message
    /// (e.g., the provided buffer is too small).
    fn frame_length(&self) -> usize;
}

/// The trait which unifies the encoding for a different PDU's bodies that implement it.
pub trait EncodeBody {
    /// Encodes this PDU's body in-place into the provided buffer.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to encode the message
    /// (e.g., the provided buffer is too small).
    fn encode_body(&self, dst: &mut [u8]) -> Result<(), Error> {
        let mut cursor = WriteCursor::new(dst);
        self.encode_body_cursor(&mut cursor)
    }

    /// Encodes this PDU's body in-place into the provided buffer.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to encode the message
    /// (e.g., the provided buffer is too small).
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error>;

    /// Computes size in bytes required for encoding of this PDU's body.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to encode the message
    /// (e.g., the provided buffer is too small).
    fn body_length(&self) -> usize;
}

impl<T> Encode for T
where
    T: EncodeBody + TypeTag,
{
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(T::MESSAGE_TYPE);
        self.encode_body_cursor(dst)
    }

    fn frame_length(&self) -> usize {
        let out = 1usize /* message-type */ .saturating_add(self.body_length()) /* body */;
        debug_assert_ne!(out, usize::MAX);
        out
    }
}

/// Encodes and appends the PDU to the provided buffer.
///
/// # Errors
///
/// An error can be returned in case it's not possible to encode the message
/// (e.g., the message is not valid).
#[cfg(feature = "bytes")]
pub fn encode_frame<T: Encode>(item: &T, buf: &mut bytes::BytesMut) -> Result<(), Error> {
    let initial_buf_len = buf.len();
    let frame_length = item.frame_length();

    // Resize the destination buffer such that the whole frame can be written to it.
    let Some(to_resize) = initial_buf_len.checked_add(frame_length) else {
        return Err(Error::FieldTooBig {
            name: "encode_frame",
            field: "destination buffer resize size",
        });
    };
    buf.resize(to_resize, 0);

    // Encode in-place at the end.
    let dst = &mut buf[initial_buf_len..];
    let written = item.encode(dst)?;
    debug_assert_eq!(written, frame_length);

    Ok(())
}
