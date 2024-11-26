#![doc = include_str!("../README.md")]
#![cfg_attr(not(feature = "std"), no_std)]

pub mod client_messages;
pub mod server_messages;

const IDRAC_MESSAGE_TYPE: u8 = 247;

const USER_NAME_LENGTH: usize = 256;
const IP_ADDR_LENGTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct PowerOption(pub u8);

impl PowerOption {
    pub const GRACEFUL_SHUTDOWN: Self = Self(0);
    pub const OFF_SYSTEM: Self = Self(1);
    pub const WARM_BOOT: Self = Self(2);
    pub const COLD_BOOT: Self = Self(3);
    pub const ON_SYSTEM: Self = Self(4);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct AccessMode(pub u8);

impl AccessMode {
    pub const FULL_ACCESS: Self = Self(0);
    pub const READ_ONLY_ACCESS: Self = Self(1);
    pub const DENY_ACCESS: Self = Self(2);
}
