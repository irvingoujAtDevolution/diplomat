use core::time::Duration;
use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use ironvnc::core::{PixelFormat, Secret};
use ironvnc::session::{DesktopSize, ResolutionQuality};
use ironvnc_cfg::{
    ArdQualityMode, ArdSessionTarget, EnabledEncodings, ParsedAccessMode, ParsedBootOption, ParsedPowerOption,
    parse_pixel_format,
};

#[derive(Parser, Debug)]
#[command(author, version, about)]
pub struct Args {
    /// Host of the target VNC server
    pub host: String,

    /// Port the target VNC server is listening to
    #[arg(short, long, default_value_t = 5900)]
    pub port: u16,

    /// Target server username
    #[arg(long)]
    pub username: Option<String>,

    /// Target server password
    #[arg(long)]
    pub password: Option<Secret<String>>,

    /// Send this UTF-8 string as a PCB v2 preconnection blob before the RFB handshake.
    #[arg(long)]
    pub preconnection_blob: Option<String>,

    /// Identifier to include in the PCB v2 preconnection PDU.
    #[arg(long, default_value_t = 0, requires = "preconnection_blob")]
    pub preconnection_id: u32,

    /// Disable Cursor pseudo-encoding support
    ///
    /// UltraVNC, TightVNC and ARD servers don't draw the cursor into the framebuffer when the
    /// Cursor pseudo-encoding is advertised. This results in faster updates as the server doesn't
    /// need to composite the cursor into the framebuffer.
    /// When this option is enabled, IronVNC doesn't send Cursor pseudo-encoding as a supported encoding type.
    #[arg(long)]
    pub disable_cursor: bool,

    /// Disable clipboard pseudo-encoding support
    #[arg(long)]
    pub disable_clipboard: bool,

    /// Disable extended clipboard pseudo-encoding support
    #[arg(long)]
    pub disable_extended_clipboard: bool,

    /// Genuine encoding types to advertise as supported to the server.
    ///
    /// At least one encoding should be specified.
    ///
    /// Note that the server may always send pixel data in raw encoding even if not specified explicitly.
    #[arg(long = "encodings", default_value_t = EnabledEncodings::default())]
    pub enabled_encodings: EnabledEncodings,

    /// Set the desired quality level from the JPEG encoder.
    ///
    /// The value must be between 0 and 9.
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..=9))]
    pub jpeg_quality: Option<u8>,

    /// Specify wheel speed. Allows to adjust wheel speed for mouse or touchpad.
    #[arg(long, default_value = "1.0")]
    pub wheel_speed_factor: f32,

    /// Set initial desktop size.
    /// The remote screen is resized accordingly.
    ///
    /// Note: It doesn't work for ARD.
    #[arg(long)]
    pub desktop_size: Option<DesktopSize>,

    /// Connect to UltraVNC virtual display with resolution specified in `desktop-size` argument.
    #[arg(long, requires = "desktop_size")]
    pub ultra_virtual_display: bool,

    /// Set the quality mode.
    ///
    /// Specific for ARD.
    ///
    /// Possible values:
    /// low - zlib black & white.
    /// medium - zlib grayscale.
    /// high - zlib 16-bit colors.
    /// full - zlib full colors.
    /// adaptive - Apple MVS codec.
    #[arg(long, default_value = "adaptive")]
    pub ard_quality_mode: ArdQualityMode,

    /// Request an ARD console or virtual-display session. This opts into ARD session selection.
    #[arg(long)]
    pub ard_session_target: Option<ArdSessionTarget>,

    /// Set the resolution quality.
    ///
    /// Possible values:
    /// low - ask server for scaled resolution.
    /// high - ask server for full resolution.
    #[arg(long, default_value = "high")]
    pub resolution_quality: ResolutionQuality,

    /// Request the desired framebuffer update pixel format.
    ///
    /// The format consists of 3 components: color order, color depths and endianness:
    /// - `Color order`: specifies the arrangement of color channels. Can be either "rgb" or "bgr".
    /// - `Color depths`: 3 integers representing the bit depths of each color channel, following the specified color order.
    /// - `Endianness`: specifies the byte order for multi-bytes pixels. Can be either "le" or "be".
    ///
    /// Example of a pixel format: "rgb888le".
    #[arg(long, value_parser = parse_pixel_format)]
    pub pixel_format: Option<PixelFormat>,

    /// Specify target VM.
    ///
    /// Specific for VMware Remote Console.
    #[arg(long = "vmid")]
    pub vmid: Option<String>,

    /// Specify whether to request a shared session when it is already in use.
    ///
    /// Specific for iDRAC.
    #[arg(long)]
    pub request_shared_session: bool,

    /// Specify the access mode granted when the other user requests a shared session.
    ///
    /// Possible values:
    /// full - grant full access.
    /// read - grant read-only access.
    /// deny - deny access.
    ///
    /// Specific for iDRAC.
    #[arg(long, value_parser = clap::value_parser!(ParsedAccessMode), default_value = "full")]
    pub sharing_approval_mode: ParsedAccessMode,

    #[command(subcommand)]
    pub idrac_command: Option<IDracCommand>,

    /// Force default for WebSocket port.
    ///
    /// Specific for iDRAC.
    #[arg(long)]
    pub force_ws_port: Option<bool>,

    /// Force 7th version of firmware.
    ///
    /// Specific for iDRAC.
    #[arg(long)]
    pub force_firmware_v7: Option<bool>,

    #[expect(
        rustdoc::invalid_html_tags,
        reason = "<COLORING> is a HTML tag, but it's an issue for Markdown rendering, not CLI output.\
         We prefer clearer CLI output. "
    )]
    /// Controls colored output.
    ///
    /// <COLORING> is one of:
    ///
    /// - `never`: never use color.
    ///
    /// - `always`: always use color (even if piped).
    ///
    /// - `auto` (default): use color when writing to a terminal that supports it.
    ///
    /// In `auto` mode, we honor environment variables:
    /// `NO_COLOR`: disables color; `FORCE_COLOR=0/1` disables/enables color.
    ///
    /// If none is set, color is enabled only for TTY outputs and when `TERM` is not `dumb`.
    #[arg(long = "color", default_value = "auto")]
    pub coloring: Coloring,

    /// Dump VNC session traffic to a file.
    ///
    /// Note: Only server-to-client traffic is recorded; data sent from the client
    /// to the server is not captured.
    #[arg(long)]
    pub record_traffic: Option<PathBuf>,

    /// Replay previously recorded server-to-client traffic from the specified file
    /// instead of connecting to a real server.
    #[arg(long, conflicts_with = "record_traffic")]
    pub replay_traffic: Option<PathBuf>,

    /// Write a JSON sidecar manifest capturing session-level state (protocol version, pixel
    /// format, framebuffer size, enabled encodings) to the specified file when the session is
    /// ignited.
    ///
    /// Used to replay or benchmark a recorded VNC session deterministically.
    #[arg(long)]
    pub record_manifest: Option<PathBuf>,

    /// Write a small JSON file containing a CRC32 over the final framebuffer's canonical RGB8 bytes
    /// (row-major, 3 bytes per pixel, no stride padding) to the specified file at session teardown.
    ///
    /// Used as the deterministic ground truth for benchmarking a recorded VNC session.
    #[arg(long)]
    pub record_checksum: Option<PathBuf>,

    /// Record the traffic dump + manifest + checksum into this directory under one auto-derived,
    /// descriptive base name (`<server>_<WxH>_<pixel-triplet>`, e.g. `Firefox_2560x1440_rgb888le`),
    /// so the three related files share a stem and recordings can be told apart at a glance.
    ///
    /// Mutually exclusive with the explicit `--record-traffic` / `--record-manifest` /
    /// `--record-checksum` paths. Direct (non-tunnel) connections only.
    #[arg(long, conflicts_with_all = ["record_traffic", "record_manifest", "record_checksum", "replay_traffic"])]
    pub record_dir: Option<PathBuf>,

    /// Gracefully end the active session after this many seconds.
    ///
    /// Intended for headless / scripted runs (e.g. benchmark corpus recording). When the timer
    /// fires, the main loop breaks and the normal teardown path runs — flushing any recording
    /// (`--record-traffic`) and writing the final-framebuffer checksum (`--record-checksum`).
    #[arg(long, value_parser = parse_exit_after_secs)]
    pub exit_after_secs: Option<Duration>,
}

