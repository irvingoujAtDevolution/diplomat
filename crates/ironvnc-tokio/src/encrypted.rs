use core::pin::Pin;
use core::task::{Context, Poll, ready};
use std::io;

use futures_util::{Sink as _, Stream as _};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_util::codec::{Decoder, Encoder, Framed};

pub struct TokioEncryptedStream<S, C> {
    framed: Framed<S, C>,
    read_buf: Option<Vec<u8>>,
}

impl<S, C> TokioEncryptedStream<S, C>
where
    S: AsyncRead + AsyncWrite,
    C: Encoder<Vec<u8>> + Decoder,
{
    pub fn new(stream: S, encoder: C) -> Self {
        Self {
            framed: Framed::new(stream, encoder),
            read_buf: None,
        }
    }
}

impl<S, C> AsyncRead for TokioEncryptedStream<S, C>
where
    S: Unpin + AsyncRead,
    C: Decoder<Item = Vec<u8>, Error = io::Error>,
{
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let mut message = if let Some(leftover) = self.read_buf.take() {
            leftover
        } else {
            match ready!(Pin::new(&mut self.framed).poll_next(cx)) {
                Some(Ok(message)) => message,
                Some(Err(err)) => return Poll::Ready(Err(io::Error::other(err))),
                None => return Poll::Ready(Ok(())),
            }
        };

        let bytes_to_copy = core::cmp::min(buf.remaining(), message.len());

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

impl<S, C> AsyncWrite for TokioEncryptedStream<S, C>
where
    S: Unpin + AsyncWrite,
    C: Encoder<Vec<u8>, Error = io::Error>,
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

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.framed).poll_close(cx)
    }
}
