use core::pin::Pin;
use core::task::{Context, Poll};
use std::io;

use asynchronous_codec::{Decoder, Encoder, Framed};
use futures_util::{AsyncRead, AsyncWrite, Sink as _, Stream as _, ready};

pub struct FuturesEncryptedStream<S, C> {
    framed: Framed<S, C>,
    read_buf: Option<Vec<u8>>,
}

impl<S, C> FuturesEncryptedStream<S, C>
where
    S: AsyncRead + AsyncWrite,
    C: Encoder + Decoder,
{
    pub fn new(stream: S, codec: C) -> Self {
        Self {
            framed: Framed::new(stream, codec),
            read_buf: None,
        }
    }
}

impl<S, C> AsyncRead for FuturesEncryptedStream<S, C>
where
    S: AsyncRead + Unpin,
    C: Decoder<Item = Vec<u8>, Error = io::Error>,
{
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut [u8]) -> Poll<io::Result<usize>> {
        let mut message = if let Some(leftover) = self.read_buf.take() {
            leftover
        } else {
            match ready!(Pin::new(&mut self.framed).poll_next(cx)) {
                Some(Ok(message)) => message,
                Some(Err(err)) => return Poll::Ready(Err(io::Error::other(err))),
                None => return Poll::Ready(Ok(0)),
            }
        };

        let bytes_to_copy = core::cmp::min(buf.len(), message.len());

        let (dst, _) = buf.split_at_mut(bytes_to_copy);
        dst.copy_from_slice(&message[..bytes_to_copy]);

        if message.len() > bytes_to_copy {
            message.drain(..bytes_to_copy);
            self.read_buf = Some(message);
        }

        Poll::Ready(Ok(bytes_to_copy))
    }
}

impl<S, C> AsyncWrite for FuturesEncryptedStream<S, C>
where
    S: AsyncWrite + Unpin,
    C: Encoder<Item<'static> = Vec<u8>, Error = io::Error>,
{
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        if let Err(err) = ready!(Pin::new(&mut self.framed).poll_ready(cx)) {
            return Poll::Ready(Err(err));
        };

        if let Err(err) = Pin::new(&mut self.framed).start_send(buf.to_vec()) {
            return Poll::Ready(Err(err));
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
