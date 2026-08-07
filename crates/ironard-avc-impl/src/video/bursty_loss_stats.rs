use time::OffsetDateTime;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct BurstyLossStatistics {
    /// In AVConference, this field is a `u32`, where `u32::MAX` serves as a sentinel to mark
    /// processed statistics entries, while all other values fit into `u16`.
    /// We instead use `Option<u16>`, where `None` indicates that this entry has been processed,
    /// and `Some(seq)` stores the frame sequence number.
    pub frame_sequence_number: Option<u16>,
    pub packet_timestamp: u32,
    pub size: u16,
    pub max_video_packets_lost_per_frame: u16,
    pub group_size: u16,
    pub loss: u16,
    pub max_burst_end_marker: u16,
    pub is_recovered: bool,
    pub packet_arrival_time: OffsetDateTime,
    pub history: [BurstyLossStatisticHistoryEntry; 128],
}

impl BurstyLossStatistics {
    pub fn is_processed(&self) -> bool {
        self.frame_sequence_number.is_none()
    }

    pub fn mark_as_processed(&mut self) {
        self.frame_sequence_number = None;
    }
}

impl Default for BurstyLossStatistics {
    fn default() -> Self {
        Self {
            frame_sequence_number: None,
            packet_timestamp: 0,
            size: 0,
            max_video_packets_lost_per_frame: 0,
            group_size: 0,
            loss: 0,
            max_burst_end_marker: 0,
            is_recovered: false,
            packet_arrival_time: OffsetDateTime::UNIX_EPOCH,
            history: [BurstyLossStatisticHistoryEntry::default(); 128],
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct BurstyLossStatisticHistoryEntry {
    pub group_size: u16,
    pub max_burst_loss_count: u16,
    pub max_burst_end_marker: u16,
}
