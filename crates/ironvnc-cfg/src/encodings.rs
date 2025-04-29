#[cfg(target_arch = "wasm32")]
pub use alloc::collections::BTreeSet as Set;
use core::str::FromStr;
#[cfg(not(target_arch = "wasm32"))]
pub use std::collections::HashSet as Set;

use ironvnc_core::EncodingId;

#[derive(Clone)]
pub struct EnabledEncodings(pub Set<EncodingId>);

impl Default for EnabledEncodings {
    fn default() -> Self {
        EnabledEncodings(Set::from([EncodingId::RAW, EncodingId::ZLIB, EncodingId::ARD_MVS]))
    }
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
            .collect::<Result<Set<_>, _>>()?;

        if set.is_empty() {
            anyhow::bail!("at least one encoding should be specified");
        }

        Ok(EnabledEncodings(set))
    }
}

/// Genuine encoding supported by IronVNC.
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

impl FromStr for GenuineEncoding {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "raw" => Ok(Self::Raw),
            "zlib" => Ok(Self::Zlib),
            "mvs" => Ok(Self::Mvs),
            "hextile" => Ok(Self::Hextile),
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
