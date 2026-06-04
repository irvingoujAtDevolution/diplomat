using System.Diagnostics;
using Devolutions.IronVnc;
using Devolutions.IronVnc.ReplayBench;

Log.InitWithEnv();

string? input = null;
string username = "";
string password = "";
int iterations = 1;
int warmup = 0;
string? expectCrc = null;
// Seed desktop size. Normally overwritten from the session manifest's recorded framebuffer
// dimensions (the single source of truth); this built-in default is only the fallback for
// --no-manifest runs (the replay applies the real size from the recorded ServerInit anyway).
ushort width = 1422;
ushort height = 832;
string? jsonPath = null;
string? gcMode = null;
string? manifestPath = null;
bool noManifest = false;
bool allowUnanchored = false;
// Per-replay capture read buffer (MiB). NOTE: the replay path now memory-maps the capture
// (Replayer.Run), so this no longer affects reads; it is accepted and range-checked only for CLI
// compatibility. Kept until nothing relies on `--read-buffer-mb`.
int readBufferMb = 64;

for (var i = 0; i < args.Length; i++)
{
    // Consume the value after a value-taking flag, bounds-checked so a trailing flag with no value
    // exits cleanly (code 2) instead of throwing IndexOutOfRangeException.
    string RequireValue(string flag)
    {
        if (i + 1 >= args.Length)
        {
            Console.Error.WriteLine($"{flag} requires a value.");
            Environment.Exit(2);
        }

        return args[++i];
    }

    bool TryParseInt(string flag, out int value)
    {
        var raw = RequireValue(flag);
        if (int.TryParse(raw, out value))
        {
            return true;
        }

        Console.Error.WriteLine($"{flag} must be a valid 32-bit integer (got {raw}).");
        return false;
    }

    switch (args[i])
    {
        case "--input":
            input = RequireValue(args[i]);
            break;
        case "--username":
            username = RequireValue(args[i]);
            break;
        case "--password":
            password = RequireValue(args[i]);
            break;
        case "--iterations":
            if (!TryParseInt(args[i], out iterations))
            {
                return 2;
            }
            break;
        case "--warmup":
            if (!TryParseInt(args[i], out warmup))
            {
                return 2;
            }
            break;
        case "--manifest":
            manifestPath = RequireValue(args[i]);
            break;
        case "--no-manifest":
            noManifest = true;
            break;
        case "--allow-unanchored":
            allowUnanchored = true;
            break;
        case "--json":
            jsonPath = RequireValue(args[i]);
            break;
        case "--gc":
            gcMode = RequireValue(args[i]);
            break;
        case "--read-buffer-mb":
            if (!TryParseInt(args[i], out readBufferMb))
            {
                return 2;
            }
            break;
        default:
            Console.Error.WriteLine($"Unknown argument: {args[i]}");
            return 2;
    }
}

// A run with no measured iterations would emit a misleading result (matchesBaseline=true,
// canonicalChecksum="") without ever measuring anything. Require at least one.
if (iterations < 1)
{
    Console.Error.WriteLine($"--iterations must be >= 1 (got {iterations}).");
    return 2;
}

if (warmup < 0)
{
    Console.Error.WriteLine($"--warmup must be >= 0 (got {warmup}).");
    return 2;
}

// FileStream bufferSize is an int (max ~2047 MiB) and must be positive.
if (readBufferMb < 1 || readBufferMb > 2047)
{
    Console.Error.WriteLine($"--read-buffer-mb must be between 1 and 2047 (got {readBufferMb}).");
    return 2;
}
var readBufferBytes = readBufferMb * 1024 * 1024;

if (input == null)
{
    Console.Error.WriteLine("Usage: --input <path.vnc> [--manifest <path.json>|--no-manifest] [--allow-unanchored] [--username <s>] [--password <s>] [--iterations N] [--warmup K] [--json <path>] [--gc workstation|server] [--read-buffer-mb N]");
    return 2;
}

// GC mode is a process-start setting. If --gc requests a mode the current process doesn't already
// match (and we haven't already relaunched), re-exec ourselves with the right DOTNET_gcServer env
// var and exit with the child's code. Returns null when no relaunch is needed.
var relaunchExit = GcLauncher.MaybeRelaunch(gcMode, args);
if (relaunchExit != null)
{
    return relaunchExit.Value;
}

// Stream the capture rather than loading it into memory: a busy session's recording can be many GB,
// well past the ~2 GB managed-array limit of File.ReadAllBytes. We only need the length (for the log)
// and a content hash here; Replayer streams the bytes itself per iteration.
var captureLength = new FileInfo(input).Length;
// Content hash so the ranker distinguishes the same path with changed bytes (first 16 hex chars).
// Hashed by streaming the file so it never materializes the whole capture in memory.
string captureSha256;
using (var hashStream = new FileStream(input, FileMode.Open, FileAccess.Read, FileShare.Read, 1 << 20, FileOptions.SequentialScan))
{
    captureSha256 = Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(hashStream)).ToLowerInvariant()[..16];
}

Console.WriteLine($"Loaded {captureLength} bytes from {input}");

