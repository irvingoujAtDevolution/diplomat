using System;
using System.Diagnostics;
using System.IO;
using System.Runtime;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text.Json;

namespace Devolutions.IronVnc.ReplayBench;

/// <summary>
/// Builds and writes the Appendix-A machine-readable result.json for one measured benchmark run.
/// Only the MEASURED region is reflected (warmup excluded), consistent with the console report.
///
/// Fields the harness cannot yet know are emitted as JSON null (honest "not measured") rather than
/// fabricated. See per-field comments. Nothing in the env/git/hash probing throws out of JSON
/// writing: best-effort probes return null on any failure.
/// </summary>
public static class JsonResult
{
    /// <summary>Inputs the harness genuinely knows after a run; everything else is derived/probed here.</summary>
    public readonly struct Inputs
    {
        public Inputs(
            string inputFile,
            int iterations,
            int warmup,
            uint finalWidth,
            uint finalHeight,
            string canonicalChecksum,
            bool deterministic,
            bool anchored,
            string captureSha256)
        {
            InputFile = inputFile;
            Iterations = iterations;
            Warmup = warmup;
            FinalWidth = finalWidth;
            FinalHeight = finalHeight;
            CanonicalChecksum = canonicalChecksum;
            Deterministic = deterministic;
            Anchored = anchored;
            CaptureSha256 = captureSha256;
        }

        public string InputFile { get; }
        public int Iterations { get; }
        public int Warmup { get; }
        public uint FinalWidth { get; }
        public uint FinalHeight { get; }
        public string CanonicalChecksum { get; }
        public bool Deterministic { get; }

        /// <summary>True when a checksum sidecar was found, i.e. correctness was anchored to an external reference.</summary>
        public bool Anchored { get; }

        /// <summary>First 16 hex chars of the capture file's SHA-256, so the ranker distinguishes changed bytes at the same path.</summary>
        public string CaptureSha256 { get; }
    }

    public static void Write(string path, Metrics metrics, in Inputs inputs)
    {
        using var stream = File.Create(path);
        using var w = new Utf8JsonWriter(stream, new JsonWriterOptions { Indented = true });

        w.WriteStartObject();
        w.WriteNumber("schemaVersion", 1);

        WriteEnv(w);
        WriteWorkload(w, metrics, inputs);
        WriteConfig(w, inputs);
        WriteSummary(w, metrics, inputs);
        WriteCorrectness(w, inputs);

        // samples: optional per-frame samples; emitted null (omitted) for now.
        w.WriteNull("samples");

        w.WriteEndObject();
        w.Flush();
    }

    private static void WriteEnv(Utf8JsonWriter w)
    {
        w.WriteStartObject("env");
        w.WriteString("cpu", $"{Environment.ProcessorCount}x {RuntimeInformation.OSArchitecture}");
        w.WriteString("os", RuntimeInformation.OSDescription);
        w.WriteString("dotnet", RuntimeInformation.FrameworkDescription);
        w.WriteString("gcResolved", GCSettings.IsServerGC ? "server" : "workstation");

        // tieredCompilation: DOTNET_TieredCompilation "0" => false; "1"/unset => true/unknown.
        // Best-effort: null when we cannot positively determine it.
        var tc = Environment.GetEnvironmentVariable("DOTNET_TieredCompilation");
        if (tc == "0")
        {
            w.WriteBoolean("tieredCompilation", false);
        }
        else if (tc == "1")
        {
            w.WriteBoolean("tieredCompilation", true);
        }
        else
        {
            w.WriteNull("tieredCompilation");
        }

        WriteNullableString(w, "gitHash", TryGitShortHash());
        WriteNullableString(w, "nativeLibHash", TryNativeLibHash());
        w.WriteEndObject();
    }

