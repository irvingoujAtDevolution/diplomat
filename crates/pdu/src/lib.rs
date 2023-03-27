#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

#[macro_use]
mod macros;

pub mod client;
pub mod encoding;
pub mod handshake;
pub mod initialisation;
pub mod padding;
pub mod pixel_format;
pub mod security;
pub mod server;
pub mod string;

use core::any::Any;
use core::fmt;

use bytes::{Bytes, BytesMut};

pub trait PduHint: core::fmt::Debug {
    fn as_str(&self) -> &'static str;

    fn as_any(&self) -> &dyn Any;
}

static_assertions::assert_obj_safe!(PduHint);

pub trait PduEncode {
    fn encode(&self, dst: &mut BytesMut) -> Result<(), Error>;

    fn hint(&self) -> &'static dyn PduHint;

    fn frame_length(&self) -> usize;
}

static_assertions::assert_obj_safe!(PduEncode);

pub trait PduDecode {
    const HINT: &'static dyn PduHint;

    const FIXED_PART_SIZE: usize;

    fn decode(src: &mut Bytes) -> Result<Self, Error>
    where
        Self: Sized;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error>;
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
        }
    }
}
// end-no-coverage //

pub fn decode_frame<T: PduDecode>(src: &mut BytesMut) -> Result<Option<T>, Error> {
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
    let mut packet_bytes = src.split_to(expected_frame_length).freeze();

    // Parse the VNC message contained in this frame
    let message = T::decode(&mut packet_bytes)?;
    debug_assert_eq!(packet_bytes.len(), 0);

    // Hands the frame
    Ok(Some(message))
}

pub fn encode_frame<T: PduEncode>(item: &T, dst: &mut BytesMut) -> Result<(), Error> {
    item.encode(dst)?;
    Ok(())
}

pub fn hint_downcast<T: PduHint + Any>(hint: &dyn PduHint) -> Option<&T> {
    hint.as_any().downcast_ref()
}

pub fn hint_is<T: PduHint + Any>(hint: &dyn PduHint) -> bool {
    hint.as_any().is::<T>()
}