// Load the sidecar session manifest (unless --no-manifest). It seeds the requested desktop size
// from the recorded framebuffer dimensions and lets us reject captures the harness cannot decode
// faithfully — rather than silently producing a wrong-workload / invalid-checksum run.
if (!noManifest)
{
    var resolvedManifest = manifestPath ?? Manifest.DefaultPathFor(input);
    // If the user gave an explicit --manifest it must exist; otherwise the default is best-effort.
    if (manifestPath != null || File.Exists(resolvedManifest))
    {
        var manifest = Manifest.Load(resolvedManifest);
        Console.WriteLine(
            $"Manifest {resolvedManifest}: {manifest.FramebufferWidth}x{manifest.FramebufferHeight}, " +
            $"protocol {manifest.ProtocolVersion}, encodings [{manifest.EncodingsSummary()}]");

        // Hard guardrail: a transport-upgraded capture (TLS VeNCrypt / RA2 / tunnel) recorded
        // encrypted bytes that cannot be wire-level replayed.
        if (!manifest.Replayable)
        {
            Console.Error.WriteLine(
                "ERROR: this capture is marked not replayable (recorded over an upgraded transport — " +
                "TLS VeNCrypt / RA2 / tunnel — so the bytes are encrypted). Re-record over a plaintext " +
                "auth path, or pass --no-manifest to override (the replay will fail at the transport upgrade).");
            return 2;
        }

        // Hard guardrail: a custom source pixel format cannot be reproduced by the FFI SessionBuilder
        // (it always uses the server-default format), so the recorded bytes would decode wrong.
        if (manifest.SourcePixelFormatRequested)
        {
            Console.Error.WriteLine(
                "ERROR: this capture was recorded with a custom source pixel format, which the harness " +
                "cannot reproduce (the FFI SessionBuilder uses the server-default format). Replaying it " +
                "would decode the wrong workload. Re-record without a custom --pixel-format, or pass " +
                "--no-manifest to override (results will be untrustworthy).");
            return 2;
        }

        // Hard guardrail: the harness negotiates a fixed encoding set (DotnetEncodingSet). A capture
        // that uses an encoding outside that set (Tight, TightPng, Zlib variants, VMware, JPEG-quality,
        // ...) cannot be decoded, so the run would fail late or produce an unusable checksum.
        var unsupported = manifest.UnsupportedEncodings();
        if (unsupported.Count > 0)
        {
            var listed = string.Join(", ", unsupported.ConvertAll(e => $"{e.Name ?? "?"}(id={e.Id})"));
            Console.Error.WriteLine(
                $"ERROR: this capture uses encoding(s) the harness cannot decode: {listed}. The harness " +
                "negotiates a fixed DotnetEncodingSet (Raw/CopyRect/Hextile/Zlib + pseudo-encodings) and " +
                "cannot handle these, so the capture would fail to decode (or produce an unusable run). " +
                "Re-record with only supported encodings, or pass --no-manifest to override (results will " +
                "be untrustworthy).");
            return 2;
        }

        // RFB framebuffer dimensions are u16 on the wire, so anything beyond ushort.MaxValue is a
        // malformed/forged manifest. Reject rather than truncate: a width of e.g. 65536 would
        // otherwise wrap to 0 (and still pass a `> 0` check on the uint), silently seeding a
        // zero-area desktop and producing a wrong-workload / invalid-checksum run.
        if (manifest.FramebufferWidth > ushort.MaxValue || manifest.FramebufferHeight > ushort.MaxValue)
        {
            Console.Error.WriteLine(
                $"ERROR: manifest framebuffer dimensions {manifest.FramebufferWidth}x{manifest.FramebufferHeight} " +
                $"exceed the RFB maximum of {ushort.MaxValue}x{ushort.MaxValue}; the manifest is malformed.");
            return 2;
        }

        // Seed the requested desktop size from the manifest — the single source of truth for dims.
        if (manifest.FramebufferWidth > 0)
        {
            width = (ushort)manifest.FramebufferWidth;
        }

        if (manifest.FramebufferHeight > 0)
        {
            height = (ushort)manifest.FramebufferHeight;
        }
    }
    else
    {
        Console.Error.WriteLine(
            $"WARNING: no manifest found at {resolvedManifest}; seeding desktop size from the built-in " +
            $"default ({width}x{height}). Pass --manifest <path> to seed from the recording, or " +
            "--no-manifest to silence this.");
    }
}

// Anchor correctness to the checksum sidecar (viewer's --record-checksum) unless the user opted out
// of the manifest block. The sidecar's CRC is over the FINAL (post-resize) framebuffer.
if (!noManifest)
{
    var sidecarPath = ChecksumSidecar.DefaultPathFor(input);
    var sidecar = ChecksumSidecar.TryLoad(sidecarPath);
    if (sidecar != null)
    {
        expectCrc = sidecar.Crc32;
        Console.WriteLine($"Auto-anchored to checksum sidecar {sidecarPath}: crc={sidecar.Crc32}");
    }
    else
    {
        Console.Error.WriteLine(
            $"WARNING: no checksum sidecar at {sidecarPath}; this run is NOT correctness-anchored " +
            "(matchesBaseline will be false). Record one with the viewer's --record-checksum flag, " +
            "or pass --allow-unanchored to accept.");
    }
}

