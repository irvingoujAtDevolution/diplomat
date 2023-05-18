use clap::Parser;
use ironvnc::session::secret::Secret;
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
}

impl Args {
    pub fn parse() -> Self {
        <Self as Parser>::parse()
    }
}
