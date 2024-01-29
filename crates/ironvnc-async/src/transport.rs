use std::io;
use std::io::ErrorKind;
use std::pin::Pin;
use std::task::{Context, Poll};

#[cfg(feature = "futures")]
use asynchronous_codec::Framed;
use bytes::BytesMut;
#[cfg(feature = "futures")]
use futures_util::io::{AsyncRead, AsyncWrite};
use ironrealvnc_pdu::rsa_aes::{OwnedRsaAesMessage, RsaAesMessage};
use ironvnc_connector::security_handshake::Ra2Context;
#[cfg(feature = "tokio")]
use tokio::io::{AsyncRead, AsyncWrite};
#[cfg(feature = "tokio")]
use tokio_util::codec::Framed;

use crate::codec::VncCodec;

pub trait AsyncReadWrite: AsyncRead + AsyncWrite {}

impl<T> AsyncReadWrite for T where T: AsyncRead + AsyncWrite {}

pub type ErasedReadWrite = Box<dyn AsyncReadWrite + Unpin>;

pub struct Ra2Stream<S> {
    framed: Framed<S, Ra2Codec>,
    read_buf: Option<Vec<u8>>,
}

impl<S> Ra2Stream<S>
where
    S: AsyncRead + AsyncWrite,
{
    pub fn new(stream: S, context: Ra2Context) -> Self {
        Self {
            framed: Framed::new(stream, Ra2Codec::new(context)),
            read_buf: None,
        }
    }
}

pub struct Ra2Codec {
    ra2_context: Ra2Context,
    vnc_codec: VncCodec<OwnedRsaAesMessage>,
}

impl Ra2Codec {
    pub fn new(ra2_context: Ra2Context) -> Self {
        Self {
            ra2_context,
            vnc_codec: VncCodec::new(),
        }
    }
}

#[cfg(feature = "tokio")]
mod __tokio_impl {
    use futures_core::{ready, Stream};
    use futures_sink::Sink;
    use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
    use tokio_util::codec::{Decoder, Encoder};

    use super::*;

    impl Decoder for Ra2Codec {
        type Item = Vec<u8>;
        type Error = io::Error;

        fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Self::Item>, Self::Error> {
            let message = match self.vnc_codec.decode(src)? {
                Some(message) => message,
                None => return Ok(None),
            };

            let decrypted = match self.ra2_context.decrypt(message) {
                Ok(decrypted) => decrypted,
                Err(err) => {
                    return Err(io::Error::new(ErrorKind::Other, err));
                }
            };

            Ok(Some(decrypted))
        }
    }

    impl Encoder<Vec<u8>> for Ra2Codec {
        type Error = io::Error;

        fn encode(&mut self, item: Vec<u8>, dst: &mut BytesMut) -> Result<(), Self::Error> {
            let encrypted_message = self
                .ra2_context
                .encrypt(&item)
                .map_err(|err| io::Error::new(ErrorKind::Other, err))?;

            self.vnc_codec.encode(
                RsaAesMessage {
                    encrypted_message: encrypted_message.into(),
                },
                dst,
            )
        }
    }

    impl<S> AsyncRead for Ra2Stream<S>
    where
        S: Unpin + AsyncRead,
    {
        fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
            let mut message = if let Some(leftover) = self.read_buf.take() {
                leftover
            } else {
                match ready!(Pin::new(&mut self.framed).poll_next(cx)) {
                    Some(Ok(message)) => message,
                    Some(Err(err)) => return Poll::Ready(Err(io::Error::new(io::ErrorKind::Other, err))),
                    None => return Poll::Ready(Ok(())),
                }
            };

            let bytes_to_copy = std::cmp::min(buf.remaining(), message.len());

            let dst = buf.initialize_unfilled_to(bytes_to_copy);
            dst.copy_from_slice(&message[..bytes_to_copy]);
            buf.advance(bytes_to_copy);

            if message.len() > bytes_to_copy {
                message.drain(..bytes_to_copy);
                self.read_buf = Some(message);
            }

            Poll::Ready(Ok(()))
        }
    }

    impl<S> AsyncWrite for Ra2Stream<S>
    where
        S: Unpin + AsyncWrite,
    {
        fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
            match ready!(Pin::new(&mut self.framed).poll_ready(cx)) {
                Ok(()) => {}
                Err(err) => return Poll::Ready(Err(err)),
            };

            match Pin::new(&mut self.framed).start_send(buf.to_vec()) {
                Ok(()) => {}
                Err(err) => return Poll::Ready(Err(err)),
            };

            Poll::Ready(Ok(buf.len()))
        }

        fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.framed).poll_flush(cx)
        }

        fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.framed).poll_close(cx)
        }
    }
}

#[cfg(feature = "futures")]
mod __futures_impl {
    use asynchronous_codec::{Decoder, Encoder};
    use futures_sink::Sink;
    use futures_util::{ready, AsyncRead, AsyncWrite, Stream};

    use super::*;

    impl Decoder for Ra2Codec {
        type Item = Vec<u8>;
        type Error = io::Error;

        fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Self::Item>, Self::Error> {
            let message = match self.vnc_codec.decode(src)? {
                Some(message) => message,
                None => return Ok(None),
            };

            let decrypted = match self.ra2_context.decrypt(message) {
                Ok(decrypted) => decrypted,
                Err(err) => {
                    return Err(io::Error::new(ErrorKind::Other, err));
                }
            };

            Ok(Some(decrypted))
        }
    }

    impl Encoder for Ra2Codec {
        type Item<'a> = Vec<u8>;
        type Error = io::Error;

        fn encode(&mut self, item: Self::Item<'_>, dst: &mut BytesMut) -> Result<(), Self::Error> {
            let encrypted_message = self
                .ra2_context
                .encrypt(&item)
                .map_err(|err| io::Error::new(ErrorKind::Other, err))?;

            self.vnc_codec.encode(
                RsaAesMessage {
                    encrypted_message: encrypted_message.into(),
                },
                dst,
            )
        }
    }

    impl<S> AsyncRead for Ra2Stream<S>
    where
        S: AsyncRead + Unpin,
    {
        fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut [u8]) -> Poll<io::Result<usize>> {
            let mut message = if let Some(leftover) = self.read_buf.take() {
                leftover
            } else {
                match ready!(Pin::new(&mut self.framed).poll_next(cx)) {
                    Some(Ok(message)) => message,
                    Some(Err(err)) => return Poll::Ready(Err(io::Error::new(io::ErrorKind::Other, err))),
                    None => return Poll::Ready(Ok(0)),
                }
            };

            let bytes_to_copy = std::cmp::min(buf.len(), message.len());

            let (dst, _) = buf.split_at_mut(bytes_to_copy);
            dst.copy_from_slice(&message);

            if message.len() > bytes_to_copy {
                message.drain(..bytes_to_copy);
                self.read_buf = Some(message);
            }

            Poll::Ready(Ok(bytes_to_copy))
        }
    }

    impl<S> AsyncWrite for Ra2Stream<S>
    where
        S: AsyncWrite + Unpin,
    {
        fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
            match ready!(Pin::new(&mut self.framed).poll_ready(cx)) {
                Ok(()) => {}
                Err(err) => return Poll::Ready(Err(err)),
            };

            match Pin::new(&mut self.framed).start_send(buf.to_vec()) {
                Ok(()) => {}
                Err(err) => return Poll::Ready(Err(err)),
            };

            Poll::Ready(Ok(buf.len()))
        }

        fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.framed).poll_flush(cx)
        }

        fn poll_close(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.framed).poll_close(cx)
        }
    }
}
