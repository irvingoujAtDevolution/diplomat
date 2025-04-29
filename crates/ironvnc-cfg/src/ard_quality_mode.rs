use core::str::FromStr;

use anyhow::Error;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum ArdQualityMode {
    Low,
    Medium,
    High,
    Full,
    #[default]
    Adaptive,
}

impl FromStr for ArdQualityMode {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "low" => Ok(Self::Low),
            "medium" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            "full" => Ok(Self::Full),
            "adaptive" => Ok(Self::Adaptive),
            _ => Err(anyhow::anyhow!("unknown quality mode: {}", s)),
        }
    }
}
