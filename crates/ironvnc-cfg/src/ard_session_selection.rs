use core::str::FromStr;

use anyhow::Error;

/// The ARD session target requested after authentication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArdSessionTarget {
    Console,
    VirtualDisplay,
}

impl FromStr for ArdSessionTarget {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "console" => Ok(Self::Console),
            "virtual" | "virtual-display" => Ok(Self::VirtualDisplay),
            _ => Err(anyhow::anyhow!("unknown ARD session target: {value}")),
        }
    }
}

/// Opt-in configuration for ARD's post-`ServerInit` session-selection exchange.
///
/// The default IronVNC client intentionally does not advertise selection. Constructing this value
/// and using [`ArdSessionSelectingClientInitCreator`](crate::ArdSessionSelectingClientInitCreator)
/// is therefore required to enable it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArdSessionSelection {
    pub target: ArdSessionTarget,
    pub computer_name: [u8; 64],
}

impl ArdSessionSelection {
    pub const fn new(target: ArdSessionTarget) -> Self {
        Self {
            target,
            computer_name: [0; 64],
        }
    }

    /// Sets the client computer name sent in the ARD request.
    ///
    /// ARD reserves exactly 64 bytes for this field, so names longer than that are rejected instead
    /// of being silently truncated.
    pub fn with_computer_name(mut self, computer_name: &str) -> Result<Self, Error> {
        if computer_name.len() > self.computer_name.len() {
            return Err(anyhow::anyhow!("ARD computer name exceeds 64 bytes"));
        }
        self.computer_name[..computer_name.len()].copy_from_slice(computer_name.as_bytes());
        Ok(self)
    }
}
