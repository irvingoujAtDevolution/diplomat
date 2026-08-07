use alloc::vec::Vec;

use crate::proto::BandwidthSetting;

#[derive(Clone, Copy)]
struct BandwidthConfigurationMappingEntry {
    mask: u32,
    arbiter_mode: Option<u32>,
    connection_type: u32,
}

impl BandwidthConfigurationMappingEntry {
    const fn new(mask: u32, arbiter_mode: Option<u32>, connection_type: u32) -> Self {
        Self {
            mask,
            arbiter_mode,
            connection_type,
        }
    }
}

/// Mapping from the bandwidth configuration bitmap to the negotiated bandwidth configuration.
const BANDWIDTH_CONFIGURATION_MAPPING: [BandwidthConfigurationMappingEntry; 12] = [
    BandwidthConfigurationMappingEntry::new(0x01, None, 3),
    BandwidthConfigurationMappingEntry::new(0x02, None, 2),
    BandwidthConfigurationMappingEntry::new(0x04, Some(1), 3),
    BandwidthConfigurationMappingEntry::new(0x08, Some(1), 2),
    BandwidthConfigurationMappingEntry::new(0x10, Some(3), 3),
    BandwidthConfigurationMappingEntry::new(0x20, Some(3), 2),
    BandwidthConfigurationMappingEntry::new(0x40, Some(1), 1),
    BandwidthConfigurationMappingEntry::new(0x80, Some(3), 1),
    BandwidthConfigurationMappingEntry::new(0x100, None, 1),
    BandwidthConfigurationMappingEntry::new(0x200, Some(1), 0),
    BandwidthConfigurationMappingEntry::new(0x400, Some(3), 0),
    BandwidthConfigurationMappingEntry::new(0x800, None, 0),
];

/// Mapping from the bandwidth configuration extension bitmap to the negotiated bandwidth configuration.
const BANDWIDTH_CONFIGURATION_EXTENSION_MAPPING: [BandwidthConfigurationMappingEntry; 9] = [
    BandwidthConfigurationMappingEntry::new(0x1000, Some(4), 4),
    BandwidthConfigurationMappingEntry::new(0x1000, Some(5), 4),
    BandwidthConfigurationMappingEntry::new(0x2000, Some(4), 5),
    BandwidthConfigurationMappingEntry::new(0x2000, Some(5), 5),
    BandwidthConfigurationMappingEntry::new(0x4000, Some(1), 6),
    BandwidthConfigurationMappingEntry::new(0x8000, Some(6), 4),
    BandwidthConfigurationMappingEntry::new(0x10000, Some(6), 5),
    BandwidthConfigurationMappingEntry::new(0x20000, Some(7), 3),
    BandwidthConfigurationMappingEntry::new(0x40000, Some(5), 7),
];

/// Bandwidth configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BandwidthConfiguration {
    pub arbiter_mode: u32,
    pub connection_type: u32,
    pub max_bandwidth: u32,
    pub is_default_mode: bool,
}

impl BandwidthConfiguration {
    /// Creates a new bandwidth configuration from `arbiter_mode`, `connection_type` and `max_bandwidth`.
    fn new(arbiter_mode: Option<u32>, connection_type: u32, max_bandwidth: u32) -> Self {
        let (arbiter_mode, is_default_mode) = match arbiter_mode {
            Some(arbiter_mode) => (arbiter_mode, false),
            None => (0, true),
        };

        Self {
            arbiter_mode,
            is_default_mode,
            connection_type,
            max_bandwidth,
        }
    }
}

/// Creates new bandwidth configurations from the bandwidth settings.
pub(crate) fn new_bandwidth_configurations(bandwidth_settings: &[BandwidthSetting]) -> Vec<BandwidthConfiguration> {
    let mut bandwidth_configurations = Vec::new();

    for bandwidth_setting in bandwidth_settings {
        for BandwidthConfigurationMappingEntry {
            mask,
            arbiter_mode,
            connection_type,
        } in BANDWIDTH_CONFIGURATION_MAPPING
        {
            if bandwidth_setting.configuration & mask != 0 {
                bandwidth_configurations.push(BandwidthConfiguration::new(
                    arbiter_mode,
                    connection_type,
                    bandwidth_setting.max_bandwidth,
                ));
            }
        }

        let configuration_extension = bandwidth_setting.configuration_extension.unwrap_or(0);
        if configuration_extension == 0 {
            continue;
        }

        for BandwidthConfigurationMappingEntry {
            mask,
            arbiter_mode,
            connection_type,
        } in BANDWIDTH_CONFIGURATION_EXTENSION_MAPPING
        {
            if configuration_extension & mask != 0 {
                bandwidth_configurations.push(BandwidthConfiguration::new(
                    arbiter_mode,
                    connection_type,
                    bandwidth_setting.max_bandwidth,
                ));
            }
        }
    }

    bandwidth_configurations
}
