use clap::Parser;
use ironvnc::connector::secret::Secret;
use shadow_rs::shadow;

shadow!(build);

#[derive(Parser, Debug)]
#[command(author, version, about, long_version = build::CLAP_LONG_VERSION)]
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

    /// Disable support for the Apple MVS encoding
    #[arg(long)]
    pub disable_mvs: bool,

    /// Disable support for the Zlib encoding
    #[arg(long)]
    pub disable_zlib: bool,

    /// Specify from which ARD display frame updates should come
    #[arg(long)]
    pub ard_display_id: Option<u32>,
}

impl Args {
    pub fn parse() -> Self {
        <Self as Parser>::parse()
    }
}
