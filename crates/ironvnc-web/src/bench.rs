//! WASM streaming render benchmark (feature `bench`).
//!
//! Replays a recorded `.vnc` capture through the REAL IronVNC web render pipeline in a headless
//! browser and reports the per-stage cost (the bottleneck) plus an FPS distribution:
//!
//! ```text
//! read_frame            -> framing + copy of the captured bytes
//!   process_frame        -> DECODE (RAW / ZLIB decompress, apply to framebuffer)
//!     canvas.draw:
//!         present           -> full-width: direct slice of the RGBA8 buffer; sub-width: row
//!                              pack into the scratch buffer, then `ImageData` + `put_image_data`
//! ```
//!
//! The capture is streamed from a JS `ReadableStream` chunk-by-chunk, so a multi-GB capture replays
//! past the wasm32 4 GB address-space cap. `performance.now()` is coarsened to 100 µs (or 5 µs when
//! the page is `crossOriginIsolated`); Chrome dithers the rounding, so summing per-call deltas across
//! the whole replay is statistically unbiased.

use core::future::Future as _;
use core::num::NonZeroU32;
use core::pin::Pin;
use core::task::{Context, Poll};
use std::io;

use anyhow::{Context as _, bail};
use futures_util::io::{AsyncRead, AsyncWrite};
use ironvnc::connector::{ClientConnector, GenericAuthIdentity};
use ironvnc::core::{Secret, WriteBuf};
use ironvnc::graphics::PixelLayout;
use ironvnc::session::{MustPoll, Session};
use ironvnc_async::connector::{ConnectionResult, ConnectionState};
use ironvnc_cfg::{
    IronClientInitCreator, IronSecurityResultDecoderProvider, IronSecuritySelector, IronServerInitDecoderProvider,
};
use ironvnc_futures::LocalFuturesFramed;
use rand::SeedableRng as _;
use rand::rngs::{ChaCha20Rng, SysRng};
use serde::Serialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{HtmlCanvasElement, Performance};

use crate::canvas::Canvas;
use crate::cursor::JsSetCursorStyleCallback;
use crate::session::{SessionFlow, poll_session_events};

/// JS `ReadableStream`-backed transport: pulls capture bytes from a `ReadableStreamDefaultReader`
/// on demand (`reader.read()` awaited inside `poll_read`) so a multi-GB capture is streamed
/// chunk-by-chunk rather than buffered whole — wasm32 caps the address space at 4 GB, and a
/// `Uint8Array` can't exceed ~4 GB either. Writes are discarded (there is no server on replay).
struct StreamReader {
    reader: web_sys::ReadableStreamDefaultReader,
    pending: Option<JsFuture>,
    chunk: Vec<u8>,
    chunk_pos: usize,
    done: bool,
    consumed: usize,
}

impl StreamReader {
    fn new(reader: web_sys::ReadableStreamDefaultReader) -> Self {
        Self {
            reader,
            pending: None,
            chunk: Vec::new(),
            chunk_pos: 0,
            done: false,
            consumed: 0,
        }
    }

    fn at_eof(&self) -> bool {
        self.done && self.chunk_pos >= self.chunk.len()
    }

    fn bytes_consumed(&self) -> usize {
        self.consumed
    }
}

impl AsyncRead for StreamReader {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut [u8]) -> Poll<io::Result<usize>> {
        let this = &mut *self;
        loop {
            // Serve from the current chunk first.
            if this.chunk_pos < this.chunk.len() {
                let remaining = &this.chunk[this.chunk_pos..];
                let n = remaining.len().min(buf.len());
                buf[..n].copy_from_slice(&remaining[..n]);
                this.chunk_pos += n;
                this.consumed += n;
                return Poll::Ready(Ok(n));
            }
            if this.done {
                return Poll::Ready(Ok(0));
            }
            // Pull the next chunk from the JS reader, awaiting its promise via the cx waker.
            if this.pending.is_none() {
                this.pending = Some(JsFuture::from(this.reader.read()));
            }
            let fut = this.pending.as_mut().expect("pending set above");
            match Pin::new(fut).poll(cx) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Ok(result)) => {
                    this.pending = None;
                    let done = js_sys::Reflect::get(&result, &JsValue::from_str("done"))
                        .ok()
                        .and_then(|value| value.as_bool())
                        .unwrap_or(true);
                    if done {
                        this.done = true;
                        return Poll::Ready(Ok(0));
                    }
                    let value = js_sys::Reflect::get(&result, &JsValue::from_str("value"))
                        .map_err(|_| io::Error::other("ReadableStream chunk has no value"))?;
                    this.chunk = js_sys::Uint8Array::new(&value).to_vec();
                    this.chunk_pos = 0;
                    // Loop to serve the freshly fetched chunk.
                }
                Poll::Ready(Err(err)) => {
                    this.pending = None;
                    return Poll::Ready(Err(io::Error::other(format!("ReadableStream read failed: {err:?}"))));
                }
            }
        }
    }
}

