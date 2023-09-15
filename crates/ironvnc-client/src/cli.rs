use std::fmt::Display;
use std::path::PathBuf;

use clap::builder::ValueParser;
use clap::Parser;
use ironvnc::connector::decoder::ImageEncoding;
use ironvnc::connector::secret::Secret;
use shadow_rs::shadow;

shadow!(build);

#[derive(Debug, Clone)]
pub struct Encodings(pub Vec<ImageEncoding>);

impl Display for Encodings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut encodings = self.0.iter().map(|encoding| <&str>::from(*encoding));
        let formatted = encodings.next().unwrap_or_default().to_owned();
        let formatted: String = encodings.fold(formatted, |mut formatted, encoding| {
            formatted.push(',');
            formatted.push_str(encoding);
            formatted
        });
        f.write_str(&formatted)
    }
}

fn parse_encodings(encodings: &str) -> Result<Encodings, clap::Error> {
    let mut parsed_encodings = Vec::new();

    for encoding in encodings.split(',').filter(|e| !e.is_empty()) {
        parsed_encodings.push(
            encoding
                .try_into()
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

    /// Target directory for the session frames
    #[arg(long, default_value = "frames")]
    pub frames_dir: PathBuf,

    /// Encoding types to use in graphical updates. At least one encoding should be specified.
    #[arg(
        long,
        default_value_t = Encodings(vec![ImageEncoding::Raw, ImageEncoding::Zlib]),
        value_parser = ValueParser::new(parse_encodings)
    )]
    pub encodings: Encodings,
}

impl Args {
    pub fn parse() -> Self {
        <Self as Parser>::parse()
    }
}
