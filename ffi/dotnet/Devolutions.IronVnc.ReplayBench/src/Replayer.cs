using System;
using System.Diagnostics;
using System.IO;
using System.IO.Hashing;
using System.IO.MemoryMappedFiles;

namespace Devolutions.IronVnc.ReplayBench;

/// <summary>
/// Drives ONE full replay of a recorded capture through a FRESH <see cref="Session"/> and returns
/// the final-framebuffer canonical CRC32 plus dims. Mirrors the Example's Connect -> Ignite -> pump
/// flow, but single-threaded/synchronous over a <see cref="ReplayStream"/>: the client's writes are
/// discarded, EOF on the stream signals the end of the replay.
/// </summary>
public static class Replayer
{
    public readonly struct Result
    {
        public Result(string crc32, uint width, uint height, long frames, long rects)
        {
            Crc32 = crc32;
            Width = width;
            Height = height;
            Frames = frames;
            Rects = rects;
        }

        public string Crc32 { get; }
        public uint Width { get; }
        public uint Height { get; }

        /// <summary>Number of FramebufferUpdate messages that produced at least one updated region
        /// (i.e. true "frames" — one wire message can carry many dirty rectangles).</summary>
        public long Frames { get; }

        /// <summary>Number of FramebufferUpdated events (dirty rectangles) read out.</summary>
        public long Rects { get; }
    }

    /// <summary>
    /// Replays the capture at <paramref name="capturePath"/> once, reading it via a read-only memory map.
    /// <paramref name="width"/>/<paramref name="height"/>
    /// seed the requested desktop size (ServerInit carries no dims accessor in the current bindings).
    /// The returned dims track the final framebuffer size, updated on FramebufferResized events.
    /// <paramref name="readout"/>, when non-null, runs the timed per-dirty-rect render readout on
    /// each FramebufferUpdated event (timing only; its output is discarded and does not affect the
    /// final checksum). Pass null to replay with no per-event readout.
    /// </summary>
    public static Result Run(string capturePath, string username, string password, ushort width, ushort height, RenderReadout? readout = null, int captureBufferBytes = 1 << 16)
    {
        // Memory-map the capture read-only rather than streaming it through a FileStream. A mapped
        // file gives near-identical read timings across replay iterations (the OS demand-pages it; no
        // per-iteration read-ahead / syscall variance), which is what makes the benchmark stable —
        // the same reason the Rust viewer's ReplayTraffic uses mmap. It still scales to multi-GB
        // captures because pages are loaded on demand, not buffered whole into RAM.
        // (`captureBufferBytes` / `--read-buffer-mb` is unused on this path; kept for compatibility.)
        _ = captureBufferBytes;
        using var mmf = MemoryMappedFile.CreateFromFile(
            capturePath, FileMode.Open, mapName: null, capacity: 0, MemoryMappedFileAccess.Read);
        using var captureView = mmf.CreateViewStream(0, 0, MemoryMappedFileAccess.Read);
        var replayStream = new ReplayStream(captureView, ownsInner: false);
        var framed = new Framed<ReplayStream>(replayStream);

        var connected = Connect(framed, username, password);
        try
        {
            var (session, readyToProcess, currentWidth, currentHeight) = Ignite(framed, connected, width, height);
            try
            {
                var (frames, rects) = Pump(framed, replayStream, session, readyToProcess, readout, ref currentWidth, ref currentHeight);
                var (crc, w, h) = Checksum(session, currentWidth, currentHeight);
                return new Result(crc, w, h, frames, rects);
            }
            finally
            {
                session.Dispose();
            }
        }
        finally
        {
            connected.Dispose();
        }
    }

