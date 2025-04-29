use core::str::FromStr;

use anyhow::anyhow;
use ironvnc_idrac_pdu::{AccessMode, BootOption, PowerOption};

#[derive(Debug, Clone)]
pub struct ParsedAccessMode(pub AccessMode);

impl FromStr for ParsedAccessMode {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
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
        match s.to_ascii_lowercase().as_str() {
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
        match s.to_ascii_lowercase().as_str() {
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
