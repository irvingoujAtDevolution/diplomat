use std::io;
use std::pin::Pin;
use std::task::{ready, Context, Poll};

use futures_util::{Sink, Stream};
use ironvnc_async::codec::Ra2Codec;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_util::codec::Framed;

use crate::codec::TokioRa2Codec;

pub struct TokioRa2Stream<S> {
    framed: Framed<S, TokioRa2Codec>,
    read_buf: Option<Vec<u8>>,
}

impl<S> TokioRa2Stream<S>
where
    S: AsyncRead + AsyncWrite,
{
    pub fn new(stream: S, codec: Ra2Codec) -> Self {
        Self {
            framed: Framed::new(stream, TokioRa2Codec::new(codec)),
            read_buf: None,
        }
    }
}

impl<S> AsyncRead for TokioRa2Stream<S>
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

impl<S> AsyncWrite for TokioRa2Stream<S>
where
    S: Unpin + AsyncWrite,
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
