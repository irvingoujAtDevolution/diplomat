use time::{Duration, OffsetDateTime};
use tracing::debug;

pub(crate) struct VideoPlayer {
    playback_client: PlaybackClient,
    is_first_frame_presented: bool,
    last_time_checked_no_video: OffsetDateTime,
    check_for_video_no_display_limit: Duration,
}

pub(crate) struct PlaybackClient {
    presentation_time: Duration,
    reference_rtp_timestamp: u32,
    reference_video_frame_time: Duration,
    is_timings_initialized: bool,

    last_frame_presentation_time: Duration,
    last_frame_video_frame_time: Duration,
    last_frame_rtp_timestamp: u32,

    last_time_showed_frame: OffsetDateTime,
}

impl VideoPlayer {
    pub(crate) fn new() -> Self {
        Self {
            playback_client: Default::default(),
            is_first_frame_presented: false,
            last_time_checked_no_video: OffsetDateTime::UNIX_EPOCH,
            check_for_video_no_display_limit: Duration::seconds(5),
        }
    }

    pub(crate) fn get_presentation_time(
        &mut self,
        scheduled_frame_timestamp: u32,
        video_frame_time: Duration,
        _delay_offset: Duration, // TODO: Apply when audio sync / jitter logic is implemented.
    ) -> Duration {
        // The logic is extracted from _VCVideoPlayer_GetPresentationTime.
        // The original logic is more complex, but it doesn't seem that we need to implement it fully
        // at least until we have audio to sync with.

        let presentation_time = if self.playback_client.is_timings_initialized {
            if self.is_first_frame_presented {
                self.playback_client.last_frame_presentation_time + video_frame_time
                    - self.playback_client.last_frame_video_frame_time
            } else {
                if scheduled_frame_timestamp == self.playback_client.reference_rtp_timestamp {
                    self.playback_client.presentation_time
                } else {
                    self.playback_client.presentation_time + video_frame_time
                        - self.playback_client.reference_video_frame_time
                }
            }
        } else {
            if self.playback_client.presentation_time == Duration::ZERO {
                self.playback_client.reference_rtp_timestamp = scheduled_frame_timestamp;
            }

            self.playback_client.is_timings_initialized = true;
            self.playback_client.reference_video_frame_time = video_frame_time;

            self.playback_client.presentation_time
        };

        let duration = if self.playback_client.is_timings_initialized {
            video_frame_time - self.playback_client.last_frame_presentation_time
        } else {
            Duration::ZERO
        };
        debug!(presentation_time = ?presentation_time.as_seconds_f64(),
            rtp_timestamp = scheduled_frame_timestamp,
            video_frame_time = video_frame_time.as_seconds_f64(),
            delay_offset = ?_delay_offset.as_seconds_f64(),
            last_frame_presentation_time = ?self.playback_client.last_frame_presentation_time.as_seconds_f64(),
            duration = ?duration.as_seconds_f64(),
            last_frame_video_frame_time = ?self.playback_client.last_frame_video_frame_time.as_seconds_f64(),
            "Player timings stats"
        );

        presentation_time
    }

    pub(crate) fn update_timings_stats(
        &mut self,
        presentation_time: Duration,
        scheduled_frame_timestamp: u32,
        video_frame_time_in_seconds: Duration,
    ) {
        self.playback_client.last_frame_presentation_time = presentation_time;
        self.playback_client.last_frame_video_frame_time = video_frame_time_in_seconds;
        self.playback_client.last_frame_rtp_timestamp = scheduled_frame_timestamp;
    }

    pub(crate) fn check_for_no_video_displayed_timeout(&mut self, time_called: OffsetDateTime) -> Duration {
        if !self.is_first_frame_presented {
            return Duration::ZERO;
        }

        if time_called - self.last_time_checked_no_video >= self.check_for_video_no_display_limit {
            let time_without_video = time_called - self.playback_client.last_time_showed_frame;
            if time_without_video > self.check_for_video_no_display_limit {
                self.last_time_checked_no_video = time_called;
                return time_without_video;
            }
        }

        Duration::ZERO
    }

    pub(crate) fn shown_frame(&mut self, when: OffsetDateTime) {
        self.playback_client.last_time_showed_frame = when;
        self.is_first_frame_presented = true;
    }
}

impl Default for PlaybackClient {
    fn default() -> Self {
        Self {
            presentation_time: Duration::ZERO,
            reference_rtp_timestamp: 0,
            reference_video_frame_time: Default::default(),
            is_timings_initialized: false,
            last_frame_presentation_time: Default::default(),
            last_frame_video_frame_time: Default::default(),
            last_frame_rtp_timestamp: 0,
            last_time_showed_frame: OffsetDateTime::UNIX_EPOCH,
        }
    }
}
