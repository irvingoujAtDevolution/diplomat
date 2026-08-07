#[derive(Debug)]
pub(crate) struct VideoJitterBuffer {}

impl VideoJitterBuffer {
    pub(crate) fn new() -> Self {
        VideoJitterBuffer {}
    }

    #[expect(clippy::unused_self, reason = "TO BE USED")]
    pub(crate) fn get_target_jitter_queue_size(&self) -> u32 {
        0
    }
}