    private static ClientConnectorStateConnected Connect(Framed<ReplayStream> framed, string username, string password)
    {
        using var authIdentity = GenericAuthIdentity.NewWithOsRand(username, password);
        using var securitySelector = SecuritySelector.NewIronSecuritySelector();
        var connector = ClientConnector.New(authIdentity, securitySelector);
        var writeBuf = WriteBuf.New();

        try
        {
            while (true)
            {
                writeBuf.Clear();
                using (var nextFrameInfo = connector.NextFrameInfo())
                {
                    if (nextFrameInfo != null)
                    {
                        var bytes = framed.ReadNextFrame(nextFrameInfo).GetAwaiter().GetResult();
                        connector.Step(bytes, writeBuf);
                    }
                    else
                    {
                        connector.StepNoInput(writeBuf);
                    }
                }

                // Writes are discarded by ReplayStream, but keep the protocol shape identical.
                framed.Write(writeBuf.Filled()).GetAwaiter().GetResult();

                var connectorState = connector.GetState();
                var stateType = connectorState.GetEnumType();
                if (stateType == ClientConnectorStateEnum.Connected)
                {
                    // GetConnected BORROWS connectorState and returns a SEPARATE Rust allocation; it does
                    // not consume/null the wrapper. Ownership of the returned Connected handle transfers
                    // OUT to the caller. connectorState is a distinct raw pointer, so disposing it here is
                    // safe (no double-free) and prevents one leaked FFI object per replay iteration.
                    var connected = connectorState.GetConnected();
                    connectorState.Dispose();
                    return connected;
                }

                // Intermediate (non-final) connector states leak across loop iterations otherwise.
                connectorState.Dispose();

                if (stateType == ClientConnectorStateEnum.TransportUpgrade)
                {
                    // The recording wraps the raw TCP stream, so once a transport upgrade (TLS VeNCrypt
                    // or RA2) kicks in, the recorded bytes are encrypted and cannot be replayed at the
                    // wire level. The recorder marks such captures `replayable: false` in the manifest;
                    // Program.cs rejects them up front, so reaching here means the manifest was bypassed
                    // (e.g. --no-manifest) on an upgraded capture.
                    throw new NotSupportedException(
                        "This capture triggers a VNC transport upgrade (TLS VeNCrypt / RA2); its recorded " +
                        "bytes are encrypted and cannot be wire-level replayed. Re-record over a plaintext " +
                        "auth path (e.g. VNC Authentication), or capture at the post-parse layer.");
                }
            }
        }
        finally
        {
            writeBuf.Dispose();
            connector.Dispose();
        }
    }

    private static (Session session, ReadyToProcess readyToProcess, uint width, uint height) Ignite(
        Framed<ReplayStream> framed,
        ClientConnectorStateConnected connected,
        ushort width,
        ushort height)
    {
        // serverInit, protocolVersion and authenticatedData are freshly Rust-allocated handles we own.
        // The SessionBuilder borrows them (Rust-side clones), so disposing after Build is safe.
        // The returned session/readyToProcess transfer ownership OUT and are NOT disposed here.
        using var serverInit = connected.GetServerInit();
        using var protocolVersion = connected.GetVersion()!;
        // GetAuthenticatedData returns Option<Box<AuthenticatedData>>; null in the non-ARD path.
        var authenticatedData = connected.GetAuthenticatedData();

        var builder = SessionBuilder.New(serverInit);
        Session? session = null;
        try
        {
            builder.WithDefaultEncoding();
            using (var rfc6143 = Preset.NewRfc6143())
            {
                builder.WithPreset(rfc6143);
            }
            using (var rfbext = Preset.NewRfbext())
            {
                builder.WithPreset(rfbext);
            }
            builder.WithDefaultEncodingFilter(protocolVersion);
            builder.WithDesktopSize(width, height);

            if (protocolVersion.GetVersionConst() == ProtocolVersionConst.VArd)
            {
                if (authenticatedData == null)
                {
                    throw new Exception("authenticated to ARD server, but session key is not set");
                }

                using (var ard = Preset.NewArd(authenticatedData))
                {
                    builder.WithPreset(ard);
                }
                using (var viewerInfo = SetupAction.NewSetViewerInfoAction())
                {
                    builder.WithSetupAction(viewerInfo);
                }
                using (var pasteboard = SetupAction.NewArdAutoPasteboardActionSync())
                {
                    builder.WithSetupAction(pasteboard);
                }
            }

            using var buildResult = builder.Build();
            using var mustPoll = buildResult.GetMustPoll();
            var ownedSession = buildResult.GetSession();
            session = ownedSession;

            using var writeBuf = WriteBuf.New();
            uint currentWidth = width;
            uint currentHeight = height;
            // No readout during ignite: the per-event render-readout timing is scoped to the steady
            // pump loop. Resized events here still update the tracked dims.
            DrainEvents(ownedSession, mustPoll, writeBuf, readout: null, ref currentWidth, ref currentHeight, out _);
            framed.Write(writeBuf.Filled()).GetAwaiter().GetResult();
            var readyToProcess = ownedSession.PollEnd(mustPoll);

            var result = (ownedSession, readyToProcess, currentWidth, currentHeight);
            session = null;
            return result;
        }
        finally
        {
            session?.Dispose();
            authenticatedData?.Dispose();
            builder.Dispose();
        }
    }

