using System.Collections.Generic;
using System.IO;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Devolutions.IronVnc.ReplayBench;

/// <summary>
/// The sidecar session manifest written by the Rust viewer (`--record-manifest`). It carries the
/// session-level state negotiated at record time. The replay harness reads it to (a) seed the
/// requested desktop size from the recorded framebuffer dimensions, and (b) refuse to replay
/// captures whose decode it cannot faithfully reproduce (e.g. a custom source pixel format the FFI
/// SessionBuilder cannot set).
/// </summary>
public sealed class Manifest
{
    [JsonPropertyName("protocol_version")] public string? ProtocolVersion { get; set; }
    [JsonPropertyName("server_name")] public string? ServerName { get; set; }
    [JsonPropertyName("framebuffer_width")] public uint FramebufferWidth { get; set; }
    [JsonPropertyName("framebuffer_height")] public uint FramebufferHeight { get; set; }

    /// <summary>Whether the recording requested a custom source pixel format (SetPixelFormat).</summary>
    [JsonPropertyName("source_pixel_format_requested")] public bool SourcePixelFormatRequested { get; set; }

    [JsonPropertyName("allow_setting_pixel_format")] public bool AllowSettingPixelFormat { get; set; }
    [JsonPropertyName("resolution_quality")] public string? ResolutionQuality { get; set; }
    [JsonPropertyName("enabled_encodings")] public List<EncodingEntry> EnabledEncodings { get; set; } = new();

    /// <summary>
    /// Whether the recorded traffic is wire-level replayable (plaintext VNC). False when the recording
    /// was made over an upgraded transport (TLS VeNCrypt / RA2 / tunnel) and is therefore encrypted.
    /// Defaults to true so manifests predating this field (which were plaintext captures) still replay.
    /// </summary>
    [JsonPropertyName("replayable")] public bool Replayable { get; set; } = true;

    public sealed class EncodingEntry
    {
        [JsonPropertyName("id")] public int Id { get; set; }
        [JsonPropertyName("name")] public string? Name { get; set; }
    }

    /// <summary>
    /// Encoding IDs the .NET harness can actually decode, i.e. the fixed set the FFI SessionBuilder
    /// negotiates. Mirrors DotnetEncodingSet in ffi/src/session/builder.rs; update both together.
    /// A capture using any encoding outside this set (Tight, TightPng, Zlib variants, VMware,
    /// JPEG-quality, ...) would fail to decode or produce an unusable run.
    /// </summary>
    public static readonly HashSet<int> SupportedEncodingIds = new()
    {
        0,            // Raw
        1,            // CopyRect
        5,            // Hextile
        6,            // Zlib
        1011,         // ArdMvs
        -239,         // Cursor
        -308,         // ExtendedDesktopSize
        -1063131698,  // ExtendedClipboard
        -223,         // DesktopSize
        -313,         // ContinuousUpdates
        -312,         // Fence
        -307,         // DesktopName
        -224,         // LastRect
        1100,         // ArdCursorPosition
        1101,         // ArdDisplayInfo
        1104,         // ArdCursorImageAlpha
        1105,         // ArdDisplayInfo2
    };

    /// <summary>Enabled encodings whose Id is outside <see cref="SupportedEncodingIds"/>.</summary>
    public List<EncodingEntry> UnsupportedEncodings()
    {
        var unsupported = new List<EncodingEntry>();
        foreach (var e in EnabledEncodings)
        {
            if (!SupportedEncodingIds.Contains(e.Id))
            {
                unsupported.Add(e);
            }
        }

        return unsupported;
    }

    /// <summary>
    /// Loads a manifest from <paramref name="path"/>. Throws with a clear message on missing/invalid
    /// file — a benchmark without its session manifest cannot be trusted, so we fail rather than guess.
    /// </summary>
    public static Manifest Load(string path)
    {
        if (!File.Exists(path))
        {
            throw new FileNotFoundException(
                $"session manifest not found: {path}. Record one with the viewer's --record-manifest flag, " +
                "or pass --manifest <path> / --no-manifest to override.");
        }

        var json = File.ReadAllText(path);
        var manifest = JsonSerializer.Deserialize<Manifest>(json)
            ?? throw new InvalidDataException($"session manifest {path} deserialized to null");
        return manifest;
    }

    /// <summary>Default sidecar path for a capture: replace the capture extension with ".json".</summary>
    public static string DefaultPathFor(string capturePath) => Path.ChangeExtension(capturePath, ".json");

    /// <summary>Human-readable encoding list for logging.</summary>
    public string EncodingsSummary()
    {
        var names = new List<string>();
        foreach (var e in EnabledEncodings)
        {
            names.Add(e.Name ?? e.Id.ToString());
        }

        return names.Count == 0 ? "(none)" : string.Join(", ", names);
    }
}
