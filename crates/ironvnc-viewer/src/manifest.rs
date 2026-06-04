//! Sidecar manifest writer.
//!
//! Captures session-level state at ignition time so that a recorded VNC session can later be
//! replayed or benchmarked deterministically. The manifest is a flat, pretty-printed JSON document
//! written next to a traffic recording.

use std::path::Path;

use anyhow::Context as _;
use ironvnc::core::{EncodingId, PixelFormat};
use serde::Serialize;

/// Serializable mirror of [`PixelFormat`].
///
/// `PixelFormat` lives in `ironvnc-core` and does not derive `Serialize`, so we mirror its fields
/// here rather than adding a `serde` dependency to the core type.
#[derive(Debug, Serialize)]
pub(crate) struct PixelFormatManifest {
    pub bits_per_pixel: u8,
    pub depth: u8,
    pub big_endian: bool,
    pub true_color: bool,
    pub red_max: u16,
    pub green_max: u16,
    pub blue_max: u16,
    pub red_shift: u8,
    pub green_shift: u8,
    pub blue_shift: u8,
}

impl From<&PixelFormat> for PixelFormatManifest {
    fn from(pf: &PixelFormat) -> Self {
        Self {
            bits_per_pixel: pf.bits_per_pixel.as_u8(),
            depth: pf.depth,
            big_endian: pf.big_endian,
            true_color: pf.true_color,
            red_max: pf.red_max,
            green_max: pf.green_max,
            blue_max: pf.blue_max,
            red_shift: pf.red_shift,
            green_shift: pf.green_shift,
            blue_shift: pf.blue_shift,
        }
    }
}

/// A single requested enabled encoding, captured as its numeric id and known name (if any).
#[derive(Debug, Serialize)]
pub(crate) struct EncodingManifest {
    pub id: i32,
    pub name: Option<&'static str>,
}

impl From<EncodingId> for EncodingManifest {
    fn from(id: EncodingId) -> Self {
        Self {
            id: id.as_i32(),
            name: id.name(),
        }
    }
}

/// Session-level state captured at ignition time.
#[derive(Debug, Serialize)]
pub(crate) struct SessionManifest {
    /// Negotiated RFB protocol version (e.g. `"003.008"`).
    pub protocol_version: String,
    /// Server-reported desktop name.
    pub server_name: String,
    /// Framebuffer width in pixels.
    pub framebuffer_width: usize,
    /// Framebuffer height in pixels.
    pub framebuffer_height: usize,
    /// Effective (negotiated) source pixel format of the current display.
    pub pixel_format: PixelFormatManifest,
    /// Whether a custom source pixel format was requested via options.
    pub source_pixel_format_requested: bool,
    /// Whether `SetPixelFormat` was permitted (gated by the enabled encoding set).
    pub allow_setting_pixel_format: bool,
    /// Requested resolution quality (e.g. `"High"`, `"Low"`).
    pub resolution_quality: String,
    /// The requested enabled-encoding *set*, sorted by numeric id for byte-reproducible output.
    ///
    /// Set-membership only: the replay harness uses it to reject captures whose encodings it cannot
    /// decode. It is **not** the wire-advertised preference order (the source is an unordered
    /// `HashSet`), and it is **not** the per-rectangle mix of encodings actually used during the
    /// session — neither of those is recorded here.
    pub enabled_encodings: Vec<EncodingManifest>,
    /// Whether the recorded traffic is wire-level replayable (plaintext VNC). False when the
    /// transport was upgraded (TLS VeNCrypt / RA2 / tunnel), which encrypts the recorded bytes.
    pub replayable: bool,
}

/// Serializes the manifest to pretty JSON and writes it to `path`.
pub(crate) fn write(path: &Path, manifest: &SessionManifest) -> anyhow::Result<()> {
    let json = serde_json::to_string_pretty(manifest).context("serialize session manifest")?;
    std::fs::write(path, json).with_context(|| format!("write session manifest to {}", path.display()))?;
    Ok(())
}

/// CRC32 over the final framebuffer's canonical RGB8 bytes, captured as record-time ground truth.
#[derive(Debug, Serialize)]
pub(crate) struct ChecksumManifest {
    /// CRC32 over the row-major RGB8 bytes, formatted as 8 lowercase hex digits.
    pub crc32: String,
}

/// Serializes the framebuffer checksum to pretty JSON and writes it to `path`.
pub(crate) fn write_checksum(path: &Path, crc: u32) -> anyhow::Result<()> {
    let manifest = ChecksumManifest {
        crc32: format!("{crc:08x}"),
    };
    let json = serde_json::to_string_pretty(&manifest).context("serialize framebuffer checksum")?;
    std::fs::write(path, json).with_context(|| format!("write framebuffer checksum to {}", path.display()))?;
    Ok(())
}

/// Derives a descriptive, filesystem-safe base name for a recording's output files, e.g.
/// `Firefox_2560x1440_rgb888le`. Built from the server name, framebuffer size, and the source pixel
/// format's colour order / per-channel bit depths / endianness, so related recordings can be told
/// apart without opening them (the `.vnc`, `.json`, and `.checksum.json` all share this base).
pub(crate) fn derive_base_name(server_name: &str, width: usize, height: usize, pf: &PixelFormat) -> String {
    format!("{}_{width}x{height}_{}", sanitize(server_name), pixel_triplet(pf))
}

/// Pixel-format triplet like `rgb888le`: colour order (channels by descending bit shift, so high
/// bits first), per-channel bit depths in that same order, then `le`/`be`.
fn pixel_triplet(pf: &PixelFormat) -> String {
    let mut channels = [
        ('r', pf.red_shift, pf.red_max),
        ('g', pf.green_shift, pf.green_max),
        ('b', pf.blue_shift, pf.blue_max),
    ];
    channels.sort_by_key(|c| core::cmp::Reverse(c.1));
    let order: String = channels.iter().map(|c| c.0).collect();
    let depths: String = channels.iter().map(|c| channel_bits(c.2).to_string()).collect();
    let endian = if pf.big_endian { "be" } else { "le" };
    format!("{order}{depths}{endian}")
}

/// Bit width implied by a channel max value (255 -> 8, 63 -> 6, 31 -> 5).
fn channel_bits(max: u16) -> u32 {
    u16::BITS - max.leading_zeros()
}

/// Makes `name` filesystem-safe: keeps alphanumerics, collapses any other run into a single `-`,
/// trims trailing `-`, and caps the length. A blank/empty result falls back to `vnc`.
fn sanitize(name: &str) -> String {
    let mut clean = String::new();
    let mut last_was_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            clean.push(ch);
            last_was_dash = false;
        } else if !clean.is_empty() && !last_was_dash {
            clean.push('-');
            last_was_dash = true;
        }
    }
    let capped: String = clean.trim_end_matches('-').chars().take(40).collect();
    if capped.is_empty() { "vnc".to_owned() } else { capped }
}
