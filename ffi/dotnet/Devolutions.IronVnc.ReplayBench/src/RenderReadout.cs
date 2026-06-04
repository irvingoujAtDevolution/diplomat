using System;
using System.Diagnostics;

namespace Devolutions.IronVnc.ReplayBench;

/// <summary>
/// Per-dirty-rectangle render readout using the FFI fast path <see cref="Session.CopySubImageBgra"/>:
/// it crops the dirty region out of the framebuffer, converts to BGRA, and writes it straight into a
/// caller-owned buffer in a single pass — no full-framebuffer clone, no intermediate RGBA copy, no
/// swizzle. This is the path the real renderer uses, so it is what the benchmark measures (it
/// replaces the old hand-rolled multi-copy modeling).
///
/// The destination buffer is reused across events (grown to the largest dirty rect seen), so the
/// steady-state per-rect allocation is zero. The FFI accepts an oversized buffer (it writes exactly
/// w*h*4), so the buffer only ever grows. The output is intentionally discarded — this is a timing
/// harness, not a renderer; correctness is verified separately by the end-of-replay canonical CRC32.
/// </summary>
public sealed class RenderReadout
{
    private readonly Metrics _metrics;
    private readonly bool _collect;

    // Reused client-owned BGRA destination, grown to w*h*4 of the largest dirty rect seen.
    private byte[] _bgra = Array.Empty<byte>();

    /// <param name="collect">
    /// When false (warmup iterations) the readout still runs the full call so timing behaviour matches
    /// measured iterations, but samples are discarded.
    /// </param>
    public RenderReadout(Metrics metrics, bool collect)
    {
        _metrics = metrics;
        _collect = collect;
    }

    /// <summary>
    /// Runs the fast-path readout for one dirty rectangle: a single <see cref="Session.CopySubImageBgra"/>
    /// into the reused destination buffer, timed and recorded.
    /// </summary>
    public void Process(Session session, FramebufferUpdated update, uint fbWidth, uint fbHeight)
    {
        var left = (nuint)update.GetLeft();
        var top = (nuint)update.GetTop();
        var w = (nuint)update.GetWidth();
        var h = (nuint)update.GetHeight();

        // Skip zero-area dirty rects (nothing to copy; the FFI treats them as a no-op anyway).
        if (w == 0 || h == 0)
        {
            return;
        }

        long needed64 = (long)w * (long)h * 4;
        if (needed64 > int.MaxValue)
        {
            throw new InvalidOperationException(
                $"dirty rect {w}x{h} (~{needed64} bytes) exceeds the maximum managed buffer size.");
        }

        var needed = (int)needed64;
        if (_bgra.Length < needed)
        {
            _bgra = new byte[needed];
        }

        // Measure gross allocation strictly around the fast-path call (steady state should be ~0: the
        // destination is reused). Read before the bookkeeping below so sample-list growth is not
        // attributed to the readout.
        long allocStart = _collect ? GC.GetAllocatedBytesForCurrentThread() : 0;

        var t = Stopwatch.GetTimestamp();
        session.CopySubImageBgra(left, top, w, h, _bgra);
        var ms = Metrics.TicksToMs(Stopwatch.GetTimestamp() - t);

        if (_collect)
        {
            _metrics.ReadoutAllocatedBytes += GC.GetAllocatedBytesForCurrentThread() - allocStart;
            _metrics.AddSample(Metrics.CopySubImageBgra, ms);
            _metrics.AddSample(Metrics.Total, ms);
            _metrics.CountEvent();

            // Dirty-rect area ratio against the framebuffer total, using the dims tracked at event time.
            var fbArea = (double)fbWidth * fbHeight;
            if (fbArea > 0)
            {
                _metrics.AddDirtyRectAreaRatio((double)w * (double)h / fbArea);
            }
        }
    }
}
