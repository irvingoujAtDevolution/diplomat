use std::cmp::Ordering;
use std::collections::HashMap;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::BytesMut;
use futures_util::ready;
use ironvnc_async::filter::StreamFilter;
use ironvnc_async::framed::{Framed, FramedRead, FramedWrite, StreamWrapper};
use ironvnc_core::WriteBuf;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};

pub type TokioFramed<S> = Framed<TokioStream<S>>;

pub struct TokioStream<S> {
    inner: S,
}

impl<S> FramedRead for TokioStream<S>
where
    S: Send + Sync + Unpin + AsyncRead,
{
    type ReadFut<'r>
        = Pin<Box<dyn std::future::Future<Output = io::Result<usize>> + Send + Sync + 'r>>
    where
        Self: 'r;

    fn read<'a>(&'a mut self, buf: &'a mut BytesMut) -> Self::ReadFut<'a> {
        Box::pin(async { self.inner.read_buf(buf).await })
    }
}

impl<S> FramedWrite for TokioStream<S>
where
    S: Send + Sync + Unpin + AsyncWrite,
{
    type WriteAllFut<'w>
        = Pin<Box<dyn std::future::Future<Output = io::Result<()>> + Send + Sync + 'w>>
    where
        Self: 'w;

    fn write_all<'a>(&'a mut self, buf: &'a [u8]) -> Self::WriteAllFut<'a> {
        Box::pin(async {
            self.inner.write_all(buf).await?;
            self.inner.flush().await?;

            Ok(())
        })
    }
}

impl<S> StreamWrapper for TokioStream<S> {
    type InnerStream = S;

    fn from_inner(stream: Self::InnerStream) -> Self {
        Self { inner: stream }
    }

    fn into_inner(self) -> Self::InnerStream {
        self.inner
    }

    fn get_inner(&self) -> &Self::InnerStream {
        &self.inner
    }

    fn get_inner_mut(&mut self) -> &mut Self::InnerStream {
        &mut self.inner
    }
}

pub type LocalTokioFramed<S> = Framed<LocalTokioStream<S>>;

pub struct LocalTokioStream<S> {
    inner: S,
}

impl<S> StreamWrapper for LocalTokioStream<S> {
    type InnerStream = S;

    fn from_inner(stream: Self::InnerStream) -> Self {
        Self { inner: stream }
    }

    fn into_inner(self) -> Self::InnerStream {
        self.inner
    }

    fn get_inner(&self) -> &Self::InnerStream {
        &self.inner
    }

    fn get_inner_mut(&mut self) -> &mut Self::InnerStream {
        &mut self.inner
    }
}

impl<S> FramedRead for LocalTokioStream<S>
where
    S: Unpin + AsyncRead,
{
    type ReadFut<'read>
        = Pin<Box<dyn std::future::Future<Output = io::Result<usize>> + 'read>>
    where
        Self: 'read;

    fn read<'a>(&'a mut self, buf: &'a mut BytesMut) -> Self::ReadFut<'a> {
        use tokio::io::AsyncReadExt as _;

        Box::pin(async { self.inner.read_buf(buf).await })
    }
}

impl<S> FramedWrite for LocalTokioStream<S>
where
    S: Unpin + AsyncWrite,
{
    type WriteAllFut<'write>
        = Pin<Box<dyn std::future::Future<Output = io::Result<()>> + 'write>>
    where
        Self: 'write;

    fn write_all<'a>(&'a mut self, buf: &'a [u8]) -> Self::WriteAllFut<'a> {
        use tokio::io::AsyncWriteExt as _;

        Box::pin(async {
            self.inner.write_all(buf).await?;
            self.inner.flush().await?;

            Ok(())
        })
    }
}

/// The [`FilteredStream`]'s `Option` type which represents possible outcomes of the `FindFrameLength` function.
///
/// The possible values are:
/// * Some(usize) - one of the filters is interested in the packet and was able to find the length of the PDU.
/// * None - one of the filters is interested in packet, but was unable to find the of the length of the PDU.
/// * NotInterested - filters are not interested in the packet
#[derive(Debug, PartialEq)]
enum FindFrameLengthOutcome {
    /// One of the filters is interested in packet and was able to find the length of the PDU.
    Length(usize),
    /// One of the filters is interested in packet, but was unable to find the of the PDU.
    NotEnoughBytes,
    /// Filters are not interested in the packet.
    NotInterested,
}

impl FindFrameLengthOutcome {
    pub(crate) fn from_option(op: Option<usize>) -> Self {
        match op {
            Some(size) => Self::Length(size),
            None => Self::NotEnoughBytes,
        }
    }
}

/// The stream wrapper which filters packets by applying many [`StreamFilter`]s.
pub struct FilteredStream<S> {
    inner: S,
    bytes: Vec<u8>,
    leftover: usize,
    filters: HashMap<u8, Box<dyn StreamFilter>>,
}

impl<S> StreamWrapper for FilteredStream<S> {
    type InnerStream = S;

    fn from_inner(stream: Self::InnerStream) -> Self {
        FilteredStream::new(stream)
    }

    fn into_inner(self) -> Self::InnerStream {
        self.inner
    }

    fn get_inner(&self) -> &Self::InnerStream {
        &self.inner
    }

    fn get_inner_mut(&mut self) -> &mut Self::InnerStream {
        &mut self.inner
    }
}

