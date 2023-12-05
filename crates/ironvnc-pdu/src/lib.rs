#![cfg_attr(not(feature = "std"), no_std)]

// TODO(@CBenoit): rename crate to ironvnc-rfc6143-pdu

extern crate alloc;

#[macro_use]
mod macros;

pub mod client;
pub mod clipboard;
pub mod cursor;
pub mod encoding;
pub mod handshake;
pub mod initialisation;
pub mod padding;
pub mod pixel_format;
pub mod screen;
pub mod security;
pub mod server;
pub mod string;
pub mod vec;
pub mod write_buf;

// TODO(@CBenoit): move foundational types and traits to ironvnc-core

use alloc::vec::Vec;
use core::any::Any;
use core::fmt;

use cursor::WriteCursor;
use write_buf::WriteBuf;

use crate::cursor::ReadCursor;
use crate::string::VncString;

/// A hint attached to a specific PDU.
///
/// Helps deciding which concrete PDU type should be used dynamically.
pub trait PduHint: core::fmt::Debug {
    fn as_str(&self) -> &'static str;

    fn as_any(&self) -> &dyn Any;
}

/// A VNC/RFB protocol PDU.
pub trait Pdu {
    /// Hint associated to this PDU.
    const HINT: &'static dyn PduHint;

    /// Size of the fixed part of this PDU.
    const FIXED_PART_SIZE: usize;

    /// Try to find the length of this frame given the first bytes.
    // FIXME(#188): change signature to return Result<Option<usize>, Error> instead
    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error>;
}

pub trait PduWithContext: Pdu {
    type Context<'ctx>;

    // FIXME(@CBenoit): It feels a bit clunky to have two different find_frame_length implemented for the same type,
    // with one of the two that is actually always failing (in this case: Pdu::find_frame_length will never work).
    // Maybe find_frame_length should not be part of the `Pdu` trait, and be moved to the `PduDecode` family instead?
    // I can’t remember why I didn’t originally make this choice.
    fn find_frame_length(bytes: &[u8], ctx: Self::Context<'_>) -> Result<usize, Error>;
}

pub trait TypedPdu {
    const HINT: &'static dyn PduHint;

    const MESSAGE_TYPE: u8;

    const BODY_FIXED_PART_SIZE: usize;

    fn find_body_length(bytes: &[u8]) -> Result<usize, Error>;
}

impl<T> Pdu for T
where
    T: TypedPdu,
{
    const HINT: &'static dyn PduHint = <Self as TypedPdu>::HINT;

    const FIXED_PART_SIZE: usize = 1 /* message-type */ + <Self as TypedPdu>::BODY_FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);
        let body_length = Self::find_body_length(&bytes[1..])?;
        Ok(1 + body_length)
    }
}

pub trait TypedPduEncode {
    fn encode_body(&self, dst: &mut [u8]) -> Result<(), Error> {
        let mut cursor = WriteCursor::new(dst);
        self.encode_body_cursor(&mut cursor)
    }

    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error>;

    fn hint(&self) -> &'static dyn PduHint;

    fn body_length(&self) -> usize;
}

impl<T> PduEncode for T
where
    T: TypedPduEncode + TypedPdu,
{
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(T::MESSAGE_TYPE);
        self.encode_body_cursor(dst)
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPduEncode>::hint(self)
    }

    fn frame_length(&self) -> usize {
        1 + self.body_length()
    }
}

pub trait TypedPduDecode<'de>: Sized {
    fn decode_body(src: &'de [u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_body_cursor(&mut cursor)
    }

    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>;
}

impl<'de, T> PduDecode<'de> for T
where
    T: TypedPduDecode<'de> + TypedPdu,
{
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let message_type = src.read_u8();

        if message_type != T::MESSAGE_TYPE {
            return Err(Error::UnexpectedMessageType {
                name: Self::HINT.as_str(),
                got: message_type,
            });
        }

        Self::decode_body_cursor(src)
    }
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

    /// Returns the PDU Hint associated to this PDU.
    fn hint(&self) -> &'static dyn PduHint;

    /// Computes the size in bytes for this PDU.
    fn frame_length(&self) -> usize;
}

/// PDU that can be decoded from a binary input.
pub trait PduDecode<'de>: Sized {
    fn decode(src: &'de [u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_cursor(&mut cursor)
    }

    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>;
}

/// PDU that can be decoded from a binary input and provided context.
pub trait PduDecodeWithContext<'de>: Sized + PduWithContext {
    fn decode_with_context<'ctx>(src: &'de [u8], ctx: Self::Context<'ctx>) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_cursor_with_context(&mut cursor, ctx)
    }

    fn decode_cursor_with_context<'ctx>(src: &mut ReadCursor<'de>, ctx: Self::Context<'ctx>) -> Result<Self, Error>;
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

// TODO(@CBenoit): move Error to a separate crate?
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
        context: ErrorContext,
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
                "not enough bytes provided to decode {name}: received {received} bytes, expected {expected} bytes"
            ),
            Error::InvalidMessage { name, field, reason } => {
                write!(f, "invalid `{field}` in {name}: {reason}")
            }
            Error::UnexpectedMessageType { name, got } => {
                write!(f, "invalid message type ({got}) for {name}")
            }
            Error::Other { context } => {
                write!(f, "other: {}", context.context)?;
                if let Some(reason) = &context.reason {
                    write!(f, ": {reason}")?;
                }

                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct ErrorContext {
    context: &'static str,
    reason: Option<VncString>,
}

impl ErrorContext {
    pub fn new(context: &'static str) -> Self {
        Self { context, reason: None }
    }

    pub fn with_reason<T: Into<VncString>>(mut self, reason: T) -> Self {
        self.reason = Some(reason.into());

        self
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

#[cfg(feature = "arbitrary")]
pub trait ArbitraryWithContext<'a>: Sized {
    type Context<'ctx>;

    fn arbitrary_with_context<'ctx>(
        u: &mut arbitrary::Unstructured<'a>,
        ctx: Self::Context<'ctx>,
    ) -> arbitrary::Result<Self>;
}
