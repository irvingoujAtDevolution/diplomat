using System.IO;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Text.RegularExpressions;

namespace Devolutions.IronVnc.ReplayBench;

/// <summary>
/// The checksum sidecar written by the Rust viewer (`--record-checksum`). It carries the CRC32 of
/// the FINAL framebuffer (post-resize), which the harness uses as the correctness anchor so a run is
/// verified against an external reference rather than only itself. Shape: {"crc32":"2a4f63a8"}.
/// </summary>
public sealed class ChecksumSidecar
{
    [JsonPropertyName("crc32")] public string Crc32 { get; set; } = "";

    /// <summary>
    /// Loads the sidecar at <paramref name="path"/>, or returns null if the file does not exist.
    /// Throws with a clear message on a malformed file — a present-but-broken sidecar is a real error,
    /// not an "anchor absent" case.
    /// </summary>
    public static ChecksumSidecar? TryLoad(string path)
    {
        if (!File.Exists(path))
        {
            return null;
        }

        var json = File.ReadAllText(path);
        var result = JsonSerializer.Deserialize<ChecksumSidecar>(json)
            ?? throw new InvalidDataException($"checksum sidecar {path} deserialized to null");

        // A present-but-corrupt anchor must fail loudly: validate the fields the harness relies on.
        if (!Regex.IsMatch(result.Crc32, "^[0-9a-fA-F]{8}$"))
        {
            throw new InvalidDataException($"checksum sidecar {path}: invalid crc32 '{result.Crc32}'");
        }

        result.Crc32 = result.Crc32.ToLowerInvariant();
        return result;
    }

    /// <summary>Default sidecar path for a capture: replace the capture extension with ".checksum.json".</summary>
    public static string DefaultPathFor(string capturePath) => Path.ChangeExtension(capturePath, ".checksum.json");
}
