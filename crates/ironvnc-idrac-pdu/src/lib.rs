#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]
extern crate alloc;

use core::fmt;

pub mod client_messages;
pub mod server_messages;

pub const IDRAC_MESSAGE_TYPE: u8 = 247;

const USER_NAME_LENGTH: usize = 256;
const CHAT_MESSAGE_LENGTH: usize = 512;
const IP_ADDR_LENGTH: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct PowerOption(pub u8);

impl PowerOption {
    pub const GRACEFUL_SHUTDOWN: Self = Self(0);
    pub const OFF_SYSTEM: Self = Self(1);
    pub const WARM_BOOT: Self = Self(2);
    pub const COLD_BOOT: Self = Self(3);
    pub const ON_SYSTEM: Self = Self(4);

    pub fn name(self) -> Option<&'static str> {
        match self {
            PowerOption::GRACEFUL_SHUTDOWN => Some("GRACEFUL_SHUTDOWN"),
            PowerOption::OFF_SYSTEM => Some("OFF_SYSTEM"),
            PowerOption::WARM_BOOT => Some("WARM_BOOT"),
            PowerOption::COLD_BOOT => Some("COLD_BOOT"),
            PowerOption::ON_SYSTEM => Some("ON_SYSTEM"),
            _ => None,
        }
    }
}

impl fmt::Debug for PowerOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{{{}}}", self.name().unwrap_or("UNKNOWN"), self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct BootOption(pub u8);

impl BootOption {
    pub const NORMAL: Self = Self(0);
    pub const PXE: Self = Self(1);
    pub const BIOS_SETUP: Self = Self(2);
    pub const LOCAL_FLOPPY: Self = Self(3);
    pub const LOCAL_CD_DVD: Self = Self(4);
    pub const HDD: Self = Self(5);
    pub const VIRTUAL_FLOPPY: Self = Self(6);
    pub const VIRTUAL_CD_DVD_ISO: Self = Self(7);
    pub const LOCAL_SDCARD: Self = Self(8);
    pub const LIFECYCLE_CONTROLLER: Self = Self(9);
    pub const BIOS_BOOTMANAGER: Self = Self(10);
    pub const UEFI_DEVICEPATH: Self = Self(11);
    pub const UEFI_HTTP: Self = Self(12);
    pub const VIRTUAL_NETWORK_FILE_ONE: Self = Self(13);
    pub const VIRTUAL_NETWORK_FILE_TWO: Self = Self(14);

    pub fn name(self) -> Option<&'static str> {
        match self {
            BootOption::NORMAL => Some("NORMAL"),
            BootOption::PXE => Some("PXE"),
            BootOption::BIOS_SETUP => Some("BIOS_SETUP"),
            BootOption::LOCAL_FLOPPY => Some("LOCAL_FLOPPY"),
            BootOption::LOCAL_CD_DVD => Some("LOCAL_CD_DVD"),
            BootOption::HDD => Some("HDD"),
            BootOption::VIRTUAL_FLOPPY => Some("VIRTUAL_FLOPPY"),
            BootOption::VIRTUAL_CD_DVD_ISO => Some("VIRTUAL_CD_DVD_ISO"),
            BootOption::LOCAL_SDCARD => Some("LOCAL_SDCARD"),
            BootOption::LIFECYCLE_CONTROLLER => Some("LIFECYCLE_CONTROLLER"),
            BootOption::BIOS_BOOTMANAGER => Some("BIOS_BOOTMANAGER"),
            BootOption::UEFI_DEVICEPATH => Some("UEFI_DEVICEPATH"),
            BootOption::UEFI_HTTP => Some("UEFI_HTTP"),
            BootOption::VIRTUAL_NETWORK_FILE_ONE => Some("VIRTUAL_NETWORK_FILE_ONE"),
            BootOption::VIRTUAL_NETWORK_FILE_TWO => Some("VIRTUAL_NETWORK_FILE_TWO"),
            _ => None,
        }
    }
}

impl fmt::Debug for BootOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{{{}}}", self.name().unwrap_or("UNKNOWN"), self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct AccessMode(pub u8);

impl AccessMode {
    pub const FULL_ACCESS: Self = Self(0);
    pub const READ_ONLY_ACCESS: Self = Self(1);
    pub const DENY_ACCESS: Self = Self(2);

    pub fn name(self) -> Option<&'static str> {
        match self {
            AccessMode::FULL_ACCESS => Some("FULL_ACCESS"),
            AccessMode::READ_ONLY_ACCESS => Some("READ_ONLY_ACCESS"),
            AccessMode::DENY_ACCESS => Some("DENY_ACCESS"),
            _ => None,
        }
    }
}

impl fmt::Debug for AccessMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{{{}}}", self.name().unwrap_or("UNKNOWN"), self.0)
    }
}
