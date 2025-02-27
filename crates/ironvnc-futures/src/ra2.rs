use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use asynchronous_codec::Framed;
use futures_util::{AsyncRead, AsyncWrite, Sink, Stream, ready};
use ironvnc_async::codec::Ra2Codec;

use crate::codec::FuturesRa2Codec;

pub struct FuturesRa2Stream<S> {
    framed: Framed<S, FuturesRa2Codec>,
    read_buf: Option<Vec<u8>>,
}

impl<S> FuturesRa2Stream<S>
where
    S: AsyncRead + AsyncWrite,
{
    pub fn new(stream: S, codec: Ra2Codec) -> Self {
        Self {
            framed: Framed::new(stream, FuturesRa2Codec::new(codec)),
            read_buf: None,
        }
    }
}

impl<S> AsyncRead for FuturesRa2Stream<S>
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
        dst.copy_from_slice(&message[..bytes_to_copy]);

        if message.len() > bytes_to_copy {
            message.drain(..bytes_to_copy);
            self.read_buf = Some(message);
        }

        Poll::Ready(Ok(bytes_to_copy))
    }
}

impl<S> AsyncWrite for FuturesRa2Stream<S>
where
    S: AsyncWrite + Unpin,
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
