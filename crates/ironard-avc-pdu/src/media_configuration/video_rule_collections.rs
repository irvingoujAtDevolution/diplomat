use alloc::vec::Vec;
use core::cmp::Ordering;

use ironvnc_core::{Error, ErrorContext, Map};

use crate::proto::VideoPayloadSettings;

struct VideoRuleMappingEntry {
    mask: u32,
    video_rule: VideoRule,
}

impl VideoRuleMappingEntry {
    const fn new(mask: u32, video_rule: VideoRule) -> Self {
        Self { mask, video_rule }
    }
}

/// Mapping from the video rule collections formats to the negotiated video rule.
const VIDEO_RULE_COLLECTION_FORMATS_TO_VIDEO_RULE_MAPPING: [VideoRuleMappingEntry; 23] = [
    VideoRuleMappingEntry::new(0x01, VideoRule::new(1024, 768, 30)),
    VideoRuleMappingEntry::new(0x02, VideoRule::new(1024, 768, 60)),
    VideoRuleMappingEntry::new(0x04, VideoRule::new(1136, 640, 30)),
    VideoRuleMappingEntry::new(0x08, VideoRule::new(1136, 640, 60)),
    VideoRuleMappingEntry::new(0x10, VideoRule::new(1334, 750, 30)),
    VideoRuleMappingEntry::new(0x20, VideoRule::new(1334, 750, 60)),
    VideoRuleMappingEntry::new(0x40, VideoRule::new(1664, 1248, 30)),
    VideoRuleMappingEntry::new(0x80, VideoRule::new(1664, 1248, 60)),
    VideoRuleMappingEntry::new(0x100, VideoRule::new(1920, 1080, 30)),
    VideoRuleMappingEntry::new(0x200, VideoRule::new(1920, 1080, 60)),
    VideoRuleMappingEntry::new(0x400, VideoRule::new(2208, 1242, 30)),
    VideoRuleMappingEntry::new(0x800, VideoRule::new(2208, 1242, 60)),
    VideoRuleMappingEntry::new(0x1000, VideoRule::new(2048, 1536, 30)),
    VideoRuleMappingEntry::new(0x2000, VideoRule::new(2048, 1536, 60)),
    VideoRuleMappingEntry::new(0x4000, VideoRule::new(1280, 720, 30)),
    VideoRuleMappingEntry::new(0x8000, VideoRule::new(1280, 720, 60)),
    VideoRuleMappingEntry::new(0x10000, VideoRule::new(1920, 896, 30)),
    VideoRuleMappingEntry::new(0x20000, VideoRule::new(1920, 896, 60)),
    VideoRuleMappingEntry::new(0x40000, VideoRule::new(2732, 2048, 60)),
    VideoRuleMappingEntry::new(0x40000, VideoRule::new(2388, 1668, 60)),
    VideoRuleMappingEntry::new(0x100000, VideoRule::new(2224, 1668, 60)),
    VideoRuleMappingEntry::new(0x200000, VideoRule::new(3072, 1728, 60)),
    VideoRuleMappingEntry::new(0x400000, VideoRule::new(3840, 2160, 60)),
];

/// Video rule.
#[derive(Debug, Clone, Copy)]
pub(crate) struct VideoRule {
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub payload: u32,
    pub priority: bool,
}

impl VideoRule {
    /// Create a new video rule with width, height and frame rate.
    const fn new(width: u32, height: u32, frame_rate: u32) -> Self {
        Self {
            width,
            height,
            frame_rate,
            payload: 0,
            priority: false,
        }
    }
}

/// Key for the video rules `Map`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct VideoRuleKey {
    pub payload: u32,
    pub transport_type: u32,
    pub encoding_type: u32,
}

/// Collections of video rules.
#[derive(Debug, Clone)]
pub(crate) struct VideoRuleCollections {
    pub rules: Map<VideoRuleKey, Vec<VideoRule>>,
    pub supported_payloads: Vec<u32>,
}

impl VideoRuleCollections {
    const PREFERRED_PAYLOAD: u32 = 100;

    /// Creates a new empty video rule collections instance.
    pub(crate) fn new() -> Self {
        Self {
            rules: Map::new(),
            supported_payloads: Vec::new(),
        }
    }

    /// Processes video payload collections and creates video rule collections.
    ///
    /// This function is intended to be used **only** with the video payload collections from `ScreenSettings`.
    /// `VideoSettings` use a different mapping between payloads and video rules.
    ///
    /// However, this is not an issue, because `Screen Sharing` uses only `ScreenSettings` in `NegotiatorMediaBlob`
    /// for video streams.
    pub(crate) fn process_video_rule_collection(&mut self, video_payload_collections: &[VideoPayloadSettings]) {
        for video_payload_settings in video_payload_collections {
            let payload = video_payload_settings.payload;

            self.supported_payloads.push(payload);

            for video_rule_collection in &video_payload_settings.video_rules_collections {
                let mut rules = Vec::new();

                let mut formats = video_rule_collection.formats;
                let preferred_format = video_rule_collection.preferred_format;

                for VideoRuleMappingEntry { mask, mut video_rule } in
                    VIDEO_RULE_COLLECTION_FORMATS_TO_VIDEO_RULE_MAPPING
                {
                    if formats & mask != 0 {
                        if preferred_format & mask != 0 {
                            video_rule.priority = true;
                        }
                        video_rule.payload = video_payload_settings.payload;

                        rules.push(video_rule);
                    }

                    formats &= !mask;
                }

                if rules.is_empty() {
                    continue;
                }

                rules.sort_by(|a, b| -> Ordering {
                    // In AVConference, the priority is not taken into account when comparing.
                    (a.width * a.height)
                        .cmp(&(b.width * b.height))
                        .then_with(|| a.frame_rate.cmp(&b.frame_rate))
                });

                rules.dedup_by(|a, b| -> bool {
                    a.width == b.width && a.height == b.height && a.frame_rate == b.frame_rate && a.payload == b.payload
                });

                let transport_type = if video_rule_collection.transport == 1 { 1 } else { 2 };
                let encoding_type = if video_rule_collection.operation == 1 { 2 } else { 1 };

                let key = VideoRuleKey {
                    payload,
                    transport_type,
                    encoding_type,
                };

                self.rules.insert(key, rules);
            }
        }
    }

    /// Finds and returns the best video rules from the video rule collections.
    ///
    /// INVARIANT: output array of rules is not empty.
    pub(crate) fn find_best_video_rules(&self) -> Result<&[VideoRule], Error> {
        if let Some(video_rules) = self.rules.get(&VideoRuleKey {
            payload: Self::PREFERRED_PAYLOAD,
            transport_type: 1,
            encoding_type: 2,
        }) {
            debug_assert!(!video_rules.is_empty());
            return Ok(video_rules);
        }

        for payload in &self.supported_payloads {
            if let Some(video_rules) = self.rules.get(&VideoRuleKey {
                payload: *payload,
                transport_type: 1,
                encoding_type: 2,
            }) {
                debug_assert!(!video_rules.is_empty());
                return Ok(video_rules);
            }
        }

        Err(Error::Other {
            context: ErrorContext::new("no valid video rules found"),
        })
    }
}
