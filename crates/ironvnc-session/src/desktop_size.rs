use core::str::FromStr;

use anyhow::Context as _;

use crate::SessionAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetDesktopSizeAction {
    pub width: u16,
    pub height: u16,
    pub flags: u32,
}

impl SessionAction for SetDesktopSizeAction {}

#[derive(Copy, Clone, Debug)]
pub struct DesktopSize {
    pub width: u16,
    pub height: u16,
}

impl FromStr for DesktopSize {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut values = s.split('x').map(|val| val.parse::<u16>());

        Ok(DesktopSize {
            width: values
                .next()
                .context("width is missed")?
                .context("failed to parse width")?,
            height: values
                .next()
                .context("height is missed")?
                .context("failed to parse width")?,
        })
    }
}