    /// <returns>(frames, rects): frames = FramebufferUpdate messages that produced >=1 updated
    /// region; rects = total FramebufferUpdated events (dirty rectangles).</returns>
    private static (long frames, long rects) Pump(
        Framed<ReplayStream> framed,
        ReplayStream replayStream,
        Session session,
        ReadyToProcess readyToProcess,
        RenderReadout? readout,
        ref uint width,
        ref uint height)
    {
        var outputBuffer = WriteBuf.New();
        long frames = 0;
        long rects = 0;

        // Progress reporting for long replays (multi-GB captures take a while): emit a throttled line
        // to stderr every couple of seconds with bytes consumed, frames/rects, and throughput. Cheap
        // (once per ~2 s, between frames) so it does not perturb the per-stage readout timings.
        var progressSw = Stopwatch.StartNew();
        long lastReportMs = 0;
        var totalBytes = replayStream.Length;

        // Pump owns readyToProcess for the loop's lifetime: the incoming one comes from Ignite's
        // tuple (Run does not dispose it), each PollEnd produces a fresh one, and we dispose the
        // previous before overwriting plus the final one in the finally. No double-free: Run only
        // disposes session/connected.
        try
        {
            while (true)
            {
                var localReady = readyToProcess;
                byte[]? frame;
                try
                {
                    frame = framed.ReadFrame(src => session.FindFrameLength(src, localReady)).GetAwaiter().GetResult();
                }
                catch (Exception ex) when (replayStream.AtEof && ex.Message == "Unexpected EOF")
                {
                    // A graceful-exit (`--exit-after-secs`) capture can end mid-frame: the viewer applied
                    // only the COMPLETE frames it had buffered before computing the ground-truth checksum,
                    // so the recorded partial trailing bytes are not part of that state. Framed throws
                    // "Unexpected EOF" on them once the stream is exhausted; at true EOF we treat it as a
                    // clean end and discard the partial tail. A genuinely-wrong capture is still caught by
                    // the checksum sidecar gate, and a mid-stream framing error (not at EOF) still
                    // propagates because the `when` filter only matches once AtEof is true.
                    Console.Error.WriteLine("note: discarding partial trailing frame at EOF (graceful-exit capture)");
                    break;
                }

                if (frame == null)
                {
                    // ReadFrame returns null either after reading more bytes (caller retries) or at a
                    // clean EOF with an empty buffer. Complete buffered frames are returned one-by-one,
                    // and a partial trailing frame throws (handled above), so the only EOF case here is
                    // "stream exhausted, nothing left buffered".
                    if (replayStream.AtEof && framed.Peek().Length == 0)
                    {
                        break; // clean end
                    }

                    continue;
                }

                outputBuffer.Clear();
                using var mustPoll = session.ProcessFrame(frame, outputBuffer, readyToProcess);
                var terminated = DrainEvents(session, mustPoll, outputBuffer, readout, ref width, ref height, out var updates);
                framed.Write(outputBuffer.Filled()).GetAwaiter().GetResult();

                // One processed wire frame is a "frame" only if it carried >=1 updated region;
                // each region is a "rect". A single frame can carry many rects.
                rects += updates;
                if (updates > 0)
                {
                    frames++;
                }

                if (progressSw.ElapsedMilliseconds - lastReportMs >= 2000)
                {
                    lastReportMs = progressSw.ElapsedMilliseconds;
                    var pos = replayStream.Position;
                    var secs = progressSw.Elapsed.TotalSeconds;
                    var mibps = secs > 0 ? (pos / 1_048_576.0) / secs : 0;
                    var pct = totalBytes > 0 ? 100.0 * pos / totalBytes : 0;
                    Console.Error.WriteLine(
                        $"[replay] {pos / 1_048_576} / {totalBytes / 1_048_576} MiB ({pct:F1}%)  frames={frames} rects={rects}  {mibps:F0} MiB/s");
                }

                if (terminated)
                {
                    break;
                }

                var previousReady = readyToProcess;
                readyToProcess = session.PollEnd(mustPoll);
                previousReady.Dispose();
            }
        }
        finally
        {
            outputBuffer.Dispose();
            readyToProcess.Dispose();
        }

        return (frames, rects);
    }

