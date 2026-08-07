use time::OffsetDateTime;

/// Provides the current UTC date and time.
///
/// Abstracting over time allows production code to use the system clock
/// while tests can inject a controlled mock to deterministically
/// drive time-dependent logic.
pub trait Clock: Send + Sync {
    /// Returns a new [`OffsetDateTime`] with the current date and time in UTC.
    #[must_use]
    fn now_utc(&self) -> OffsetDateTime;

    fn boxed_clone(&self) -> Box<dyn Clock>;
}

pub(crate) struct SystemClock;

impl Clock for SystemClock {
    fn now_utc(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }

    fn boxed_clone(&self) -> Box<dyn Clock> {
        Box::new(Self)
    }
}
