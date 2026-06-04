using System;
using System.Collections.Generic;
using System.Diagnostics;

namespace Devolutions.IronVnc.ReplayBench;

/// <summary>
/// Collects per-event, per-stage timing samples (in milliseconds) plus allocation/GC/working-set
/// counters across the MEASURED iterations of a benchmark run, and reports a console summary.
///
/// Timing uses <see cref="Stopwatch.GetTimestamp"/> deltas converted to ms via
/// <c>delta / (double)Stopwatch.Frequency * 1000</c>.
///
/// Percentiles use the nearest-rank method on the ascending-sorted sample list: for n samples the
/// pXX index is <c>ceil(xx/100 * n) - 1</c> clamped to [0, n-1]. So p50 of 10 samples is index 4,
/// p95 of 100 samples is index 94, etc.
/// </summary>
public sealed class Metrics
{
    // Stage keys (stable order for the report). The fast path is a single measured stage; "total"
    // mirrors it (kept because regionMs / FrameSummary read the Total samples).
    public const string CopySubImageBgra = "copySubImageBgra";
    public const string Total = "total";

    private static readonly string[] StageOrder =
    {
        CopySubImageBgra,
        Total,
    };

    private readonly Dictionary<string, List<double>> _samples = new();

    // Ascending-sorted copies of each stage's samples, computed once and reused. All readers
    // (Report, StageSummary, FrameSummary) run after the measured region completes, so caching is
    // safe and avoids re-sorting the same list several times.
    private readonly Dictionary<string, List<double>> _sortedCache = new();

    // Per-event dirty-rect area ratios (w*h)/(fbW*fbH), recorded for the measured region only.
    // Used to populate workload.dirtyRectAreaRatio {p50,p95} in the JSON output.
    private readonly List<double> _dirtyRectAreaRatios = new();

    public long EventCount { get; private set; }
    public long FrameCount { get; set; }

    // Allocation / GC counters captured as deltas across the measured region.
    // AllocatedBytes is the WHOLE-replay delta (includes fresh session setup, Framed/stream churn,
    // connector wrappers) — informational only. ReadoutAllocatedBytes is the gross allocation
    // measured strictly around RenderReadout.Process, accumulated across measured iterations; it is
    // the per-rect decision metric (allocBytesPerRect) the ranker gates on.
    public long AllocatedBytes { get; set; }
    public long ReadoutAllocatedBytes { get; set; }
    public int Gen0Collections { get; set; }
    public int Gen1Collections { get; set; }
    public int Gen2Collections { get; set; }
    public long PeakWorkingSetBytes { get; set; }

    public Metrics()
    {
        foreach (var stage in StageOrder)
        {
            _samples[stage] = new List<double>();
        }
    }

    /// <summary>Records a single stage timing for one event.</summary>
    public void AddSample(string stage, double ms)
    {
        if (!_samples.TryGetValue(stage, out var list))
        {
            throw new ArgumentException($"Unknown metrics stage: {stage}");
        }

        list.Add(ms);
    }

    /// <summary>Marks that one FramebufferUpdated event (with non-zero width) was read out.</summary>
    public void CountEvent() => EventCount++;

    /// <summary>
    /// Records one dirty rect's area ratio: rectArea/(fbW*fbH), using the current tracked fb dims.
    /// On resize, the tracked dims at event time are used (acceptable approximation).
    /// </summary>
    public void AddDirtyRectAreaRatio(double ratio) => _dirtyRectAreaRatios.Add(ratio);

    /// <summary>Converts a <see cref="Stopwatch.GetTimestamp"/> tick delta to milliseconds.</summary>
    public static double TicksToMs(long ticks) => ticks / (double)Stopwatch.Frequency * 1000.0;

    /// <summary>
    /// Returns an ascending-sorted copy of a stage's samples, computed once and cached. Safe because
    /// all callers run after the measured region; avoids re-sorting the same list per reader.
    /// </summary>
    private List<double> SortedSamples(string stage)
    {
        if (_sortedCache.TryGetValue(stage, out var cached))
        {
            return cached;
        }

        var sorted = new List<double>(_samples[stage]);
        sorted.Sort();
        _sortedCache[stage] = sorted;
        return sorted;
    }

    private static double Percentile(List<double> sortedAscending, double pct)
    {
        var n = sortedAscending.Count;
        if (n == 0)
        {
            return double.NaN;
        }

        // Nearest-rank: index = ceil(pct/100 * n) - 1, clamped to [0, n-1].
        var index = (int)Math.Ceiling(pct / 100.0 * n) - 1;
        if (index < 0)
        {
            index = 0;
        }
        else if (index >= n)
        {
            index = n - 1;
        }

        return sortedAscending[index];
    }

    private static double Mean(List<double> values)
    {
        if (values.Count == 0)
        {
            return double.NaN;
        }

        var sum = 0.0;
        foreach (var v in values)
        {
            sum += v;
        }

        return sum / values.Count;
    }