    private static void WriteWorkload(Utf8JsonWriter w, Metrics metrics, in Inputs inputs)
    {
        w.WriteStartObject("workload");
        w.WriteString("file", inputs.InputFile);
        w.WriteString("captureSha256", inputs.CaptureSha256);

        // source: hardcoded "real" — captures are real recordings. A synthetic generator would set
        // this to "synthetic".
        w.WriteString("source", "real");
        w.WriteString("resolution", $"{inputs.FinalWidth}x{inputs.FinalHeight}");

        // encodingHistogram: per-rectangle encoding counts require P-mode instrumentation (not yet
        // available in this harness) — emit null rather than fabricate.
        w.WriteNull("encodingHistogram");

        var (p50, p95) = metrics.DirtyRectAreaRatio();
        w.WriteStartObject("dirtyRectAreaRatio");
        WriteNumberOrNull(w, "p50", p50);
        WriteNumberOrNull(w, "p95", p95);
        w.WriteEndObject();

        w.WriteNumber("frames", metrics.FrameCount);
        w.WriteNumber("rects", metrics.EventCount);
        w.WriteEndObject();
    }

    private static void WriteConfig(Utf8JsonWriter w, in Inputs inputs)
    {
        w.WriteStartObject("config");
        // Single render path now: the CopySubImageBgra fast path, BGRA, client-owned buffer.
        w.WriteString("axis", "fastpath-bgra");
        w.WriteString("targetFormat", "bgra");

        // layer: this harness measures Layer 2 (FFI readout: the CopySubImageBgra fast path); hardcoded "2".
        w.WriteString("layer", "2");
        w.WriteNumber("iterations", inputs.Iterations);
        w.WriteNumber("warmup", inputs.Warmup);
        w.WriteBoolean("freshSessionPerIteration", true);
        w.WriteEndObject();
    }

    private static void WriteSummary(Utf8JsonWriter w, Metrics metrics, in Inputs inputs)
    {
        w.WriteStartObject("summary");

        // regionMs from the per-event "total" stage. NOTE: per DIRTY RECTANGLE (FramebufferUpdated),
        // not per frame — a FramebufferUpdate message can carry many rectangles. Frame/rect counts
        // live in workload.frames / workload.rects.
        var frame = metrics.FrameSummary();
        w.WriteStartObject("regionMs");
        if (frame is { } f)
        {
            w.WriteNumber("p50", f.P50);
            w.WriteNumber("p95", f.P95);
            w.WriteNumber("p99", f.P99);
            w.WriteNumber("mean", f.Mean);
            w.WriteNumber("cv", f.Cv);
        }
        else
        {
            w.WriteNull("p50");
            w.WriteNull("p95");
            w.WriteNull("p99");
            w.WriteNull("mean");
            w.WriteNull("cv");
        }

        w.WriteEndObject();

        // stageMs: the single fast-path stage {p50,p95,p99,mean}; null if it never ran.
        w.WriteStartObject("stageMs");
        WriteStage(w, "copySubImageBgra", metrics.StageSummary(Metrics.CopySubImageBgra));
        w.WriteEndObject();

        // allocBytesPerRect: ReadoutAllocatedBytes / EventCount, where EventCount is dirty RECTANGLES
        // (FramebufferUpdated events), NOT frames. ReadoutAllocatedBytes is measured strictly around
        // RenderReadout.Process, so this is the render-path allocation the ranker gates on — NOT the
        // whole-replay total (which includes per-iteration session setup and stream churn).
        var perRectAlloc = metrics.EventCount > 0
            ? metrics.ReadoutAllocatedBytes / (double)metrics.EventCount
            : double.NaN;
        WriteNumberOrNull(w, "allocBytesPerRect", perRectAlloc);

        // allocSource: GetAllocatedBytesForCurrentThread on a single-threaded console driver,
        // measured around the readout only.
        w.WriteString("allocSource", "currentThread:readout");

        w.WriteStartObject("gc");
        w.WriteNumber("gen0", metrics.Gen0Collections);
        w.WriteNumber("gen1", metrics.Gen1Collections);
        w.WriteNumber("gen2", metrics.Gen2Collections);
        w.WriteEndObject();

        // peakWorkingSetMb: Process.PeakWorkingSet64 is the WHOLE-PROCESS lifetime peak (includes
        // JIT, assembly load, capture read, and all warmup iterations) — NOT the measured region.
        // Reported for context only; the ranker does not gate on it.
        w.WriteNumber("peakWorkingSetMb", metrics.PeakWorkingSetBytes / (1024.0 * 1024.0));

        // pixelsMBps: decoded MPixels/s. Cheap to compute from total decoded pixels (sum of dirty
        // rect areas) over the summed frame time, but the harness does not track total pixels or
        // wall time of the measured region separately from per-stage timing — emit null (honest).
        w.WriteNull("pixelsMBps");

        w.WriteEndObject();
    }