impl AsyncWrite for StreamReader {
    fn poll_write(self: Pin<&mut Self>, _cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_close(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

/// Per-stage accumulators (milliseconds) plus counts for one replay pass.
#[derive(Default)]
struct Accum {
    read_ms: f64,
    decode_ms: f64,
    extract_ms: f64,
    convert_ms: f64,
    present_ms: f64,

    frames: u64,
    rects: u64,
    pixels: u64,
    frame_bytes: u64,
    read_bytes: u64,
    resizes: u64,
}

/// Connect + build the core session over a fresh replay of `capture`. Returns the framed transport,
/// the session, the build-time `MustPoll` (whose events the caller must drain), and the initial
/// framebuffer dims from `ServerInit`.
struct ReplaySetup<S> {
    framed: LocalFuturesFramed<S>,
    session: Session,
    must_poll: MustPoll,
    fb_width: usize,
    fb_height: usize,
}

async fn setup_replay<S>(transport: S, username: &str, password: &str) -> anyhow::Result<ReplaySetup<S>>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let rng = ChaCha20Rng::try_from_rng(&mut SysRng).expect("failed to build ChaCha20Rng");
    let username = if username.is_empty() {
        None
    } else {
        Some(username.to_owned())
    };
    let auth_identity = GenericAuthIdentity::new(username, Some(Secret::new(password.to_owned())), Some(Box::new(rng)));

    let mut framed = LocalFuturesFramed::new(transport);
    let mut connector = ClientConnector::new(
        auth_identity,
        Box::new(IronSecuritySelector),
        Box::new(IronClientInitCreator),
        Box::new(IronServerInitDecoderProvider),
        Box::new(IronSecurityResultDecoderProvider),
    );

    let connection_state = ironvnc_async::connector::connect(&mut framed, &mut connector)
        .await
        .context("VNC connection sequence failed")?;

    let connection_result = match connection_state {
        ConnectionState::Connected(result) => result,
        ConnectionState::TransportUpgrade(_) => {
            bail!("capture triggers a transport upgrade (encrypted); not replayable for the bench");
        }
    };

    let ConnectionResult {
        version,
        security,
        server_init,
        authenticated_data,
    } = connection_result;
    let fb_width = usize::from(server_init.framebuffer_width());
    let fb_height = usize::from(server_init.framebuffer_height());

    // Reuse the production session assembly (encoding set + presets, incl. ARD/MVS for Apple
    // captures) so the bench cannot drift from ironvnc-web/session.rs. A replay discards
    // client->server writes, so the encoding filter is moot — advertise everything.
    let (session, must_poll) = crate::session::apply_web_session_presets(
        Session::builder(server_init, PixelLayout::Rgba),
        version,
        security,
        authenticated_data,
        |_| true,
    )
    .context("session preset assembly failed")?
    .build()
    .context("session initialization failed")?;

    Ok(ReplaySetup {
        framed,
        session,
        must_poll,
        fb_width,
        fb_height,
    })
}

/// Reads the next complete frame from `framed`, retrying on `Ok(None)` (need-more-bytes), and
/// returning `Ok(None)` only at a genuine end-of-replay. Mirrors the FFI ReplayBench `Pump`.
macro_rules! read_one_frame {
    ($framed:expr, $session:expr, $ready:expr) => {{
        loop {
            match $framed.read_frame(|src| $session.find_frame_length(src, &$ready)).await {
                Ok(Some(frame)) => break Some(frame),
                Ok(None) => {
                    if $framed.get_inner().0.at_eof() {
                        // EOF with a non-empty peek buffer means a partial trailing frame.
                        // Discard it instead of retrying forever on malformed/truncated captures.
                        break None;
                    }
                    continue;
                }
                Err(err) if err.kind() == io::ErrorKind::UnexpectedEof && $framed.get_inner().0.at_eof() => {
                    break None;
                }
                Err(err) => return Err(err).context("read frame"),
            }
        }
    }};
}

/// `true` if the page is cross-origin isolated (→ 5 µs `performance.now()` resolution instead of 100 µs).
fn cross_origin_isolated() -> bool {
    js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("crossOriginIsolated"))
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

/// Lossy `u64 -> f64` for metric formatting.
#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "benchmark metric formatting"
)]
fn f64_of(x: u64) -> f64 {
    x as f64
}