Console.WriteLine($"Running {warmup} warmup + {iterations} measured iteration(s), seed desktop size {width}x{height}");
Console.WriteLine("Render path: CopySubImageBgra fast path (BGRA, client-owned buffer)");

string? firstCrc = null;
uint finalWidth = width;
uint finalHeight = height;
var ok = true;
long total = (long)warmup + iterations;

// Metrics pools samples across all MEASURED iterations (warmup excluded). Allocation/GC counters
// are captured as deltas across the measured region only.
var metrics = new Metrics();
var measurementStarted = false;
long allocStart = 0;
int gen0Start = 0, gen1Start = 0, gen2Start = 0;

for (long i = 0; i < total; i++)
{
    var isWarmup = i < warmup;

    // Snapshot allocation/GC counters at the start of the first measured iteration. The readout's
    // per-event timing samples are collected only when collect=true (measured iterations).
    if (!isWarmup && !measurementStarted)
    {
        GC.Collect();
        GC.WaitForPendingFinalizers();
        GC.Collect();
        allocStart = GC.GetAllocatedBytesForCurrentThread();
        gen0Start = GC.CollectionCount(0);
        gen1Start = GC.CollectionCount(1);
        gen2Start = GC.CollectionCount(2);
        measurementStarted = true;
    }

    var readout = new RenderReadout(metrics, collect: !isWarmup);
    var result = Replayer.Run(input, username, password, width, height, readout, readBufferBytes);
    if (!isWarmup)
    {
        // True frames (FramebufferUpdate messages with >=1 region), accumulated across measured
        // iterations. Distinct from rects (EventCount = FramebufferUpdated events), which the
        // per-region readout counts. A frame can carry many rects.
        metrics.FrameCount += result.Frames;
    }

    var label = isWarmup ? $"warmup {i}" : $"iteration {i - warmup}";

    Console.WriteLine($"{label}: crc={result.Crc32} dims={result.Width}x{result.Height} frames={result.Frames} rects={result.Rects}");

    if (isWarmup)
    {
        continue;
    }

    // Track the final measured dims for the JSON resolution field.
    finalWidth = result.Width;
    finalHeight = result.Height;

    // Determinism check across measured iterations.
    if (firstCrc == null)
    {
        firstCrc = result.Crc32;
    }
    else if (result.Crc32 != firstCrc)
    {
        Console.Error.WriteLine($"MISMATCH: iteration crc {result.Crc32} != first measured crc {firstCrc}");
        ok = false;
    }

    // Expected-value check.
    if (expectCrc != null && result.Crc32 != expectCrc)
    {
        Console.Error.WriteLine($"MISMATCH: iteration crc {result.Crc32} != expected {expectCrc}");
        ok = false;
    }
}

// Capture allocation/GC deltas across the measured region.
if (measurementStarted)
{
    metrics.AllocatedBytes = GC.GetAllocatedBytesForCurrentThread() - allocStart;
    metrics.Gen0Collections = GC.CollectionCount(0) - gen0Start;
    metrics.Gen1Collections = GC.CollectionCount(1) - gen1Start;
    metrics.Gen2Collections = GC.CollectionCount(2) - gen2Start;
    metrics.PeakWorkingSetBytes = Process.GetCurrentProcess().PeakWorkingSet64;
}

metrics.Report();

// Emit the machine-readable result.json for the measured region (warmup excluded), if requested.
if (jsonPath != null)
{
    var jsonInputs = new JsonResult.Inputs(
        inputFile: input,
        iterations: iterations,
        warmup: warmup,
        finalWidth: finalWidth,
        finalHeight: finalHeight,
        canonicalChecksum: firstCrc ?? "",
        deterministic: ok,
        anchored: expectCrc != null,
        captureSha256: captureSha256);
    JsonResult.Write(jsonPath, metrics, jsonInputs);
    Console.WriteLine($"wrote JSON result to {jsonPath}");
}

Console.WriteLine();
if (ok)
{
    Console.WriteLine($"correctness: crc={firstCrc} match={(expectCrc == null ? "n/a" : (firstCrc == expectCrc ? "yes" : "no"))} (deterministic across measured iterations)");

    // An unanchored run (no checksum sidecar) is not verified against any external reference, so a
    // uniformly-wrong-but-deterministic replay would read as success. Refuse to exit 0 unless the
    // operator explicitly accepts that with --allow-unanchored.
    if (expectCrc == null && !allowUnanchored)
    {
        Console.Error.WriteLine(
            "UNVERIFIED: this run is not correctness-anchored (no checksum sidecar). " +
            "Record one with the viewer's --record-checksum flag, or pass --allow-unanchored to accept.");
        return 3;
    }

    Console.WriteLine($"SUCCESS: {iterations} measured iteration(s), crc={firstCrc} (deterministic{(expectCrc != null ? ", matches expected" : "")})");
    return 0;
}

Console.Error.WriteLine($"correctness: crc={firstCrc} match=no");
Console.Error.WriteLine("FAILURE: checksum mismatch");
return 1;