    private static void WriteCorrectness(Utf8JsonWriter w, in Inputs inputs)
    {
        w.WriteStartObject("correctness");
        w.WriteString("canonicalChecksum", inputs.CanonicalChecksum);

        // matchesBaseline: the run's overall correctness verdict. It is true ONLY when correctness was
        // anchored to an external reference (a checksum sidecar was found) AND the run passed
        // (inputs.Deterministic, the driver's `ok` flag, which is false if ANY measured iteration
        // diverged from the first OR from the sidecar's CRC). Without a sidecar anchor,
        // matchesBaseline is false because correctness is unverified: a uniformly-wrong-but-deterministic
        // run would otherwise read as valid and the rank gate could bless it.
        w.WriteBoolean("matchesBaseline", inputs.Anchored && inputs.Deterministic);

        // framesDropped/errors: the replay either completes or throws; partial frames are not a
        // concept here, so both are 0 for a successful run.
        w.WriteNumber("framesDropped", 0);
        w.WriteNumber("errors", 0);
        w.WriteEndObject();
    }

    private static void WriteStage(Utf8JsonWriter w, string key, Metrics.StageStats? stats)
    {
        if (stats is { } s)
        {
            w.WriteStartObject(key);
            w.WriteNumber("p50", s.P50);
            w.WriteNumber("p95", s.P95);
            w.WriteNumber("p99", s.P99);
            w.WriteNumber("mean", s.Mean);
            w.WriteEndObject();
        }
        else
        {
            w.WriteNull(key);
        }
    }

    private static void WriteNumberOrNull(Utf8JsonWriter w, string key, double value)
    {
        if (double.IsNaN(value) || double.IsInfinity(value))
        {
            w.WriteNull(key);
        }
        else
        {
            w.WriteNumber(key, value);
        }
    }

    private static void WriteNullableString(Utf8JsonWriter w, string key, string? value)
    {
        if (value == null)
        {
            w.WriteNull(key);
        }
        else
        {
            w.WriteString(key, value);
        }
    }

    private static string? TryGitShortHash()
    {
        try
        {
            var psi = new ProcessStartInfo("git", "rev-parse --short HEAD")
            {
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                UseShellExecute = false,
                CreateNoWindow = true,
                WorkingDirectory = AppContext.BaseDirectory,
            };

            using var p = Process.Start(psi);
            if (p == null)
            {
                return null;
            }

            var stdout = p.StandardOutput.ReadToEnd();
            p.WaitForExit(5000);
            if (p.ExitCode != 0)
            {
                return null;
            }

            var trimmed = stdout.Trim();
            return string.IsNullOrEmpty(trimmed) ? null : trimmed;
        }
        catch
        {
            return null;
        }
    }

    private static string? TryNativeLibHash()
    {
        try
        {
            var dll = Path.Combine(AppContext.BaseDirectory, "DevolutionsIronVnc.dll");
            if (!File.Exists(dll))
            {
                return null;
            }

            using var sha = SHA256.Create();
            using var fs = File.OpenRead(dll);
            var hash = sha.ComputeHash(fs);

            // Short hex: first 8 bytes (16 hex chars).
            return Convert.ToHexString(hash, 0, 8).ToLowerInvariant();
        }
        catch
        {
            return null;
        }
    }
}
