use std::collections::HashSet;
use std::path::PathBuf;
use std::str::FromStr;

use clap::{Parser, Subcommand};
use ironvnc::core::{EncodingId, Secret};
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

    #[command(subcommand)]
    pub file_transfer: Option<FileTransferArgs>,

    /// Set the resolution quality.
    ///
    /// Possible values:
    /// low - ask server for scaled resolution.
    /// high - ask server for full resolution.
    #[arg(long, default_value = "high")]
    pub resolution_quality: ResolutionQuality,
}

#[derive(Debug, Subcommand)]
pub enum FileTransferArgs {
    /// File download options.
    ///
    /// Note: Only works with UltraVNC servers for now.
    Download {
        /// Path to a file on the remote machine to be downloaded.
        #[arg(long, requires = "save_to", value_name = "PATH")]
        path: PathBuf,
        /// Where to save the file specified in the `path` argument.
        #[arg(long, requires = "path", value_name = "PATH")]
        save_to: PathBuf,
        /// Transfer the specified file compressed.
        #[arg(long, requires = "path")]
        compression: bool,
    },
    /// File upload options.
    ///
    /// Note: Only works with UltraVNC servers for now.
    Upload {
        /// Path where to save files on the target system.
        #[arg(long, value_name = "PATH")]
        dst_path: PathBuf,
        /// Transfer files compressed.
        #[arg(long, requires = "dst_path")]
        compression: bool,
    },
    /// Lists files in a directory of the server.
    List {
        #[arg(long, value_name = "PATH")]
        /// Path to a directory on a server.
        ///
        /// If no `path` is specified - lists drives.
        path: Option<PathBuf>,
    },
    /// Delete a file on the remote system.
    ///
    /// Note: Only works with UltraVNC servers for now.
    DeleteFile {
        #[arg(long, value_name = "PATH")]
        path: PathBuf,
    },
    /// Creates a file on the remote system.
    ///
    /// Note: Only works with UltraVNC servers for now.
    CreateFolder {
        #[arg(long, value_name = "PATH")]
        path: PathBuf,
    },
    // Rename a file or a folder on the remote system.
    ///
    /// Note: Only works with UltraVNC servers for now.
    RenameItem {
        #[arg(long, value_name = "PATH")]
        /// Path to a file or folder to rename.
        path: PathBuf,
        #[arg(long, value_name = "PATH")]
        /// The new path for the item.
        new_path: PathBuf,
    },
}

impl Args {
    pub fn parse() -> Self {
        <Self as Parser>::parse()
    }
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