/// Parses `--exit-after-secs`, rejecting values that cannot become a `Duration` up front. Without
/// this, `Duration::from_secs_f64` would panic on negative/NaN/infinite/overflowing input instead
/// of yielding a clean CLI error.
fn parse_exit_after_secs(s: &str) -> Result<Duration, String> {
    let value: f64 = s.parse().map_err(|e| format!("invalid number: {e}"))?;
    Duration::try_from_secs_f64(value).map_err(|_| "must be a finite, non-negative duration in range".to_owned())
}

#[cfg(test)]
mod tests {
    use core::time::Duration;

    use super::parse_exit_after_secs;

    #[test]
    fn parse_exit_after_secs_accepts_fractional_seconds() {
        assert_eq!(parse_exit_after_secs("1.5").unwrap(), Duration::from_millis(1500));
    }

    #[test]
    fn parse_exit_after_secs_rejects_values_that_would_panic() {
        assert!(parse_exit_after_secs("-1").is_err());
        assert!(parse_exit_after_secs("NaN").is_err());
        assert!(parse_exit_after_secs("inf").is_err());
        assert!(parse_exit_after_secs("1e30").is_err());
    }
}

#[derive(Subcommand, Debug)]
pub enum IDracCommand {
    /// Send `PowerOperation` message to the iDRAC server with the specified option.
    PowerOperation {
        /// Specify the power option.
        ///
        /// Possible values:
        /// - graceful-shutdown
        /// - off-system
        /// - warm-boot
        /// - cold-boot
        /// - on-system
        #[arg(long)]
        option: ParsedPowerOption,
    },
    /// Send `BootOperation` message to the iDRAC server with the specified option.
    BootOperation {
        /// Specify the boot option.
        ///
        /// Possible values:
        /// - normal
        /// - pxe
        /// - bios-setup
        /// - local-floppy
        /// - local-cd-dvd
        /// - hdd
        /// - virtual-floppy
        /// - virtual-cd-dvd-iso
        /// - local-sdcard
        /// - lifecycle-controller
        /// - bios-bootmanager
        /// - uefi-devicepath
        /// - uefi-http
        /// - virtual-network-file-one
        /// - virtual-network-file-two
        #[arg(long)]
        option: ParsedBootOption,
    },
    /// Send `VFlashBoot` message to the iDRAC server with the specified vflash id.
    VFlashBoot {
        /// Specify vflash id.
        #[arg(long)]
        id: String,
    },
    /// Send `UpdateStatistics` message to the iDRAC server with the specified state.
    UpdateStatistics {
        /// Specify state.
        #[arg(long)]
        state: bool,
    },
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum Coloring {
    Never,
    Always,
    Auto,
}
