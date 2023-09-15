use std::io;

use bytes::BytesMut;
use ironvnc_pdu::{Pdu, PduDecodeOwned, PduEncode};

pub struct Framed<S> {
    stream: S,
    buf: BytesMut,
}

impl<S> Framed<S> {
    pub fn new(stream: S) -> Self {
        Self {
            stream,
            buf: BytesMut::new(),
        }
    }

    pub fn new_leftover(stream: S, leftover: BytesMut) -> Self {
        Self { stream, buf: leftover }
    }

    pub fn into_inner(self) -> (S, BytesMut) {
        (self.stream, self.buf)
    }

    pub fn into_inner_no_leftover(self) -> S {
        let (stream, leftover) = self.into_inner();
        debug_assert_eq!(leftover.len(), 0, "unexpected leftover");
        stream
    }

    pub fn get_inner(&self) -> (&S, &BytesMut) {
        (&self.stream, &self.buf)
    }

    pub fn get_inner_mut(&mut self) -> (&mut S, &mut BytesMut) {
        (&mut self.stream, &mut self.buf)
    }

    pub fn peek(&self) -> &[u8] {
        &self.buf
    }
}

/// Function to call when there are no more bytes available to be read from the underlying I/O.
fn decode_frame_eof<T>(buf: &mut BytesMut) -> io::Result<Option<T>>
where
    T: PduDecodeOwned + Pdu,
{
    match ironvnc_pdu::decode_frame(buf)? {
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

#[cfg(feature = "tokio")]
mod __tokio_impl {
    use bytes::Bytes;
    use tokio::io::{AsyncRead, AsyncWrite};

    use super::*;

    impl<S> Framed<S>
    where
        S: Unpin + AsyncRead,
    {
        pub async fn read_frame<T>(&mut self) -> io::Result<Option<T>>
        where
            T: PduDecodeOwned + Pdu,
        {
            use tokio::io::AsyncReadExt as _;

            loop {
                // Try decoding and see if a frame has been received already
                if let Some(frame) = ironvnc_pdu::decode_frame(&mut self.buf)? {
                    return Ok(Some(frame));
                }

                let len = self.stream.read_buf(&mut self.buf).await?;

                // Handle EOF
                if len == 0 {
                    let frame = decode_frame_eof(&mut self.buf)?;
                    return Ok(frame);
                }
            }
        }

        pub async fn read_exact(&mut self, length: usize) -> io::Result<Bytes> {
            use tokio::io::AsyncReadExt as _;

            loop {
                if self.buf.len() >= length {
                    return Ok(self.buf.split_to(length).freeze());
                } else {
                    self.buf.reserve(length - self.buf.len());
                }

                let len = self.stream.read_buf(&mut self.buf).await?;

                // Handle EOF
                if len == 0 {
                    if self.buf.len() >= length {
                        return Ok(self.buf.split_to(length).freeze());
                    } else {
                        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "not enough bytes"));
                    }
                }
            }
        }

        /// Reads from stream and fills internal buffer
        pub async fn read(&mut self) -> io::Result<usize> {
            use tokio::io::AsyncReadExt as _;

            self.stream.read_buf(&mut self.buf).await
        }
    }

    impl<S> Framed<S>
    where
        S: Unpin + AsyncWrite,
    {
        pub async fn write_frame<T: PduEncode>(&mut self, message: &T) -> io::Result<()> {
            use tokio::io::AsyncWriteExt as _;

            let mut buf = BytesMut::new();
            ironvnc_pdu::encode_frame(message, &mut buf)?;

            self.stream.write_all(&buf).await?;
            self.stream.flush().await?;

            Ok(())
        }

        pub async fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
            use tokio::io::AsyncWriteExt as _;

            self.stream.write_all(buf).await?;
            self.stream.flush().await?;

            Ok(())
        }
    }
}

#[cfg(feature = "futures")]
mod __futures_impl {
    use bytes::Bytes;
    use futures_util::io::{AsyncRead, AsyncWrite};

    use super::*;

    impl<S> Framed<S>
    where
        S: Unpin + AsyncRead,
    {
        pub async fn read_frame<T>(&mut self) -> io::Result<Option<T>>
        where
            T: PduDecodeOwned + Pdu,
        {
            use futures_util::io::AsyncReadExt as _;

            loop {
                // Try decoding and see if a frame has been received already
                if let Some(frame) = ironvnc_pdu::decode_frame(&mut self.buf)? {
                    return Ok(Some(frame));
                }

                // NOTE(perf): tokio implementation is more efficient
                let mut read_bytes = [0u8; 1024];
                let len = self.stream.read(&mut read_bytes[..]).await?;
                self.buf.extend_from_slice(&read_bytes[..len]);

                // Handle EOF
                if len == 0 {
                    let frame = decode_frame_eof(&mut self.buf)?;
                    return Ok(frame);
                }
            }
        }

        pub async fn read_exact(&mut self, length: usize) -> io::Result<Bytes> {
            use futures_util::io::AsyncReadExt as _;

            loop {
                if self.buf.len() >= length {
                    return Ok(self.buf.split_to(length).freeze());
                } else {
                    self.buf.reserve(length - self.buf.len());
                }

                // NOTE(perf): tokio implementation is more efficient
                let mut read_bytes = [0u8; 1024];
                let len = self.stream.read(&mut read_bytes[..]).await?;
                self.buf.extend_from_slice(&read_bytes[..len]);

                // Handle EOF
                if len == 0 {
                    if self.buf.len() >= length {
                        return Ok(self.buf.split_to(length).freeze());
                    } else {
                        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "not enough bytes"));
                    }
                }
            }
        }

        /// Reads from stream and fills internal buffer
        pub async fn read(&mut self) -> io::Result<usize> {
            use futures_util::io::AsyncReadExt as _;

            // NOTE(perf): tokio implementation is more efficient
            let mut read_bytes = [0u8; 1024];
            let len = self.stream.read(&mut read_bytes[..]).await?;
            self.buf.extend_from_slice(&read_bytes[..len]);

            Ok(len)
        }
    }

    impl<S> Framed<S>
    where
        S: Unpin + AsyncWrite,
    {
        pub async fn write_frame<T: PduEncode>(&mut self, message: &T) -> io::Result<()> {
            use futures_util::io::AsyncWriteExt as _;

            let mut buf = BytesMut::new();
            ironvnc_pdu::encode_frame(message, &mut buf)?;

            self.stream.write_all(&buf).await?;
            self.stream.flush().await?;

            Ok(())
        }

        pub async fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
            use futures_util::io::AsyncWriteExt as _;

            self.stream.write_all(buf).await?;
            self.stream.flush().await?;

            Ok(())
        }
    }
}