    public void Report()
    {
        Console.WriteLine();
        Console.WriteLine("=== Per-dirty-rect render timing (CopySubImageBgra fast path) ===");
        // Timing samples below are PER DIRTY RECTANGLE (one FramebufferUpdated event), NOT per frame:
        // a single FramebufferUpdate message ("frame") can carry many rectangles.
        Console.WriteLine($"frames={FrameCount} (FramebufferUpdate messages)  rects={EventCount} (dirty regions = per-stage sample count)");
        Console.WriteLine();
        Console.WriteLine($"{"stage",-20} {"count",8} {"mean(ms)",12} {"p50(ms)",12} {"p95(ms)",12} {"p99(ms)",12}");
        Console.WriteLine(new string('-', 80));

        var sumOfStageMeans = 0.0;

        foreach (var stage in StageOrder)
        {
            var list = _samples[stage];
            var label = stage;

            if (list.Count == 0)
            {
                // No samples for this stage (e.g. a run with zero measured dirty rects). Report n/a
                // rather than fabricating a number.
                Console.WriteLine($"{label,-20} {"n/a",8} {"n/a",12} {"n/a",12} {"n/a",12} {"n/a",12}");
                continue;
            }

            // Ascending-sorted (cached) for percentile/nearest-rank.
            var sorted = SortedSamples(stage);

            var mean = Mean(sorted);
            var p50 = Percentile(sorted, 50);
            var p95 = Percentile(sorted, 95);
            var p99 = Percentile(sorted, 99);

            if (stage != Total)
            {
                sumOfStageMeans += mean;
            }

            Console.WriteLine($"{label,-20} {list.Count,8} {mean,12:F5} {p50,12:F5} {p95,12:F5} {p99,12:F5}");
        }

        Console.WriteLine(new string('-', 80));

        var totalMean = Mean(_samples[Total]);
        Console.WriteLine($"sanity: sum-of-stage-means={sumOfStageMeans:F5} ms  total-mean={totalMean:F5} ms (should be ~equal)");
        Console.WriteLine();

        // allocBytesPerRect is the DECISION metric: readout-only gross allocation per dirty RECTANGLE
        // (FramebufferUpdated event), isolated from session setup / stream churn. The whole-replay
        // total is reported separately as informational only.
        var perRectAlloc = EventCount > 0 ? ReadoutAllocatedBytes / (double)EventCount : double.NaN;
        Console.WriteLine("=== Allocation / GC / working set (measured region) ===");
        Console.WriteLine($"readout alloc   : {ReadoutAllocatedBytes:N0} bytes ({ReadoutAllocatedBytes / (1024.0 * 1024.0):F2} MiB)");
        Console.WriteLine($"allocated/rect  : {perRectAlloc:N1} bytes (readout only)");
        Console.WriteLine($"whole-replay    : {AllocatedBytes:N0} bytes incl. session setup (informational)");
        Console.WriteLine($"GC collections  : gen0={Gen0Collections} gen1={Gen1Collections} gen2={Gen2Collections}");
        Console.WriteLine($"peak workingset : {PeakWorkingSetBytes / (1024.0 * 1024.0):F2} MiB (whole process, incl. warmup/JIT)");
    }

    /// <summary>Summary stats for one stage: {p50,p95,p99,mean}. Null when the stage had no samples.</summary>
    public readonly struct StageStats
    {
        public StageStats(double p50, double p95, double p99, double mean)
        {
            P50 = p50;
            P95 = p95;
            P99 = p99;
            Mean = mean;
        }

        public double P50 { get; }
        public double P95 { get; }
        public double P99 { get; }
        public double Mean { get; }
    }

    /// <summary>
    /// Returns {p50,p95,p99,mean} for the named stage, or null when the stage did not run
    /// (no samples collected, e.g. a run with zero measured dirty rects).
    /// </summary>
    public StageStats? StageSummary(string stage)
    {
        if (!_samples.TryGetValue(stage, out var list) || list.Count == 0)
        {
            return null;
        }

        var sorted = SortedSamples(stage);
        return new StageStats(Percentile(sorted, 50), Percentile(sorted, 95), Percentile(sorted, 99), Mean(sorted));
    }

    /// <summary>Per-event "total" stage stats incl. mean, stddev (population), and cv = stddev/mean.</summary>
    public readonly struct FrameStats
    {
        public FrameStats(double p50, double p95, double p99, double mean, double cv)
        {
            P50 = p50;
            P95 = p95;
            P99 = p99;
            Mean = mean;
            Cv = cv;
        }

        public double P50 { get; }
        public double P95 { get; }
        public double P99 { get; }
        public double Mean { get; }
        public double Cv { get; }
    }

    /// <summary>Stats over the per-event "total" samples (the modeled frame time). Null if none.</summary>
    public FrameStats? FrameSummary()
    {
        if (_samples[Total].Count == 0)
        {
            return null;
        }

        var sorted = SortedSamples(Total);
        var mean = Mean(sorted);

        // Population stddev over the total samples; cv = stddev/mean (undefined -> 0 when mean is 0).
        var sumSq = 0.0;
        foreach (var v in sorted)
        {
            var d = v - mean;
            sumSq += d * d;
        }

        var stddev = Math.Sqrt(sumSq / sorted.Count);
        var cv = mean != 0.0 ? stddev / mean : 0.0;
        return new FrameStats(Percentile(sorted, 50), Percentile(sorted, 95), Percentile(sorted, 99), mean, cv);
    }

    /// <summary>{p50,p95} of the recorded dirty-rect area ratios (nearest-rank). NaN if none recorded.</summary>
    public (double P50, double P95) DirtyRectAreaRatio()
    {
        if (_dirtyRectAreaRatios.Count == 0)
        {
            return (double.NaN, double.NaN);
        }

        var sorted = new List<double>(_dirtyRectAreaRatios);
        sorted.Sort();
        return (Percentile(sorted, 50), Percentile(sorted, 95));
    }

}
