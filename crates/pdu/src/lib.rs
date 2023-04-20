#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

#[macro_use]
mod macros;

pub mod client;
pub mod cursor;
pub mod encoding;
pub mod handshake;
pub mod initialisation;
pub mod padding;
pub mod pixel_format;
pub mod security;
pub mod server;
pub mod string;
pub mod vec;

use alloc::vec::Vec;
use core::any::Any;
use core::fmt;

use cursor::WriteCursor;

use crate::cursor::ReadCursor;

/// A hint attached to a specific PDU.
///
/// Helps deciding which concrete PDU type should be used dynamically.
pub trait PduHint: core::fmt::Debug {
    fn as_str(&self) -> &'static str;

    fn as_any(&self) -> &dyn Any;
}

assert_obj_safe!(PduHint);

/// A VNC/RFB protocol PDU.
pub trait Pdu {
    /// Hint associated to this PDU.
    const HINT: &'static dyn PduHint;

    /// Size of the fixed part of this PDU.
    const FIXED_PART_SIZE: usize;

    /// Try to find the length of this frame given the first bytes.
    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error>;
}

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
    fn encode_buf(&self, buf: &mut Vec<u8>) -> Result<usize, Error> {
        let frame_length = self.frame_length();

        if buf.len() < frame_length {
            buf.resize(frame_length, 0);
        }

        self.encode(buf)
    }

    /// Returns the PDU Hint associated to this PDU.
    fn hint(&self) -> &'static dyn PduHint;

    /// Computes the size in bytes for this PDU.
    fn frame_length(&self) -> usize;
}

assert_obj_safe!(PduEncode);

/// PDU that can be decoded from a binary input.
pub trait PduDecode<'de>: Sized {
    fn decode(src: &'de [u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_cursor(&mut cursor)
    }

    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>;
}

/// Trait used to produce an owned version of a given PDU.
pub trait IntoOwnedPdu: Sized {
    type Owned: 'static;

    fn into_owned_pdu(self) -> Self::Owned;
}

/// Similar to `PduDecode` but unconditionally returns an owned type.
pub trait PduDecodeOwned: Sized {
    fn decode_owned(src: &[u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_owned_cursor(&mut cursor)
    }

    fn decode_owned_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error>;
}

#[derive(Debug, Clone)]
pub enum Error {
    NotEnoughBytes {
        name: &'static str,
        received: usize,
        expected: usize,
    },
    InvalidMessage {
        name: &'static str,
        field: &'static str,
        reason: &'static str,
    },
    UnexpectedMessageType {
        name: &'static str,
        got: u8,
    },
    Other {
        reason: &'static str,
    },
}

#[cfg(feature = "std")]
impl std::error::Error for Error {}

#[cfg(feature = "std")]
impl From<Error> for std::io::Error {
    fn from(error: Error) -> Self {
        std::io::Error::new(std::io::ErrorKind::Other, error)
    }
}

// begin-no-coverage //
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotEnoughBytes {
                name,
                received,
                expected,
            } => write!(
                f,
                "Not enough bytes provided to decode {name}: received {received} bytes, expected {expected} bytes"
            ),
            Error::InvalidMessage { name, field, reason } => {
                write!(f, "Invalid `{field}` in {name}: {reason}")
            }
            Error::UnexpectedMessageType { name, got } => {
                write!(f, "Invalid message type ({got}) for {name}")
            }
            Error::Other { reason } => write!(f, "Other: {reason}"),
        }
    }
}
// end-no-coverage //

pub fn hint_downcast<T: PduHint + Any>(hint: &dyn PduHint) -> Option<&T> {
    hint.as_any().downcast_ref()
}

pub fn hint_is<T: PduHint + Any>(hint: &dyn PduHint) -> bool {
    hint.as_any().is::<T>()
}

/// Decodes a PDU from the given buffer.
///
/// If more bytes are required to form the next frame, `Ok(None)` is returned.
/// If a full frame is available, the bytes are consumed and `Ok(Some(frame))` is returned.
#[cfg(feature = "bytes")]
pub fn decode_frame<T>(src: &mut bytes::BytesMut) -> Result<Option<T>, Error>
where
    T: Pdu + PduDecodeOwned,
{
    let expected_frame_length = match T::find_frame_length(src) {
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
    let packet_bytes = src.split_to(expected_frame_length).freeze();

    // Parse the VNC message contained in this frame
    let message = T::decode_owned(&packet_bytes)?;
    debug_assert_eq!(packet_bytes.len(), 0);

    // Hands the frame
    Ok(Some(message))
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
