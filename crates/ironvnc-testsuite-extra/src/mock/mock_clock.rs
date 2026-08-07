use std::sync::{Arc, Mutex};

use ironard_avc_impl::Clock;
use time::OffsetDateTime;

pub struct MockClock(Arc<Mutex<OffsetDateTime>>);

impl MockClock {
    pub fn new(time: OffsetDateTime) -> Self {
        Self(Arc::new(Mutex::new(time)))
    }

    pub fn update_time(&self, time: OffsetDateTime) {
        *self.0.lock().expect("MockClock: mutex is poisoned") = time;
    }
}

impl Clone for MockClock {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl Clock for MockClock {
    fn now_utc(&self) -> OffsetDateTime {
        *self.0.lock().expect("MockClock: mutex is poisoned")
    }

    fn boxed_clone(&self) -> Box<dyn Clock> {
        Box::new(self.clone())
    }
}
