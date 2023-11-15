use std::collections::HashSet;

use clap::builder::ValueParser;
use clap::Parser;
use ironvnc::connector::decoder::ImageEncoding;
use ironvnc::connector::secret::Secret;
use shadow_rs::shadow;

shadow!(build);

#[derive(Clone)]
pub struct Encodings(pub HashSet<ImageEncoding>);

impl Default for Encodings {
    fn default() -> Self {
        let inner = [ImageEncoding::Raw, ImageEncoding::Zlib].into_iter().collect();
        Self(inner)
    }
}

impl std::fmt::Display for Encodings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut names = self.0.iter().map(|encoding| encoding.name());

        if let Some(first) = names.next() {
            write!(f, "{first}")?;
            names.try_for_each(|name| write!(f, ",{name}"))?;
        } else {
            write!(f, "(empty)")?;
        }

        Ok(())
    }
}

impl std::fmt::Debug for Encodings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{{{self}}}")
    }
}

fn parse_encodings(encodings: &str) -> Result<Encodings, clap::Error> {
    let mut parsed_encodings = HashSet::new();

    for encoding in encodings.split(',').filter(|e| !e.is_empty()) {
        parsed_encodings.insert(
            encoding
                .parse()
                .map_err(|_| clap::Error::new(clap::error::ErrorKind::InvalidValue))?,
        );
    }

    if parsed_encodings.is_empty() {
        return Err(clap::Error::new(clap::error::ErrorKind::InvalidValue));
    }

    Ok(Encodings(parsed_encodings))
}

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

    /// Encoding types to use in graphical updates. At least one encoding should be specified.
    #[arg(
        long,
        default_value_t = Encodings::default(),
        value_parser = ValueParser::new(parse_encodings)
    )]
    pub encodings: Encodings,

    /// Disable Cursor pseudo-encoding support
    ///
    /// UltraVNC, TightVNC and ARD servers don't draw the cursor into the framebuffer when the
    /// Cursor pseudo-encoding is advertised. This results in faster updates as the server doesn't
    /// need to composite the cursor into the framebuffer.
    /// When this option is enabled, IronVNC doesn't send Cursor pseudo-encoding as a supported encoding type.
    #[arg(long, default_value_t = false)]
    pub disable_cursor: bool,

    /// Specify from which ARD display frame updates should come
    #[arg(long)]
    pub ard_display_id: Option<u32>,
}

impl Args {
    pub fn parse() -> Self {
        <Self as Parser>::parse()
    }
}