/// Frames-per-second from a per-frame millisecond figure.
fn fps_of(ms: f64) -> f64 {
    if ms > 0.0 { 1000.0 / ms } else { 0.0 }
}

/// Per-frame render-time distribution (the "fps matrix").
struct Fps {
    sustained_render_fps: f64,
    mean_frame_ms: f64,
    p50_ms: f64,
    p90_ms: f64,
    p99_ms: f64,
    max_ms: f64,
    /// Frame counts bucketed by instantaneous render fps (1000 / frame_ms).
    hist: [u64; 7],
}

#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "benchmark metric formatting"
)]
fn percentile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Computes sustained render fps + per-frame percentiles + an fps histogram. Sorts `frame_ms`.
fn fps_stats(acc: &Accum, frame_ms: &mut [f64]) -> Fps {
    let render_total = acc.decode_ms + acc.extract_ms + acc.convert_ms + acc.present_ms;
    let sustained = if render_total > 0.0 {
        f64_of(acc.frames) / render_total * 1000.0
    } else {
        0.0
    };
    let mean = if frame_ms.is_empty() {
        0.0
    } else {
        frame_ms.iter().sum::<f64>() / f64_of(u64::try_from(frame_ms.len()).unwrap_or(u64::MAX))
    };

    frame_ms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));

    let mut hist = [0u64; 7];
    for &ms in frame_ms.iter() {
        let fps = if ms > 0.0 { 1000.0 / ms } else { f64::INFINITY };
        let bin = if fps < 30.0 {
            0
        } else if fps < 60.0 {
            1
        } else if fps < 120.0 {
            2
        } else if fps < 240.0 {
            3
        } else if fps < 480.0 {
            4
        } else if fps < 1000.0 {
            5
        } else {
            6
        };
        hist[bin] += 1;
    }

    Fps {
        sustained_render_fps: sustained,
        mean_frame_ms: mean,
        p50_ms: percentile(frame_ms, 0.5),
        p90_ms: percentile(frame_ms, 0.9),
        p99_ms: percentile(frame_ms, 0.99),
        max_ms: frame_ms.last().copied().unwrap_or(0.0),
        hist,
    }
}

