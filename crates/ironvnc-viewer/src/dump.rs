use core::pin::{Pin, pin};
use core::task::{Context, Poll};
use core::time::Duration;
use std::fs::File;
use std::io::{Error, Write as _};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver as StdReceiver, RecvTimeoutError};
use std::thread::JoinHandle;

use anyhow::Context as _;
use memmap2::Mmap;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::mpsc;
use tokio::sync::mpsc::Sender;
use tracing::{error, info, warn};

/// Bounded capacity (in messages) of the capture channel. The disk writer normally keeps up easily
/// — VNC traffic is only a few MB/s — so this is reached only if the sink is pathologically slow or
/// wedged, in which case the producer fails loud rather than growing memory without bound.
const RECORD_QUEUE_CAPACITY: usize = 2048;

/// Upper bound on how long `Drop` waits for the writer thread to flush and finish. Prevents a
/// writer wedged on a hung sink (e.g. a stale network mount) from hanging process exit forever.
const WRITER_JOIN_TIMEOUT: Duration = Duration::from_secs(5);

/// Message to the recording writer thread.
enum WriterMsg {
    /// A block of captured bytes to write (or buffer in memory until the file is opened).
    Data(Vec<u8>),
    /// Open the output file at this path, flushing any bytes buffered so far into it. Sent once for
    /// a deferred recording (see [`RecordTraffic::new_deferred`]).
    Open(PathBuf),
    /// Stop the writer loop (then flush + finish). Sent by `RecordTraffic`'s `Drop` so teardown does
    /// not depend on every sender being dropped — a deferred `OpenHandle` may still hold a clone.
    Close,
}

/// Handle to supply a deferred recording's output path once it is known (e.g. after the VNC
/// handshake, when the server name / framebuffer size are available). Until [`OpenHandle::open`] is
/// called, the captured bytes are buffered in memory by the writer thread.
pub(crate) struct OpenHandle {
    tx: Sender<WriterMsg>,
}

impl OpenHandle {
    /// Opens the deferred recording's file at `path`, flushing the buffered bytes into it. A no-op
    /// if the writer thread has already gone away (session torn down early).
    pub(crate) fn open(self, path: PathBuf) {
        if let Err(e) = self.tx.try_send(WriterMsg::Open(path)) {
            error!(error = %e, "Error opening deferred recording (writer gone or channel full)");
        }
    }
}

pub(crate) struct RecordTraffic<S> {
    // `Option` so `Drop` can close the channel (drop the sender) *before* joining the writer thread,
    // which is what lets the thread's `blocking_recv` loop terminate.
    record_data_send_channel: Option<Sender<WriterMsg>>,
    // Owned so teardown can join it: without the join, process exit can race the background writer
    // and truncate the capture mid-write.
    writer_thread: Option<JoinHandle<()>>,
    // Signalled by the writer thread right before it returns, so `Drop` can wait with a timeout
    // instead of an unbounded `join` that could hang on a wedged sink.
    writer_done: StdReceiver<()>,
    stream: S,
}

impl<S> RecordTraffic<S> {
    /// Records to `output_path`, opened immediately.
    pub(crate) fn new(output_path: PathBuf, stream: S) -> anyhow::Result<Self> {
        let output_file = File::create(output_path.as_path())?;
        Ok(Self::spawn(stream, Some(output_file), Some(output_path)))
    }

    /// Records to a file opened later via the returned [`OpenHandle`]; captured bytes are buffered in
    /// memory until then. Used by `--record-dir`, where the descriptive filename can only be derived
    /// after the VNC handshake (server name / framebuffer size / pixel format).
    pub(crate) fn new_deferred(stream: S) -> (Self, OpenHandle) {
        let record = Self::spawn(stream, None, None);
        let tx = record
            .record_data_send_channel
            .as_ref()
            .expect("sender set by spawn")
            .clone();
        (record, OpenHandle { tx })
    }

    fn spawn(stream: S, file: Option<File>, path: Option<PathBuf>) -> Self {
        // Bounded channel: `poll_read` runs on the async runtime and cannot block to apply real
        // backpressure, so when the writer cannot keep up the producer fails loud (panics) rather
        // than growing memory without bound. The disk writer normally drains far faster than VNC
        // traffic arrives, so the bound is only ever hit if the sink is wedged. The timed join on
        // `Drop` bounds the writer's lifetime and flushes the tail.
        let (record_data_send_channel, record_data_recv_channel) = mpsc::channel::<WriterMsg>(RECORD_QUEUE_CAPACITY);
        let (writer_done_tx, writer_done) = std::sync::mpsc::channel::<()>();
        let writer_thread = std::thread::spawn(move || {
            run_writer(record_data_recv_channel, file, path, writer_done_tx);
        });

        Self {
            record_data_send_channel: Some(record_data_send_channel),
            writer_thread: Some(writer_thread),
            writer_done,
            stream,
        }
    }
}

