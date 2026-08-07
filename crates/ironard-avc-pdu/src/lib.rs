#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

mod init;
mod media_configuration;
mod proto;
mod video;

pub use init::{
    ARD_AVC_KEY_SIZE, ArdAvc, ArdAvcHint, ArdAvcMediaStreamAnswer, ArdAvcMediaStreamAnswerFlags,
    ArdAvcServerMediaStreamError, ArdAvcServerSettings, ArdAvcSettingsResponse, ArdAvcSettingsResponseFlags,
    ArdAvcSettingsResponseHint, ArdAvcSettingsVideoFlags, OwnedArdAvc, OwnedArdAvcSettingsResponse,
};
pub use media_configuration::{
    BandwidthConfiguration, HdrModes, LocalConfiguration, MediaStreamConfiguration, StreamConfiguration, StreamType,
    TilesPerFrame, VideoStreamConfiguration,
};
pub use proto::{
    AudioSettings, BandwidthSetting, CallInfoBlob, MediaBlob, VideoPayloadSettings, VideoRuleCollection, VideoSettings,
};
use time::OffsetDateTime;
pub use video::*;

/// Size of the 4-byte big-endian AVCC length prefix written.
pub const AVCC_LENGTH_PREFIX_SIZE: usize = 4;
pub const NTP_UNIX_EPOCH_OFFSET: u64 = 0x83AA7E80;

/// Convert NTP time to Unix time.
///
/// It may return `None` if the NTP time is before the Unix epoch (January 1, 1970).
#[expect(clippy::as_conversions, reason = "cast is explicit")]
pub fn unix_time_from_ntp(t: u64) -> Option<OffsetDateTime> {
    let mut s = t >> 32;
    let mut f = t & 0xFFFFFFFF;
    f *= 1_000_000_000;
    f >>= 32;
    s = s.checked_sub(NTP_UNIX_EPOCH_OFFSET)?;
    let u = s * 1_000_000_000 + f;

    Some(
        OffsetDateTime::UNIX_EPOCH
            .checked_add(time::Duration::new(
                (u / 1_000_000_000) as i64,
                (u % 1_000_000_000) as i32,
            ))
            .unwrap_or(OffsetDateTime::UNIX_EPOCH),
    )
}

/// Convert time to NTP time.
///
/// It may return None, if the provided time is below [time::OffsetDateTime::UNIX_EPOCH] or
/// exceeds NTP timestamp.
#[expect(clippy::as_conversions, reason = "cast is explicit")]
pub fn ntp_time_from_unix(dt: OffsetDateTime) -> Option<u64> {
    let unix_time = dt - OffsetDateTime::UNIX_EPOCH;
    let unix_seconds = unix_time.whole_seconds();
    if unix_seconds < 0 {
        return None;
    }
    let ntp_seconds = unix_time.whole_seconds() as u64 + NTP_UNIX_EPOCH_OFFSET;
    if ntp_seconds > u64::from(u32::MAX) {
        return None;
    }
    let fractional = ((unix_time.subsec_nanoseconds() as u64) << 32) / 1_000_000_000;
    Some((ntp_seconds << 32) | fractional)
}