    /// <summary>
    /// Drains all pending session events (like the Example's pollSessionEvent), updating the tracked
    /// framebuffer dims on resize and invoking callbacks. Returns true if a Terminate event fired.
    /// </summary>
    private static bool DrainEvents(Session session, MustPoll mustPoll, WriteBuf writeBuf, RenderReadout? readout, ref uint width, ref uint height, out int updates)
    {
        updates = 0;
        while (true)
        {
            using var sessionEvent = session.PopEvent(mustPoll);
            if (sessionEvent == null)
            {
                break;
            }

            var type = sessionEvent.GetEnumType();
            if (type == SessionEventEnum.FramebufferResized)
            {
                using var resized = sessionEvent.GetFramebufferResized();
                width = (uint)resized.GetWidth();
                height = (uint)resized.GetHeight();
            }
            else if (type == SessionEventEnum.FramebufferUpdated)
            {
                // One FramebufferUpdated == one updated region (dirty rectangle), NOT one frame.
                updates++;

                // Per-dirty-rect render readout (timing only; output discarded). The final-frame
                // checksum is computed separately at EOF, so this never affects correctness.
                if (readout != null)
                {
                    using var updated = sessionEvent.GetFramebufferUpdated();
                    readout.Process(session, updated, width, height);
                }
            }
            else if (type == SessionEventEnum.Callback)
            {
                using var callback = sessionEvent.GetCallback();
                callback.Call(session, writeBuf);
            }
            else if (type == SessionEventEnum.Terminate)
            {
                return true;
            }
            // Other event types (clipboard, etc.) require no action for the timing/checksum replay.
        }

        return false;
    }

    private static (string crc, uint width, uint height) Checksum(Session session, uint width, uint height)
    {
        using var frameBuffer = session.GetFrameBuffer();
        using var img = frameBuffer.ToOwnedSubImage(0, 0, width, height);
        using var region = ImgRegion.New(0, 0, img);
        using var vec = region.GetRgbBuf();

        var bytes = new byte[vec.Len()];
        vec.Fill(bytes);

        var hashBytes = Crc32.Hash(bytes);
        // System.IO.Hashing.Crc32.Hash returns the digest little-endian. Read it as LE explicitly
        // (not BitConverter, which is platform-endian) so x8 formatting matches Rust's crc32fast
        // format!("{crc:08x}") on any architecture.
        var crc = System.Buffers.Binary.BinaryPrimitives.ReadUInt32LittleEndian(hashBytes);
        var crcString = crc.ToString("x8");

        return (crcString, width, height);
    }
}