/// Background writer loop: drains [`WriterMsg`]s, writing `Data` to `file` (or buffering it in
/// memory until an `Open` arrives when `file` is `None`), and flushes on exit.
#[expect(
    clippy::panic,
    reason = "dev/bench recorder: any I/O failure means the capture is unusable"
)]
fn run_writer(
    mut recv: mpsc::Receiver<WriterMsg>,
    mut file: Option<File>,
    mut path: Option<PathBuf>,
    writer_done_tx: std::sync::mpsc::Sender<()>,
) {
    // Signals completion on drop (normal return OR panic), so `Drop`'s `recv_timeout` unblocks as
    // soon as the writer is truly done rather than waiting the full timeout.
    let _done = writer_done_tx;
    let mut buffered: Vec<u8> = Vec::new();

    // This is a local dev/bench recorder: any I/O failure means the capture is unusable, so we
    // `expect`/`panic!` rather than limp on and silently produce a truncated file.
    while let Some(msg) = recv.blocking_recv() {
        match msg {
            WriterMsg::Close => break,
            WriterMsg::Open(new_path) => {
                let mut f = File::create(&new_path)
                    .unwrap_or_else(|e| panic!("create recording file {}: {e}", new_path.display()));
                if !buffered.is_empty() {
                    f.write_all(&buffered).expect("flush buffered recording data");
                    buffered = Vec::new();
                }
                file = Some(f);
                path = Some(new_path);
            }
            WriterMsg::Data(data) => match &mut file {
                Some(f) => f.write_all(&data).expect("write recording data to file"),
                // Deferred recording, before `Open`: buffer in memory.
                None => buffered.extend_from_slice(&data),
            },
        }
    }

    if let Some(mut f) = file {
        // Flush the OS buffers before the file handle goes away, so a graceful teardown leaves a
        // complete capture on disk.
        f.flush().expect("flush recording file");
    } else if !buffered.is_empty() {
        // Deferred recording that never received an `Open` (session ended before the handshake): the
        // buffered bytes have nowhere to go.
        warn!(
            buffered_bytes = buffered.len(),
            "Deferred recording was never opened; buffered capture bytes discarded"
        );
    }

    let dest = path.map_or_else(|| "(unopened)".to_owned(), |p| p.display().to_string());
    info!(file = %dest, "Session recording saved");
}

impl<S> Drop for RecordTraffic<S> {
    fn drop(&mut self) {
        // Tell the writer to stop, then drop our sender. We send an explicit `Close` rather than rely
        // on the channel closing: a deferred recording's `OpenHandle` may still hold a sender clone
        // (e.g. the handshake failed before `open` consumed it), in which case the channel would NOT
        // close and the writer's `blocking_recv` would never return `None` — making the join below
        // wait the full timeout. `Close` makes the writer's loop exit immediately either way.
        if let Some(sender) = self.record_data_send_channel.take() {
            let _ = sender.try_send(WriterMsg::Close);
        }

        let Some(handle) = self.writer_thread.take() else {
            return;
        };

        // Bounded wait: the writer signals `writer_done` on return. If it does not finish within the
        // timeout (e.g. blocked in `write_all`/`flush` on a hung sink), give up and detach the thread
        // rather than hanging process exit on an un-timeoutable `join`.
        match self.writer_done.recv_timeout(WRITER_JOIN_TIMEOUT) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                // Writer signalled completion (or the sender was dropped): the join is now instant.
                if handle.join().is_err() {
                    error!("Recording writer thread panicked; capture may be incomplete");
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                error!(
                    timeout_secs = WRITER_JOIN_TIMEOUT.as_secs(),
                    "Recording writer thread did not finish within the timeout (sink may be stalled); \
                     detaching, capture may be incomplete"
                );
                // Intentionally drop `handle` without joining so exit is not blocked.
            }
        }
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
                    if let Some(sender) = &this.record_data_send_channel {
                        // Hand the block to the writer thread. A full channel means the disk writer
                        // cannot keep up; a closed one means it has died. This is a local dev/bench
                        // recorder, so fail loud rather than balloon memory or silently drop capture
                        // bytes (which would corrupt the recording).
                        if let Err(e) = sender.try_send(WriterMsg::Data(block_to_record)) {
                            #[expect(clippy::panic, reason = "dev/bench recorder: fail loud on channel errors")]
                            {
                                panic!("recording capture channel send failed (writer stalled or gone): {e}");
                            }
                        }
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
            let error_kind = {
                #[expect(
                    clippy::std_instead_of_core,
                    reason = "`io` module as part of `core` is still in nightly
         (see https://github.com/rust-lang/rust/issues/154046), but clippy falsely complains about it"
                )]
                {
                    std::io::ErrorKind::UnexpectedEof
                }
            };
            return Poll::Ready(Err(Error::from(error_kind)));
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
