//! .NET-only SafeHandle lifetime stress fixtures.
//!
//! These probes intentionally live outside the shared lifetime/slice fixtures so
//! backend-agnostic tests stay stable while the .NET runtime keeps evolving
//! ownership/finalizer behaviors.

#[diplomat::bridge]
pub mod ffi {
    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct FinalizerSource {
        pub(super) id: u64,
        pub(super) state: std::sync::Arc<super::FinalizerOrderState>,
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct FinalizerDependent<'a> {
        pub(super) source: &'a FinalizerSource,
        pub(super) source_id: u64,
        pub(super) state: std::sync::Arc<super::FinalizerOrderState>,
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct FinalizerBorrowingError<'a> {
        pub(super) source: &'a FinalizerSource,
        pub(super) source_id: u64,
        pub(super) state: std::sync::Arc<super::FinalizerOrderState>,
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct FinalizerMultiDependent<'a> {
        pub(super) first: &'a FinalizerSource,
        pub(super) second: &'a FinalizerSource,
        pub(super) third: &'a FinalizerSource,
        pub(super) first_id: u64,
        pub(super) second_id: u64,
        pub(super) third_id: u64,
        pub(super) first_state: std::sync::Arc<super::FinalizerOrderState>,
        pub(super) second_state: std::sync::Arc<super::FinalizerOrderState>,
        pub(super) third_state: std::sync::Arc<super::FinalizerOrderState>,
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct FinalizerMultiFactory;

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct FinalizerTransitiveBridge<'a> {
        pub(super) source: &'a FinalizerSource,
        pub(super) source_id: u64,
        pub(super) state: std::sync::Arc<super::FinalizerOrderState>,
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct FinalizerTransitiveLeaf<'a> {
        pub(super) bridge: &'a FinalizerTransitiveBridge<'a>,
        pub(super) source_id: u64,
        pub(super) state: std::sync::Arc<super::FinalizerOrderState>,
    }

    impl FinalizerSource {
        pub fn create() -> Box<Self> {
            let id = super::reserve_finalizer_pair_probe_id();
            Box::new(FinalizerSource {
                id,
                state: std::sync::Arc::new(super::FinalizerOrderState::default()),
            })
        }

