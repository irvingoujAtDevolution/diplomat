use core::pin::{Pin, pin};
use core::task::{Context, Poll};
use std::fs::File;
use std::io::{Error, Write as _};
use std::path::PathBuf;

use anyhow::Context as _;
use memmap2::Mmap;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::mpsc;
use tokio::sync::mpsc::Sender;
use tracing::{error, info};

const RECORD_CHANNEL_BUFFER_SIZE: usize = 1028;

pub(crate) struct RecordTraffic<S> {
    record_data_send_channel: Sender<Vec<u8>>,
    stream: S,
}

impl<S> RecordTraffic<S> {
    pub(crate) fn new(output_path: PathBuf, stream: S) -> anyhow::Result<Self> {
        let mut output_file = File::create(output_path.as_path())?;
        let (record_data_send_channel, mut record_data_recv_channel) =
            mpsc::channel::<Vec<u8>>(RECORD_CHANNEL_BUFFER_SIZE);
        std::thread::spawn(move || {
            let mut write_error = false;
            while let Some(data) = record_data_recv_channel.blocking_recv() {
                if let Err(e) = output_file.write_all(&data) {
                    error!("Error writing to the recording file: {}", e);
                    write_error = true;
                    break;
                }
            }

            if write_error {
                error!(
                    "Session recording may be incomplete due to a write error; file: {}",
                    output_path.display()
                );
            } else {
                info!("Session recording saved to {}", output_path.display());
            }
        });

        Ok(Self {
            record_data_send_channel,
            stream,
        })
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for RecordTraffic<S> {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<Result<usize, Error>> {
        let stream = pin!(&mut self.get_mut().stream);
        stream.poll_write(cx, buf)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), Error>> {
        let stream = pin!(&mut self.get_mut().stream);
        stream.poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<(), Error>> {
        let stream = pin!(&mut self.get_mut().stream);
        stream.poll_shutdown(cx)
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for RecordTraffic<S> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<Result<(), Error>> {
        let buf_filled_before = buf.filled().len();

        let this = self.get_mut();
        match pin!(&mut this.stream).poll_read(cx, buf) {
            Poll::Ready(Ok(())) => {
                let read = buf.filled().len() - buf_filled_before;
                if read != 0 {
                    // Write the read data to the output file.
                    let block_to_record = buf.filled()[buf_filled_before..][..read].to_vec();
                    if let Err(e) = this.record_data_send_channel.blocking_send(block_to_record) {
                        error!("Error sending recorded data: {}", e);
                    }
                }
                Poll::Ready(Ok(()))
            }
            other => other,
        }
    }
}

pub(crate) struct ReplayTraffic {
    // Note: we have to keep the file handle alive to keep the mmap valid.
    _file: File,
    // Using a memory-mapped file for session replay, as it gives the same read speed
    // between replay session runs, which is essential for benchmarking.
    // Plain file reads can result in different speeds between replay session runs.
    mmap: Mmap,
    position: usize,
}

impl ReplayTraffic {
    pub(crate) fn new(path: PathBuf) -> anyhow::Result<Self> {
        let file = File::open(path.as_path())?;
        file.lock().context("failed to lock file")?;

        // SAFETY: The file is locked by our process. It shouldn't be modified by other processes,
        // but it's possible. We prefer still to use a memory-mapped file, although it's possible
        // to have a UB with it, but:
        // * It's not production code
        // * No one in the system is expected to modify the file.
        let mmap = unsafe { Mmap::map(&file)? };
        // Advise OS that we will read the memory file sequentially,
        // so it can unload a memory page after we finish reading it.
        #[cfg(unix)]
        mmap.advise(memmap2::Advice::Sequential)
            .context("failed to advise mmap")?;

        Ok(Self {
            _file: file,
            mmap,
            position: 0,
        })
    }
}

impl AsyncRead for ReplayTraffic {
    fn poll_read(self: Pin<&mut Self>, _cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<Result<(), Error>> {
        let this = self.get_mut();
        let mmap_len = this.mmap.len().saturating_sub(this.position);
        let buf_remaining = buf.remaining();

        if mmap_len == 0 {
            return Poll::Ready(Err(Error::from(std::io::ErrorKind::UnexpectedEof)));
        }

        let to_read = core::cmp::min(mmap_len, buf_remaining);
        if to_read == 0 {
            return Poll::Ready(Ok(()));
        }

        buf.put_slice(&this.mmap[this.position..][..to_read]);

        this.position += to_read;

        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for ReplayTraffic {
    fn poll_write(self: Pin<&mut Self>, _cx: &mut Context<'_>, buf: &[u8]) -> Poll<Result<usize, Error>> {
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Result<(), Error>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), Error>> {
        Poll::Ready(Ok(()))
    }
}
