use std::collections::HashSet;
use std::str::FromStr;

use anyhow::anyhow;
use clap::{Parser, Subcommand};
use ironvnc::core::{EncodingId, Secret};
use ironvnc::idrac_pdu::{AccessMode, BootOption, PowerOption};
use ironvnc::session::{DesktopSize, ResolutionQuality};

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
    #[arg(long = "encodings", default_value = "raw,zlib,mvs")]
    pub enabled_encodings: EnabledEncodings,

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

    /// Set the resolution quality.
    ///
    /// Possible values:
    /// low - ask server for scaled resolution.
    /// high - ask server for full resolution.
    #[arg(long, default_value = "high")]
    pub resolution_quality: ResolutionQuality,

    /// Specify target VM.
    ///
    /// Specific for VMware Remote Console.
    #[arg(long = "vmid")]
    pub vmid: Option<String>,

    /// Specify whether to request a shared session when it is already in use.
    ///
    /// Specific for iDRAC.
    #[arg(long, default_value = "true")]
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
}

impl Args {
    pub fn parse() -> Self {
        <Self as Parser>::parse()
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

#[derive(Clone)]
pub struct EnabledEncodings(pub HashSet<EncodingId>);

/// Genuine encoding supported by IronVNC viewer.
///
/// "Genuine" in opposition to "Pseudo".
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum GenuineEncoding {
    Raw,
    Zlib,
    Mvs,
    Hextile,
    Tight,
    JpegLow,
    JpegHigh,
    TightPng,
}

impl std::fmt::Display for EnabledEncodings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut names = self
            .0
            .iter()
            .map(|encoding| encoding.name().expect("no unknown encoding"));

        if let Some(first) = names.next() {
            write!(f, "{first}")?;
            names.try_for_each(|name| write!(f, ",{name}"))?;
        } else {
            write!(f, "(empty)")?;
        }

        Ok(())
    }
}

impl std::fmt::Debug for EnabledEncodings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{{{self}}}")
    }
}

impl FromStr for EnabledEncodings {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let set = s
            .split(',')
            .filter(|name| !name.is_empty())
            .map(|name| name.parse::<GenuineEncoding>().map(EncodingId::from))
            .collect::<Result<HashSet<_>, _>>()?;

        if set.is_empty() {
            anyhow::bail!("at least one encoding should be specified");
        }

        Ok(EnabledEncodings(set))
    }
}

impl FromStr for GenuineEncoding {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "raw" => Ok(Self::Raw),
            "zlib" => Ok(Self::Zlib),
            "hextile" => Ok(Self::Hextile),
            "mvs" => Ok(Self::Mvs),
            "tight" => Ok(Self::Tight),
            "jpeg-low" => Ok(Self::JpegLow),
            "jpeg-high" => Ok(Self::JpegHigh),
            "tight-png" => Ok(Self::TightPng),
            other => Err(anyhow::format_err!("unknown encoding name: {other}")),
        }
    }
}

impl From<GenuineEncoding> for EncodingId {
    fn from(value: GenuineEncoding) -> Self {
        match value {
            GenuineEncoding::Raw => EncodingId::RAW,
            GenuineEncoding::Zlib => EncodingId::ZLIB,
            GenuineEncoding::Hextile => EncodingId::HEXTILE,
            GenuineEncoding::Mvs => EncodingId::ARD_MVS,
            GenuineEncoding::Tight => EncodingId::TIGHT,
            GenuineEncoding::JpegHigh => EncodingId::JPEG_HIGH,
            GenuineEncoding::JpegLow => EncodingId::JPEG_LOW,
            GenuineEncoding::TightPng => EncodingId::TIGHT_PNG,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParsedAccessMode(pub AccessMode);

impl FromStr for ParsedAccessMode {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "full" => Ok(ParsedAccessMode(AccessMode::FULL_ACCESS)),
            "read" => Ok(ParsedAccessMode(AccessMode::READ_ONLY_ACCESS)),
            "deny" => Ok(ParsedAccessMode(AccessMode::DENY_ACCESS)),
            _ => Err(anyhow!("unknown access mode: {s}")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParsedPowerOption(pub PowerOption);

impl FromStr for ParsedPowerOption {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "graceful-shutdown" => Ok(ParsedPowerOption(PowerOption::GRACEFUL_SHUTDOWN)),
            "off-system" => Ok(ParsedPowerOption(PowerOption::OFF_SYSTEM)),
            "warm-boot" => Ok(ParsedPowerOption(PowerOption::WARM_BOOT)),
            "cold-boot" => Ok(ParsedPowerOption(PowerOption::COLD_BOOT)),
            "on-system" => Ok(ParsedPowerOption(PowerOption::ON_SYSTEM)),
            _ => Err(anyhow!("unknown power option: {s}")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParsedBootOption(pub BootOption);

impl FromStr for ParsedBootOption {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "normal" => Ok(ParsedBootOption(BootOption::NORMAL)),
            "pxe" => Ok(ParsedBootOption(BootOption::PXE)),
            "bios-setup" => Ok(ParsedBootOption(BootOption::BIOS_SETUP)),
            "local-floppy" => Ok(ParsedBootOption(BootOption::LOCAL_FLOPPY)),
            "local-cd-dvd" => Ok(ParsedBootOption(BootOption::LOCAL_CD_DVD)),
            "hdd" => Ok(ParsedBootOption(BootOption::HDD)),
            "virtual_floppy" => Ok(ParsedBootOption(BootOption::VIRTUAL_FLOPPY)),
            "virtual-cd-dvd-iso" => Ok(ParsedBootOption(BootOption::VIRTUAL_CD_DVD_ISO)),
            "local-sdcard" => Ok(ParsedBootOption(BootOption::LOCAL_SDCARD)),
            "lifecycle-controller" => Ok(ParsedBootOption(BootOption::LIFECYCLE_CONTROLLER)),
            "bios-bootmanager" => Ok(ParsedBootOption(BootOption::BIOS_BOOTMANAGER)),
            "uefi-devicepath" => Ok(ParsedBootOption(BootOption::UEFI_DEVICEPATH)),
            "uefi-http" => Ok(ParsedBootOption(BootOption::UEFI_HTTP)),
            "virtual-network-file-one" => Ok(ParsedBootOption(BootOption::VIRTUAL_NETWORK_FILE_ONE)),
            "virtual-network-file-two" => Ok(ParsedBootOption(BootOption::VIRTUAL_NETWORK_FILE_TWO)),
            _ => Err(anyhow!("unknown boot option: {s}")),
        }
    }
}