        pub fn make_dependent<'a>(&'a self) -> Box<FinalizerDependent<'a>> {
            Box::new(FinalizerDependent {
                source: self,
                source_id: self.id,
                state: std::sync::Arc::clone(&self.state),
            })
        }

        pub fn maybe_dependent<'a>(&'a self, some: bool) -> Option<Box<FinalizerDependent<'a>>> {
            if some {
                Some(self.make_dependent())
            } else {
                None
            }
        }

        pub fn try_dependent<'a>(&'a self, fail: bool) -> Result<Box<FinalizerDependent<'a>>, ()> {
            if fail {
                Err(())
            } else {
                Ok(self.make_dependent())
            }
        }

        pub fn try_custom<'a>(
            &'a self,
            fail: bool,
        ) -> Result<Box<FinalizerDependent<'a>>, Box<FinalizerBorrowingError<'a>>> {
            if fail {
                Err(Box::new(FinalizerBorrowingError {
                    source: self,
                    source_id: self.id,
                    state: std::sync::Arc::clone(&self.state),
                }))
            } else {
                Ok(self.make_dependent())
            }
        }

        pub fn make_transitive_bridge<'a>(&'a self) -> Box<FinalizerTransitiveBridge<'a>> {
            Box::new(FinalizerTransitiveBridge {
                source: self,
                source_id: self.id,
                state: std::sync::Arc::clone(&self.state),
            })
        }

        pub fn reset_probe() {
            super::reset_finalizer_pair_probes();
            super::FINALIZER_SOURCE_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_DEPENDENT_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_BAD_ORDER_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_ERROR_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_ERROR_BAD_ORDER_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_MULTI_DEPENDENT_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_MULTI_BAD_ORDER_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_TRANSITIVE_BRIDGE_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_TRANSITIVE_LEAF_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_TRANSITIVE_BAD_ORDER_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn source_drops() -> u64 {
            super::FINALIZER_SOURCE_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn dependent_drops() -> u64 {
            super::FINALIZER_DEPENDENT_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn bad_order_drops() -> u64 {
            super::FINALIZER_BAD_ORDER_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn error_drops() -> u64 {
            super::FINALIZER_ERROR_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn error_bad_order_drops() -> u64 {
            super::FINALIZER_ERROR_BAD_ORDER_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn multi_dependent_drops() -> u64 {
            super::FINALIZER_MULTI_DEPENDENT_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn multi_bad_order_drops() -> u64 {
            super::FINALIZER_MULTI_BAD_ORDER_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn transitive_bridge_drops() -> u64 {
            super::FINALIZER_TRANSITIVE_BRIDGE_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn transitive_leaf_drops() -> u64 {
            super::FINALIZER_TRANSITIVE_LEAF_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn transitive_bad_order_drops() -> u64 {
            super::FINALIZER_TRANSITIVE_BAD_ORDER_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn id(&self) -> u64 {
            self.id
        }

        pub fn source_drops_for(id: u64) -> u64 {
            super::finalizer_pair_source_drops_for(id)
        }

        pub fn dependent_drops_for(id: u64) -> u64 {
            super::finalizer_pair_dependent_drops_for(id)
        }

        pub fn bad_order_drops_for(id: u64) -> u64 {
            super::finalizer_pair_bad_order_drops_for(id)
        }
    }

    impl<'a> FinalizerDependent<'a> {
        pub fn ping(&self) -> bool {
            std::sync::Arc::strong_count(&self.state) > 0
                && self.source.id == self.source_id
                && std::sync::Arc::ptr_eq(&self.source.state, &self.state)
        }
    }

    impl<'a> FinalizerBorrowingError<'a> {
        pub fn ping(&self) -> bool {
            std::sync::Arc::strong_count(&self.state) > 0
                && self.source.id == self.source_id
                && std::sync::Arc::ptr_eq(&self.source.state, &self.state)
        }
    }

    impl FinalizerMultiFactory {
        pub fn make<'a>(
            first: &'a FinalizerSource,
            second: &'a FinalizerSource,
            third: &'a FinalizerSource,
        ) -> Box<FinalizerMultiDependent<'a>> {
            Box::new(FinalizerMultiDependent {
                first,
                second,
                third,
                first_id: first.id,
                second_id: second.id,
                third_id: third.id,
                first_state: std::sync::Arc::clone(&first.state),
                second_state: std::sync::Arc::clone(&second.state),
                third_state: std::sync::Arc::clone(&third.state),
            })
        }

        pub fn make_with_payload<'a>(
            first: &'a FinalizerSource,
            second: &'a FinalizerSource,
            third: &'a FinalizerSource,
            payload: &str,
        ) -> Box<FinalizerMultiDependent<'a>> {
            let _payload_len = payload.len();
            Self::make(first, second, third)
        }
    }

    impl<'a> FinalizerMultiDependent<'a> {
        pub fn ping(&self) -> bool {
            std::sync::Arc::strong_count(&self.first_state) > 0
                && std::sync::Arc::strong_count(&self.second_state) > 0
                && std::sync::Arc::strong_count(&self.third_state) > 0
                && self.first.id == self.first_id
                && self.second.id == self.second_id
                && self.third.id == self.third_id
                && std::sync::Arc::ptr_eq(&self.first.state, &self.first_state)
                && std::sync::Arc::ptr_eq(&self.second.state, &self.second_state)
                && std::sync::Arc::ptr_eq(&self.third.state, &self.third_state)
        }
    }

    impl<'a> FinalizerTransitiveBridge<'a> {
        pub fn make_leaf<'b>(&'b self) -> Box<FinalizerTransitiveLeaf<'b>> {
            Box::new(FinalizerTransitiveLeaf {
                bridge: self,
                source_id: self.source_id,
                state: std::sync::Arc::clone(&self.state),
            })
        }

        pub fn ping(&self) -> bool {
            std::sync::Arc::strong_count(&self.state) > 0
                && self.source.id == self.source_id
                && std::sync::Arc::ptr_eq(&self.source.state, &self.state)
        }
    }

    impl<'a> FinalizerTransitiveLeaf<'a> {
        pub fn ping(&self) -> bool {
            std::sync::Arc::strong_count(&self.state) > 0
                && self.bridge.source.id == self.source_id
                && std::sync::Arc::ptr_eq(&self.bridge.source.state, &self.state)
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct CrossStaticSource(pub(super) std::sync::Arc<super::FinalizerOrderState>);

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct CrossStaticDependent<'a> {
        pub(super) source: &'a CrossStaticSource,
        pub(super) state: std::sync::Arc<super::FinalizerOrderState>,
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct CrossStaticFactory;

    impl CrossStaticSource {
        pub fn create() -> Box<Self> {
            Box::new(Self(std::sync::Arc::new(
                super::FinalizerOrderState::default(),
            )))
        }

        pub fn reset_probe() {
            super::CROSS_STATIC_SOURCE_DROPS.store(0, super::Ordering::SeqCst);
            super::CROSS_STATIC_DEPENDENT_DROPS.store(0, super::Ordering::SeqCst);
            super::CROSS_STATIC_BAD_ORDER_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn source_drops() -> u64 {
            super::CROSS_STATIC_SOURCE_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn dependent_drops() -> u64 {
            super::CROSS_STATIC_DEPENDENT_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn bad_order_drops() -> u64 {
            super::CROSS_STATIC_BAD_ORDER_DROPS.load(super::Ordering::SeqCst)
        }
    }

    impl CrossStaticFactory {
        pub fn make<'a>(source: &'a CrossStaticSource) -> Box<CrossStaticDependent<'a>> {
            Box::new(CrossStaticDependent {
                source,
                state: std::sync::Arc::clone(&source.0),
            })
        }

        pub fn make_with_payload<'a>(
            source: &'a CrossStaticSource,
            payload: &str,
        ) -> Box<CrossStaticDependent<'a>> {
            let _payload_len = payload.len();
            Self::make(source)
        }

        pub fn reborrow_with_payload<'a>(
            source: &'a CrossStaticSource,
            payload: &str,
        ) -> &'a CrossStaticSource {
            let _payload_len = payload.len();
            source
        }
    }

    impl<'a> CrossStaticDependent<'a> {
        pub fn ping(&self) -> bool {
            std::sync::Arc::strong_count(&self.state) > 0
                && std::sync::Arc::ptr_eq(&self.source.0, &self.state)
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct CrossInstanceSource(pub(super) std::sync::Arc<super::FinalizerOrderState>);

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct CrossInstanceDependent<'a> {
        pub(super) source: &'a CrossInstanceSource,
        pub(super) state: std::sync::Arc<super::FinalizerOrderState>,
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct CrossInstanceFactory;

    impl CrossInstanceSource {
        pub fn create() -> Box<Self> {
            Box::new(Self(std::sync::Arc::new(
                super::FinalizerOrderState::default(),
            )))
        }

        pub fn reset_probe() {
            super::CROSS_INSTANCE_SOURCE_DROPS.store(0, super::Ordering::SeqCst);
            super::CROSS_INSTANCE_DEPENDENT_DROPS.store(0, super::Ordering::SeqCst);
            super::CROSS_INSTANCE_BAD_ORDER_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn source_drops() -> u64 {
            super::CROSS_INSTANCE_SOURCE_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn dependent_drops() -> u64 {
            super::CROSS_INSTANCE_DEPENDENT_DROPS.load(super::Ordering::SeqCst)
        }

        pub fn bad_order_drops() -> u64 {
            super::CROSS_INSTANCE_BAD_ORDER_DROPS.load(super::Ordering::SeqCst)
        }
    }

    impl CrossInstanceFactory {
        pub fn create() -> Box<Self> {
            Box::new(Self)
        }

        pub fn make<'a>(&self, source: &'a CrossInstanceSource) -> Box<CrossInstanceDependent<'a>> {
            Box::new(CrossInstanceDependent {
                source,
                state: std::sync::Arc::clone(&source.0),
            })
        }
    }

    impl<'a> CrossInstanceDependent<'a> {
        pub fn ping(&self) -> bool {
            std::sync::Arc::strong_count(&self.state) > 0
                && std::sync::Arc::ptr_eq(&self.source.0, &self.state)
        }
    }
}

pub(crate) use std::sync::atomic::Ordering;

#[derive(Default)]
pub(crate) struct FinalizerOrderState {
    pub(crate) source_dropped: std::sync::atomic::AtomicBool,
}

pub(crate) static FINALIZER_SOURCE_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static FINALIZER_DEPENDENT_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static FINALIZER_BAD_ORDER_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static FINALIZER_ERROR_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static FINALIZER_ERROR_BAD_ORDER_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static FINALIZER_MULTI_DEPENDENT_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static FINALIZER_MULTI_BAD_ORDER_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static FINALIZER_TRANSITIVE_BRIDGE_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static FINALIZER_TRANSITIVE_LEAF_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static FINALIZER_TRANSITIVE_BAD_ORDER_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static CROSS_STATIC_SOURCE_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static CROSS_STATIC_DEPENDENT_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static CROSS_STATIC_BAD_ORDER_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static CROSS_INSTANCE_SOURCE_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static CROSS_INSTANCE_DEPENDENT_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static CROSS_INSTANCE_BAD_ORDER_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

const FINALIZER_PAIR_PROBE_CAPACITY: usize = 16_384;

pub(crate) static FINALIZER_PAIR_NEXT_ID: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static FINALIZER_PAIR_SOURCE_DROPS: std::sync::OnceLock<
    Vec<std::sync::atomic::AtomicU64>,
> = std::sync::OnceLock::new();
pub(crate) static FINALIZER_PAIR_DEPENDENT_DROPS: std::sync::OnceLock<
    Vec<std::sync::atomic::AtomicU64>,
> = std::sync::OnceLock::new();
pub(crate) static FINALIZER_PAIR_BAD_ORDER_DROPS: std::sync::OnceLock<
    Vec<std::sync::atomic::AtomicU64>,
> = std::sync::OnceLock::new();

fn finalizer_pair_source_drop_counters() -> &'static [std::sync::atomic::AtomicU64] {
    FINALIZER_PAIR_SOURCE_DROPS.get_or_init(|| {
        std::iter::repeat_with(|| std::sync::atomic::AtomicU64::new(0))
            .take(FINALIZER_PAIR_PROBE_CAPACITY)
            .collect()
    })
}

fn finalizer_pair_dependent_drop_counters() -> &'static [std::sync::atomic::AtomicU64] {
    FINALIZER_PAIR_DEPENDENT_DROPS.get_or_init(|| {
        std::iter::repeat_with(|| std::sync::atomic::AtomicU64::new(0))
            .take(FINALIZER_PAIR_PROBE_CAPACITY)
            .collect()
    })
}

fn finalizer_pair_bad_order_drop_counters() -> &'static [std::sync::atomic::AtomicU64] {
    FINALIZER_PAIR_BAD_ORDER_DROPS.get_or_init(|| {
        std::iter::repeat_with(|| std::sync::atomic::AtomicU64::new(0))
            .take(FINALIZER_PAIR_PROBE_CAPACITY)
            .collect()
    })
}

fn finalizer_pair_index(id: u64) -> Option<usize> {
    let index = usize::try_from(id).ok()?;
    if index == 0 || index >= FINALIZER_PAIR_PROBE_CAPACITY {
        None
    } else {
        Some(index)
    }
}

fn finalizer_pair_reset(counters: &[std::sync::atomic::AtomicU64]) {
    for counter in counters {
        counter.store(0, Ordering::SeqCst);
    }
}

fn finalizer_pair_load(counters: &[std::sync::atomic::AtomicU64], id: u64) -> u64 {
    finalizer_pair_index(id)
        .map(|index| counters[index].load(Ordering::SeqCst))
        .unwrap_or(0)
}

fn finalizer_pair_increment(counters: &[std::sync::atomic::AtomicU64], id: u64) {
    if let Some(index) = finalizer_pair_index(id) {
        counters[index].fetch_add(1, Ordering::SeqCst);
    }
}

pub(crate) fn reserve_finalizer_pair_probe_id() -> u64 {
    let id = FINALIZER_PAIR_NEXT_ID.fetch_add(1, Ordering::SeqCst) + 1;
    assert!(
        finalizer_pair_index(id).is_some(),
        "finalizer pair probe capacity exceeded",
    );
    id
}

pub(crate) fn reset_finalizer_pair_probes() {
    FINALIZER_PAIR_NEXT_ID.store(0, Ordering::SeqCst);
    finalizer_pair_reset(finalizer_pair_source_drop_counters());
    finalizer_pair_reset(finalizer_pair_dependent_drop_counters());
    finalizer_pair_reset(finalizer_pair_bad_order_drop_counters());
}

pub(crate) fn finalizer_pair_source_drops_for(id: u64) -> u64 {
    finalizer_pair_load(finalizer_pair_source_drop_counters(), id)
}

pub(crate) fn finalizer_pair_dependent_drops_for(id: u64) -> u64 {
    finalizer_pair_load(finalizer_pair_dependent_drop_counters(), id)
}

pub(crate) fn finalizer_pair_bad_order_drops_for(id: u64) -> u64 {
    finalizer_pair_load(finalizer_pair_bad_order_drop_counters(), id)
}

pub(crate) fn finalizer_pair_note_source_drop(id: u64) {
    finalizer_pair_increment(finalizer_pair_source_drop_counters(), id);
}

pub(crate) fn finalizer_pair_note_dependent_drop(id: u64) {
    finalizer_pair_increment(finalizer_pair_dependent_drop_counters(), id);
}

pub(crate) fn finalizer_pair_note_bad_order_drop(id: u64) {
    finalizer_pair_increment(finalizer_pair_bad_order_drop_counters(), id);
}

impl Drop for ffi::FinalizerSource {
    fn drop(&mut self) {
        self.state.source_dropped.store(true, Ordering::SeqCst);
        finalizer_pair_note_source_drop(self.id);
        FINALIZER_SOURCE_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

impl Drop for ffi::FinalizerDependent<'_> {
    fn drop(&mut self) {
        if self.state.source_dropped.load(Ordering::SeqCst) {
            finalizer_pair_note_bad_order_drop(self.source_id);
            FINALIZER_BAD_ORDER_DROPS.fetch_add(1, Ordering::SeqCst);
        }
        finalizer_pair_note_dependent_drop(self.source_id);
        FINALIZER_DEPENDENT_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

impl Drop for ffi::FinalizerBorrowingError<'_> {
    fn drop(&mut self) {
        if self.state.source_dropped.load(Ordering::SeqCst) {
            FINALIZER_ERROR_BAD_ORDER_DROPS.fetch_add(1, Ordering::SeqCst);
        }
        FINALIZER_ERROR_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

impl Drop for ffi::FinalizerMultiDependent<'_> {
    fn drop(&mut self) {
        let first_bad = self.first_state.source_dropped.load(Ordering::SeqCst);
        let second_bad = self.second_state.source_dropped.load(Ordering::SeqCst);
        let third_bad = self.third_state.source_dropped.load(Ordering::SeqCst);
        if first_bad || second_bad || third_bad {
            FINALIZER_MULTI_BAD_ORDER_DROPS.fetch_add(1, Ordering::SeqCst);
        }
        if first_bad {
            finalizer_pair_note_bad_order_drop(self.first_id);
        }
        if second_bad {
            finalizer_pair_note_bad_order_drop(self.second_id);
        }
        if third_bad {
            finalizer_pair_note_bad_order_drop(self.third_id);
        }
        finalizer_pair_note_dependent_drop(self.first_id);
        finalizer_pair_note_dependent_drop(self.second_id);
        finalizer_pair_note_dependent_drop(self.third_id);
        FINALIZER_MULTI_DEPENDENT_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

impl Drop for ffi::FinalizerTransitiveBridge<'_> {
    fn drop(&mut self) {
        if self.state.source_dropped.load(Ordering::SeqCst) {
            finalizer_pair_note_bad_order_drop(self.source_id);
            FINALIZER_TRANSITIVE_BAD_ORDER_DROPS.fetch_add(1, Ordering::SeqCst);
        }
        finalizer_pair_note_dependent_drop(self.source_id);
        FINALIZER_TRANSITIVE_BRIDGE_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

impl Drop for ffi::FinalizerTransitiveLeaf<'_> {
    fn drop(&mut self) {
        if self.state.source_dropped.load(Ordering::SeqCst) {
            finalizer_pair_note_bad_order_drop(self.source_id);
            FINALIZER_TRANSITIVE_BAD_ORDER_DROPS.fetch_add(1, Ordering::SeqCst);
        }
        finalizer_pair_note_dependent_drop(self.source_id);
        FINALIZER_TRANSITIVE_LEAF_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

impl Drop for ffi::CrossStaticSource {
    fn drop(&mut self) {
        self.0.source_dropped.store(true, Ordering::SeqCst);
        CROSS_STATIC_SOURCE_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

impl Drop for ffi::CrossStaticDependent<'_> {
    fn drop(&mut self) {
        if self.state.source_dropped.load(Ordering::SeqCst) {
            CROSS_STATIC_BAD_ORDER_DROPS.fetch_add(1, Ordering::SeqCst);
        }
        CROSS_STATIC_DEPENDENT_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

impl Drop for ffi::CrossInstanceSource {
    fn drop(&mut self) {
        self.0.source_dropped.store(true, Ordering::SeqCst);
        CROSS_INSTANCE_SOURCE_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

impl Drop for ffi::CrossInstanceDependent<'_> {
    fn drop(&mut self) {
        if self.state.source_dropped.load(Ordering::SeqCst) {
            CROSS_INSTANCE_BAD_ORDER_DROPS.fetch_add(1, Ordering::SeqCst);
        }
        CROSS_INSTANCE_DEPENDENT_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}