impl<S> FilteredStream<S> {
    pub fn new(inner: S) -> Self {
        Self {
            inner,
            bytes: vec![0u8; 512],
            leftover: 0,
            filters: HashMap::new(),
        }
    }

    /// Registers a [`StreamFilter`] with overriding if the same one was already registered.
    pub fn insert_filter(&mut self, filter: Box<dyn StreamFilter>) -> Option<Box<dyn StreamFilter>> {
        self.filters.insert(filter.interest(), filter)
    }

    /// Process the data through the registered filters.
    pub fn filter(&mut self, src: &[u8], out: &mut WriteBuf) -> io::Result<()> {
        let Some(filter) = self.filters.get_mut(&src[0]) else {
            return Ok(());
        };

        filter.filter(src, out)?;

        Ok(())
    }

    /// Tries to find the length of a possible wanted PDU.
    fn find_frame_length(&self, bytes: &[u8]) -> io::Result<FindFrameLengthOutcome> {
        let Some(filter) = self.filters.get(&bytes[0]) else {
            return Ok(FindFrameLengthOutcome::NotInterested);
        };

        Ok(FindFrameLengthOutcome::from_option(filter.find_length(bytes)?))
    }

    /// Returns the inner [`HashMap`] with registered [`StreamFilter`]s.
    pub fn filters_mut(&mut self) -> &mut HashMap<u8, Box<dyn StreamFilter>> {
        &mut self.filters
    }
}

impl<S: AsyncWrite + AsyncRead + Unpin> FilteredStream<S> {
    fn read_inner(
        &mut self,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
        bytes: &mut Vec<u8>,
        out: &mut WriteBuf,
    ) -> Poll<io::Result<()>> {
        loop {
            let mut filled_len = if self.leftover != 0 {
                self.leftover
            } else {
                let mut read_buf = ReadBuf::new(bytes);
                ready!(Pin::new(&mut self.inner).poll_read(cx, &mut read_buf))?;
                if read_buf.filled().is_empty() {
                    return Poll::Ready(Err(io::Error::new(io::ErrorKind::UnexpectedEof, "not enough bytes")));
                } else {
                    read_buf.filled().len()
                }
            };

            match self.find_frame_length(&bytes[..filled_len])? {
                FindFrameLengthOutcome::Length(size) => {
                    match size.cmp(&filled_len) {
                        Ordering::Less => {
                            self.filter(&bytes[..size], out)?;
                            bytes.copy_within(size.., 0);
                            self.leftover = filled_len - size;
                        }
                        Ordering::Equal => {
                            self.filter(&bytes[..filled_len], out)?;
                            self.leftover = 0;
                        }
                        Ordering::Greater => {
                            // If we have less bytes than it was found by the `find_frame_length`,
                            // we try to read again from inner stream.
                            let remaining_size = size - filled_len;

                            if size > bytes.len() {
                                bytes.resize(size, 0);
                            }

                            {
                                let mut remaining_read_buf = ReadBuf::new(&mut bytes[filled_len..]);

                                ready!(Pin::new(&mut self.inner).poll_read(cx, &mut remaining_read_buf))?;

                                if remaining_read_buf.filled().len() != remaining_size {
                                    self.leftover = filled_len + remaining_read_buf.filled().len();

                                    continue;
                                }
                            }

                            self.filter(bytes.as_slice(), out)?;
                            self.leftover = 0;
                        }
                    }

                    if !out.filled().is_empty() {
                        // Some of the filters handled the packet and wrote an answer to the server.
                        ready!(Pin::new(&mut self.inner).poll_write(cx, out.filled()))?;
                        ready!(Pin::new(&mut self.inner).poll_flush(cx))?;
                    }
                }
                FindFrameLengthOutcome::NotEnoughBytes => {
                    // If we can't find the length, but the byte is in our interest,
                    // we try to read once again.
                    if bytes.len() == filled_len {
                        bytes.resize(bytes.len() * 2, 0);
                    }

                    filled_len += {
                        let mut remaining_read_buf = ReadBuf::new(&mut bytes[filled_len..]);

                        ready!(Pin::new(&mut self.inner).poll_read(cx, &mut remaining_read_buf))?;

                        if !remaining_read_buf.filled().is_empty() {
                            remaining_read_buf.filled().len()
                        } else {
                            return Poll::Ready(Err(io::Error::new(io::ErrorKind::UnexpectedEof, "not enough bytes")));
                        }
                    };
                    self.leftover = filled_len;
                }
                FindFrameLengthOutcome::NotInterested => {
                    // Byte is not in interest of filters, data is passed to te caller.
                    // If there is more than one packet - only one is passed and other checked again with the filters.
                    let amount = core::cmp::min(buf.remaining(), filled_len);
                    buf.put_slice(&bytes[..amount]);
                    bytes.copy_within(amount.., 0);
                    self.leftover = filled_len - amount;

                    return Poll::Ready(Ok(()));
                }
            }
        }
    }
}

impl<S: AsyncWrite + AsyncRead + Unpin> AsyncRead for FilteredStream<S> {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let mut bytes = core::mem::take(&mut self.bytes);
        let mut out = WriteBuf::new();

        let res = self.read_inner(cx, buf, &mut bytes, &mut out);
        self.bytes = bytes;
        res
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for FilteredStream<S> {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}
