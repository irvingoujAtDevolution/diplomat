use core::pin::Pin;
use core::task::{Context, Poll};

use bytes::{BufMut as _, BytesMut};
use ironvnc_core::{Encode, GetHint};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

#[derive(Default)]
pub struct MockStream {
    idx: usize,
    msg_queue: Vec<BytesMut>,
    written: BytesMut,
}

impl MockStream {
    pub fn new() -> Self {
        Self {
            idx: 0,
            msg_queue: Vec::new(),
            written: BytesMut::new(),
        }
    }

    /// # Panics
    ///
    /// Panics if `message` encode fails.
    #[must_use]
    pub fn with<M: Encode + GetHint>(mut self, message: M) -> Self {
        let mut dst = BytesMut::new();
        ironvnc_core::encode_frame(&message, &mut dst).unwrap_or_else(|_| panic!("{:?}", message.hint().as_str()));
        self.msg_queue.push(dst);
        self
    }

    /// Queues raw bytes with no encoding (e.g. a bare status word that has no PDU type).
    #[must_use]
    pub fn with_bytes(mut self, bytes: &[u8]) -> Self {
        let mut dst = BytesMut::new();
        dst.put_slice(bytes);
        self.msg_queue.push(dst);
        self
    }

    /// # Panics
    ///
    /// Panics if `message` encode fails.
    #[must_use]
    pub fn with_split<M: Encode + GetHint>(mut self, message: M, parts: usize) -> Self {
        let mut dst = BytesMut::new();
        ironvnc_core::encode_frame(&message, &mut dst).unwrap_or_else(|_| panic!("{:?}", message.hint().as_str()));

        let part_size = dst.len() / parts;
        let remaining_part = dst.len() % parts;

        for i in 0..parts {
            let size = if i == parts - 1 {
                part_size + remaining_part
            } else {
                part_size
            };
            self.msg_queue.push(dst.split_to(size));
        }

        self
    }

    /// # Panics
    ///
    /// Panics if `message` encode fails.
    #[must_use]
    pub fn concat_to_last<M: Encode + GetHint>(mut self, message: M) -> Self {
        let mut dst = BytesMut::new();
        ironvnc_core::encode_frame(&message, &mut dst).unwrap_or_else(|_| panic!("{:?}", message.hint().as_str()));
        if let Some(bytes) = self.msg_queue.last_mut() {
            bytes.put_slice(&dst);
        } else {
            self.msg_queue.push(dst);
        }

        self
    }

    pub fn written(&self) -> &[u8] {
        &self.written
    }
}

impl AsyncRead for MockStream {
    fn poll_read(mut self: Pin<&mut Self>, _cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        let idx = self.idx;

        if let Some(message) = self.msg_queue.get_mut(idx) {
            assert!(!message.is_empty());

            let amount = core::cmp::min(buf.remaining(), message.len());
            let to_copy = message.split_to(amount);
            buf.put_slice(&to_copy);

            if message.is_empty() {
                self.idx += 1;
            }
        }

        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for MockStream {
    fn poll_write(mut self: Pin<&mut Self>, _: &mut Context<'_>, buf: &[u8]) -> Poll<Result<usize, std::io::Error>> {
        self.written.put_slice(buf);
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), std::io::Error>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), std::io::Error>> {
        Poll::Ready(Ok(()))
    }
}