/// One streaming replay pass through the production render path (`poll_session_events` →
/// `Canvas::draw`), collecting per-frame render times (decode + present per frame, excluding the
/// I/O wait between frames). Stage timings and rect/pixel/resize counts are collected by the
/// production path itself (`RenderStats`, feature `bench`); this driver only times read/decode and
/// aggregates.
/// Returns `(accumulators, per-frame ms, final width, final height, replay ms, final crc32)`.
async fn run_stream_pass(
    canvas_el: &HtmlCanvasElement,
    reader: StreamReader,
    username: &str,
    password: &str,
    perf: &Performance,
    max_frames: u64,
) -> anyhow::Result<(Accum, Vec<f64>, usize, usize, f64, u32)> {
    let ReplaySetup {
        mut framed,
        mut session,
        must_poll,
        fb_width,
        fb_height,
    } = setup_replay(reader, username, password).await?;

    let mut canvas = Canvas::new(
        canvas_el.clone(),
        NonZeroU32::new(u32::try_from(fb_width).context("fb width overflow")?).context("zero fb width")?,
        NonZeroU32::new(u32::try_from(fb_height).context("fb height overflow")?).context("zero fb height")?,
    )?;

    // No-op cursor callback: the replay has no UI consumer, but the events still flow through the
    // production drain so the timed path is exactly the shipped one.
    let cursor_callback = JsSetCursorStyleCallback {
        set_cursor_style_callback: js_sys::Function::new_no_args(""),
        set_cursor_style_callback_context: JsValue::NULL,
    };

    let mut out = WriteBuf::new();
    let mut acc = Accum::default();
    let mut frame_ms: Vec<f64> = Vec::new();

    let mut ready_to_process = match poll_session_events(
        &mut session,
        &mut canvas,
        None,
        &cursor_callback,
        None,
        None,
        &mut out,
        must_poll,
    )
    .context("handle session events")?
    {
        SessionFlow::Continue(token) => token,
        SessionFlow::Terminate => {
            let crc = crc32fast::hash(&session.ctx().framebuffer.to_rgb_bytes());
            return Ok((acc, frame_ms, fb_width, fb_height, 0.0, crc));
        }
    };

    let t_replay0 = perf.now();
    loop {
        if acc.frames >= max_frames {
            break;
        }

        out.clear();

        let t_read0 = perf.now();
        let frame_opt = read_one_frame!(framed, session, ready_to_process);
        acc.read_ms += perf.now() - t_read0;

        let Some(frame) = frame_opt else { break };
        acc.frames += 1;
        acc.frame_bytes += u64::try_from(frame.len()).unwrap_or(u64::MAX);

        let rects_before = canvas.stats.rects;
        let t_frame0 = perf.now();
        let must_poll = session
            .process_frame(&frame, &mut out, ready_to_process)
            .context("process frame")?;
        acc.decode_ms += perf.now() - t_frame0;

        let flow = poll_session_events(
            &mut session,
            &mut canvas,
            None,
            &cursor_callback,
            None,
            None,
            &mut out,
            must_poll,
        )
        .context("handle session events")?;
        // Per-frame render time = decode + extract + convert + present for this frame (no I/O).
        let frame_total = perf.now() - t_frame0;
        if canvas.stats.rects > rects_before {
            frame_ms.push(frame_total);
        }

        match flow {
            SessionFlow::Continue(token) => ready_to_process = token,
            SessionFlow::Terminate => break,
        }
    }

    let replay_ms = perf.now() - t_replay0;
    acc.read_bytes = u64::try_from(framed.get_inner().0.bytes_consumed()).unwrap_or(u64::MAX);

    // Fold the production-path stats into the accumulators.
    let stats = canvas.stats;
    acc.extract_ms = stats.extract_ms;
    acc.convert_ms = stats.convert_ms;
    acc.present_ms = stats.present_ms;
    acc.rects = stats.rects;
    acc.pixels = stats.pixels;
    acc.resizes = stats.resizes;

    let framebuffer = &session.ctx().framebuffer;
    let (final_width, final_height) = (framebuffer.width(), framebuffer.height());
    let crc = crc32fast::hash(&framebuffer.to_rgb_bytes());

    Ok((acc, frame_ms, final_width, final_height, replay_ms, crc))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BenchResult {
    schema_version: u32,
    mode: &'static str,
    environment: EnvironmentResult,
    framebuffer: FramebufferResult,
    capture: CaptureResult,
    correctness: CorrectnessResult,
    replay_ms: f64,
    render_ms: f64,
    io_read_ms: f64,
    counts: CountsResult,
    stages: StagesResult,
    fps: FpsResult,
    fps_histogram: FpsHistogramResult,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EnvironmentResult {
    cross_origin_isolated: bool,
    timer_resolution_us: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FramebufferResult {
    final_width: usize,
    final_height: usize,
    resizes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CaptureResult {
    bytes_consumed: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CorrectnessResult {
    canonical_checksum: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CountsResult {
    frames: u64,
    rects: u64,
    pixels: u64,
    frame_bytes: u64,
}

#[derive(Serialize)]
struct StagesResult {
    read: f64,
    decode: f64,
    extract: f64,
    convert: f64,
    present: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FpsResult {
    sustained_render: f64,
    mean_frame_ms: f64,
    p50_ms: f64,
    p90_ms: f64,
    p99_ms: f64,
    max_ms: f64,
    typical_fps: f64,
    p90_fps: f64,
    #[serde(rename = "worstFps_p99")]
    worst_fps_p99: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FpsHistogramResult {
    lt30: u64,
    #[serde(rename = "30to60")]
    fps_30_to_60: u64,
    #[serde(rename = "60to120")]
    fps_60_to_120: u64,
    #[serde(rename = "120to240")]
    fps_120_to_240: u64,
    #[serde(rename = "240to480")]
    fps_240_to_480: u64,
    #[serde(rename = "480to1000")]
    fps_480_to_1000: u64,
    gte1000: u64,
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn round4(value: f64) -> f64 {
    (value * 10000.0).round() / 10000.0
}

/// Streams a (possibly multi-GB) capture from a JS `ReadableStreamDefaultReader` through the
/// production render path in a single pass and returns a JS per-stage + FPS breakdown object.
/// `max_frames` = 0 means unlimited. Exported to JS as a Promise.
#[expect(unreachable_pub, reason = "exported to JS via wasm-bindgen")]
#[wasm_bindgen]
pub async fn run_web_bench_stream(
    canvas: HtmlCanvasElement,
    reader: web_sys::ReadableStreamDefaultReader,
    username: String,
    password: String,
    max_frames: u32,
) -> Result<JsValue, JsValue> {
    run_stream(&canvas, reader, &username, &password, max_frames)
        .await
        .and_then(|result| serde_wasm_bindgen::to_value(&result).context("serialize bench result"))
        .map_err(|err| JsValue::from_str(&format!("{err:#}")))
}

async fn run_stream(
    canvas: &HtmlCanvasElement,
    reader: web_sys::ReadableStreamDefaultReader,
    username: &str,
    password: &str,
    max_frames_arg: u32,
) -> anyhow::Result<BenchResult> {
    let perf = web_sys::window()
        .context("no window")?
        .performance()
        .context("no performance")?;
    let coi = cross_origin_isolated();
    let max_frames = if max_frames_arg == 0 {
        u64::MAX
    } else {
        u64::from(max_frames_arg)
    };

    let (acc, mut frame_ms, final_w, final_h, replay_ms, final_crc) =
        run_stream_pass(canvas, StreamReader::new(reader), username, password, &perf, max_frames).await?;
    let fps = fps_stats(&acc, &mut frame_ms);
    let render_ms = acc.decode_ms + acc.extract_ms + acc.convert_ms + acc.present_ms;

    Ok(BenchResult {
        schema_version: 7,
        mode: "stream",
        environment: EnvironmentResult {
            cross_origin_isolated: coi,
            timer_resolution_us: if coi { 5 } else { 100 },
        },
        framebuffer: FramebufferResult {
            final_width: final_w,
            final_height: final_h,
            resizes: acc.resizes,
        },
        capture: CaptureResult {
            bytes_consumed: acc.read_bytes,
        },
        correctness: CorrectnessResult {
            canonical_checksum: format!("{final_crc:08x}"),
        },
        replay_ms: round1(replay_ms),
        render_ms: round1(render_ms),
        io_read_ms: round1(acc.read_ms),
        counts: CountsResult {
            frames: acc.frames,
            rects: acc.rects,
            pixels: acc.pixels,
            frame_bytes: acc.frame_bytes,
        },
        stages: StagesResult {
            read: round1(acc.read_ms),
            decode: round1(acc.decode_ms),
            extract: round1(acc.extract_ms),
            convert: round1(acc.convert_ms),
            present: round1(acc.present_ms),
        },
        fps: FpsResult {
            sustained_render: round1(fps.sustained_render_fps),
            mean_frame_ms: round4(fps.mean_frame_ms),
            p50_ms: round4(fps.p50_ms),
            p90_ms: round4(fps.p90_ms),
            p99_ms: round4(fps.p99_ms),
            max_ms: round4(fps.max_ms),
            typical_fps: fps_of(fps.p50_ms).round(),
            p90_fps: fps_of(fps.p90_ms).round(),
            worst_fps_p99: fps_of(fps.p99_ms).round(),
        },
        fps_histogram: FpsHistogramResult {
            lt30: fps.hist[0],
            fps_30_to_60: fps.hist[1],
            fps_60_to_120: fps.hist[2],
            fps_120_to_240: fps.hist[3],
            fps_240_to_480: fps.hist[4],
            fps_480_to_1000: fps.hist[5],
            gte1000: fps.hist[6],
        },
    })
}
