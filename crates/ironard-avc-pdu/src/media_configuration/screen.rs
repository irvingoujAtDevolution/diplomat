use alloc::string::String;
use alloc::vec::Vec;

use bitflags::bitflags;
use ironvnc_core::{Error, ErrorContext, Map};

use crate::media_configuration::video_rule_collections::VideoRuleCollections;
use crate::media_configuration::{LocalConfiguration, TilesPerFrame};
use crate::proto::{VideoPayloadSettings, VideoSettings};

struct PixelFormatMappingEntry {
    mask: u32,
    pixel_format: u32,
}

impl PixelFormatMappingEntry {
    const fn new(mask: u32, pixel_format: u32) -> Self {
        Self { mask, pixel_format }
    }
}

/// Mapping from the pixel format bitmap to the pixel format.
const PIXEL_FORMAT_BITMAP_TO_PIXEL_FORMAT_MAPPING: [PixelFormatMappingEntry; 6] = [
    PixelFormatMappingEntry::new(0x01, 875704422),
    PixelFormatMappingEntry::new(0x02, 875704438),
    PixelFormatMappingEntry::new(0x04, 2016686640),
    PixelFormatMappingEntry::new(0x08, 875836518),
    PixelFormatMappingEntry::new(0x10, 875836534),
    PixelFormatMappingEntry::new(0x20, 2019963956),
];

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    /// Possible HDR modes.
    pub struct HdrModes: u8 {
        const MODE_1 = 1;
        const MODE_2 = 1 << 1;
        const MODE_3 = 1 << 2;
        const MODE_4 = 1 << 3;
    }
}

impl Default for HdrModes {
    fn default() -> Self {
        Self::MODE_1
    }
}

/// Screen configuration for video stream.
#[expect(unused)]
pub(crate) struct ScreenConfiguration {
    pub rtp_ssrc: u32,
    pub is_rtcpfb_enabled: bool,
    pub custom_video_height: u32,
    pub custom_video_width: u32,
    pub tiles_per_frame: TilesPerFrame,
    pub ltrp_enabled: bool,
    pub fec_enabled: bool,
    pub rtx_enabled: bool,
    pub black_frame_on_clear_screen_enabled: bool,
    pub pixel_formats: Vec<u32>,
    pub hdr_modes: HdrModes,
    pub parameter_sets: Map<u32, u32>,
    pub feature_strings: Map<u32, String>,
    pub video_rule_collections: VideoRuleCollections,
    pub is_supported: bool,
}

impl ScreenConfiguration {
    /// Generates a screen configuration from provided screen settings and local configuration.
    pub(crate) fn setup_screen(
        screen_settings: &VideoSettings,
        local_config: LocalConfiguration,
    ) -> Result<Self, Error> {
        let rtp_ssrc = screen_settings.rtp_ssrc;
        let is_rtcpfb_enabled = screen_settings.allow_rtcpfb;
        let custom_video_height = screen_settings.custom_video_height.unwrap_or(0);
        let custom_video_width = screen_settings.custom_video_width.unwrap_or(0);
        let tiles_per_frame = screen_settings
            .tiles_per_frame
            .map(TilesPerFrame::new)
            .transpose()?
            .unwrap_or(local_config.tiles_per_frame);
        let ltrp_enabled = screen_settings.ltrp_enabled;
        let fec_enabled = screen_settings.fec_enabled.unwrap_or(local_config.fec_enabled);
        let rtx_enabled = screen_settings.rtx_enabled.unwrap_or(local_config.rtx_enabled);
        let black_frame_on_clear_screen_enabled = screen_settings
            .black_frame_on_clear_screen_enabled
            .unwrap_or(local_config.black_frame_on_clear_screen_enabled);

        let pixel_formats = Self::process_pixel_formats(screen_settings.pixel_formats);
        let hdr_modes =
            HdrModes::from_bits_truncate(u8::try_from(screen_settings.hdr_modes_supported & 0xF).expect("never fails"));
        let parameter_sets = Self::process_parameter_sets(&screen_settings.video_payload_collections)?;

        let mut is_supported = false;
        let mut feature_strings = Map::new();
        let mut video_rule_collections = VideoRuleCollections::new();

        if !parameter_sets.is_empty() {
            for video_payload_settings in &screen_settings.video_payload_collections {
                let feature_string = video_payload_settings.feature_string.clone();
                let payload = video_payload_settings.payload;

                feature_strings.insert(payload, feature_string);
            }

            video_rule_collections.process_video_rule_collection(&screen_settings.video_payload_collections);

            is_supported = true;
        }

        Ok(Self {
            rtp_ssrc,
            is_rtcpfb_enabled,
            custom_video_height,
            custom_video_width,
            tiles_per_frame,
            ltrp_enabled,
            fec_enabled,
            rtx_enabled,
            black_frame_on_clear_screen_enabled,
            pixel_formats,
            hdr_modes,
            parameter_sets,
            feature_strings,
            video_rule_collections,
            is_supported,
        })
    }

    /// Converts pixel formats bitmap into a vector of supported pixel formats.
    fn process_pixel_formats(pixel_formats_bitmap: u32) -> Vec<u32> {
        let mut pixel_formats = Vec::new();

        for PixelFormatMappingEntry { mask, pixel_format } in PIXEL_FORMAT_BITMAP_TO_PIXEL_FORMAT_MAPPING {
            if pixel_formats_bitmap & mask != 0 {
                pixel_formats.push(pixel_format);
            }
        }

        pixel_formats
    }

    /// Obtains parameter sets from the video payload collections.
    fn process_parameter_sets(video_payload_collections: &[VideoPayloadSettings]) -> Result<Map<u32, u32>, Error> {
        let mut parameter_sets = Map::new();

        for video_payload_settings in video_payload_collections {
            let parameter_set = video_payload_settings.parameter_set;

            let parameter_set = parameter_set & 0xF;

            if parameter_set == 0 {
                return Err(Error::Other {
                    context: ErrorContext::new("failed to set screen parameter set"),
                });
            }

            let payload = video_payload_settings.payload;
            parameter_sets.insert(payload, parameter_set);
        }

        Ok(parameter_sets)
    }
}
