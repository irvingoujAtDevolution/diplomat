use std::io;

use bytes::{Bytes, BytesMut};
use ironvnc_core::PduEncode;

pub trait StreamWrapper: Sized {
    type InnerStream;

    fn from_inner(stream: Self::InnerStream) -> Self;

    fn into_inner(self) -> Self::InnerStream;

    fn get_inner(&self) -> &Self::InnerStream;

    fn get_inner_mut(&mut self) -> &mut Self::InnerStream;
}

pub trait FramedRead {
    type ReadFut<'r>: core::future::Future<Output = io::Result<usize>> + 'r
    where
        Self: 'r;

    fn read<'a>(&'a mut self, buf: &'a mut BytesMut) -> Self::ReadFut<'a>;
}

pub trait FramedWrite {
    type WriteAllFut<'w>: core::future::Future<Output = io::Result<()>> + 'w
    where
        Self: 'w;

    fn write_all<'a>(&'a mut self, buf: &'a [u8]) -> Self::WriteAllFut<'a>;
}

pub struct Framed<S> {
    stream: S,
    buf: BytesMut,
}

impl<S> Framed<S> {
    pub fn peek(&self) -> &[u8] {
        &self.buf
    }

    pub fn new(stream: S) -> Self {
        Self {
            stream,
            buf: BytesMut::new(),
        }
    }
}

impl<S> Framed<S>
where
    S: StreamWrapper,
{
    pub fn new_leftover(stream: S::InnerStream, leftover: BytesMut) -> Self {
        Self {
            stream: S::from_inner(stream),
            buf: leftover,
        }
    }

    pub fn into_inner(self) -> (S::InnerStream, BytesMut) {
        (self.stream.into_inner(), self.buf)
    }

    pub fn into_inner_no_leftover(self) -> S::InnerStream {
        let (stream, leftover) = self.into_inner();
        debug_assert_eq!(leftover.len(), 0, "unexpected leftover");
        stream
    }

    pub fn get_inner(&self) -> (&S::InnerStream, &BytesMut) {
        (self.stream.get_inner(), &self.buf)
    }

    pub fn get_inner_mut(&mut self) -> (&mut S::InnerStream, &mut BytesMut) {
        (self.stream.get_inner_mut(), &mut self.buf)
    }
}

/// Function to call when there are no more bytes available to be read from the underlying I/O.
fn decode_frame_eof<F>(buf: &mut BytesMut, find_frame_length_fn: F) -> io::Result<Option<Bytes>>
where
    F: FnOnce(&[u8]) -> Result<Option<usize>, ironvnc_core::Error>,
{
    match ironvnc_core::decode_frame(buf, find_frame_length_fn)? {
        Some(frame) => Ok(Some(frame)),
        None => {
            if buf.is_empty() {
                Ok(None)
            } else {
                Err(io::Error::new(io::ErrorKind::UnexpectedEof, "not enough bytes"))
            }
        }
    }
}

impl<S> Framed<S>
where
    S: Unpin + FramedRead,
{
    pub async fn read_frame<F>(&mut self, find_frame_length_fn: F) -> io::Result<Option<Bytes>>
    where
        F: Fn(&[u8]) -> Result<Option<usize>, ironvnc_core::Error>,
    {
        // Try decoding and see if a frame has been received already
        if let Some(frame) = ironvnc_core::decode_frame(&mut self.buf, &find_frame_length_fn)? {
            return Ok(Some(frame));
        }

        let len = self.read().await?;

        // Handle EOF
        if len == 0 {
            let frame = decode_frame_eof(&mut self.buf, find_frame_length_fn)?;
            return Ok(frame);
        }

        Ok(None)
    }

    pub async fn read_exact(&mut self, length: usize) -> io::Result<Bytes> {
        loop {
            if self.buf.len() >= length {
                return Ok(self.buf.split_to(length).freeze());
            } else {
                self.buf.reserve(length - self.buf.len());
            }

            let len = self.read().await?;

            // Handle EOF
            if len == 0 {
                return if self.buf.len() >= length {
                    Ok(self.buf.split_to(length).freeze())
                } else {
                    Err(io::Error::new(io::ErrorKind::UnexpectedEof, "not enough bytes"))
                };
            }
        }
    }

    /// Reads from stream and fills internal buffer
    pub async fn read(&mut self) -> io::Result<usize> {
        self.stream.read(&mut self.buf).await
    }
}

impl<S> Framed<S>
where
    S: Unpin + FramedWrite,
{
    pub async fn write_frame<T: PduEncode>(&mut self, message: &T) -> io::Result<()> {
        let mut buf = BytesMut::new();
        ironvnc_core::encode_frame(message, &mut buf)?;

        self.stream.write_all(&buf).await?;

        Ok(())
    }

    pub async fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.stream.write_all(buf).await?;

        Ok(())
    }
}
