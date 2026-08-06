#[diplomat::bridge]
pub mod ffi {
    use std::fmt::Write;

    use diplomat_runtime::DiplomatStr16;

    #[diplomat::opaque]
    pub struct Foo<'a>(&'a DiplomatStr);

    #[diplomat::opaque]
    #[diplomat::transparent_convert]
    pub struct Bar<'b, 'a: 'b>(&'b Foo<'a>);

    #[diplomat::attr(dotnet, disable)]
    pub struct BorrowedFields<'a> {
        a: DiplomatStr16Slice<'a>,
        b: DiplomatStrSlice<'a>,
        c: DiplomatUtf8StrSlice<'a>,
    }

    #[diplomat::attr(dotnet, disable)]
    pub struct BorrowedFieldsWithBounds<'a, 'b: 'a, 'c: 'b> {
        field_a: DiplomatStr16Slice<'a>,
        field_b: DiplomatStrSlice<'b>,
        field_c: DiplomatUtf8StrSlice<'c>,
    }

    #[diplomat::attr(dotnet, disable)]
    pub struct BorrowedFieldsReturning<'a> {
        bytes: DiplomatStrSlice<'a>,
    }
    impl<'a> Foo<'a> {
        #[diplomat::attr(auto, constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn new(x: &'a DiplomatStr) -> Box<Self> {
            Box::new(Foo(x))
        }

        #[diplomat::attr(auto, getter = "bar")]
        pub fn get_bar<'b>(&'b self) -> Box<Bar<'b, 'a>> {
            Box::new(Bar(self))
        }

        #[diplomat::attr(auto, named_constructor = "static")]
        #[diplomat::cfg(supports = static_slices)]
        pub fn new_static(x: &'static DiplomatStr) -> Box<Self> {
            Box::new(Foo(x))
        }

        #[diplomat::attr(dotnet, disable)]
        pub fn as_returning(&self) -> BorrowedFieldsReturning<'a> {
            BorrowedFieldsReturning {
                bytes: self.0.into(),
            }
        }

        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn extract_from_fields(fields: BorrowedFields<'a>) -> Box<Self> {
            Box::new(Foo(fields.b.into()))
        }

        // Don't yet support borrowing from slices
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        /// Test that the extraction logic correctly pins the right fields
        pub fn extract_from_bounds<'x, 'y: 'x + 'a, 'z: 'x + 'y>(
            bounds: BorrowedFieldsWithBounds<'x, 'y, 'z>,
            another_string: &'a DiplomatStr,
        ) -> Box<Self> {
            if bounds.field_b.is_empty() {
                Box::new(Self(another_string))
            } else {
                Box::new(Self(bounds.field_b.into()))
            }
        }
    }

    impl<'x> BorrowedFields<'x> {
        pub fn from_bar_and_strings(
            bar: &'x Bar<'x, 'x>,
            dstr16: &'x DiplomatStr16,
            utf8_str: &'x str,
        ) -> Self {
            BorrowedFields {
                a: dstr16.into(),
                b: bar.0 .0.into(),
                c: utf8_str.into(),
            }
        }
    }

    impl<'x, 'y: 'x, 'z: 'y> BorrowedFieldsWithBounds<'x, 'y, 'z> {
        pub fn from_foo_and_strings(
            foo: &'x Foo<'y>,
            dstr16_x: &'x DiplomatStr16,
            utf8_str_z: &'z str,
        ) -> Self {
            BorrowedFieldsWithBounds {
                field_a: dstr16_x.into(),
                field_b: foo.0.into(),
                field_c: utf8_str_z.into(),
            }
        }
    }

    #[diplomat::attr(dotnet, disable)]
    pub struct NestedBorrowedFields<'x, 'y: 'x, 'z> {
        fields: BorrowedFields<'x>,
        bounds: BorrowedFieldsWithBounds<'x, 'y, 'y>,
        bounds2: BorrowedFieldsWithBounds<'z, 'z, 'z>,
    }

    impl<'x, 'y: 'x, 'z> NestedBorrowedFields<'x, 'y, 'z> {
        pub fn from_bar_and_foo_and_strings(
            bar: &'x Bar<'x, 'y>,
            foo: &'z Foo<'z>,
            dstr16_x: &'x DiplomatStr16,
            dstr16_z: &'z DiplomatStr16,
            utf8_str_y: &'y str,
            utf8_str_z: &'z str,
        ) -> Self {
            let fields = BorrowedFields::from_bar_and_strings(bar, dstr16_x, utf8_str_y);
            let bounds =
                BorrowedFieldsWithBounds::from_foo_and_strings(bar.0, dstr16_x, utf8_str_y);
            let bounds2 = BorrowedFieldsWithBounds::from_foo_and_strings(foo, dstr16_z, utf8_str_z);
            Self {
                fields,
                bounds,
                bounds2,
            }
        }
    }

    // FIXME(#191): This test breaks the C++ codegen
    impl<'b, 'a: 'b> Bar<'b, 'a> {
        #[diplomat::attr(auto, getter)]
        pub fn foo(&'b self) -> &'b Foo<'a> {
            self.0
        }
    }

    #[derive(Copy, Clone)]
    #[diplomat::opaque]
    pub struct One<'a>(super::One<'a>);

    #[derive(Copy, Clone)]
    #[diplomat::opaque]
    pub struct Two<'a, 'b>(super::Two<'a, 'b>);

    impl<'o> One<'o> {
        // Holds: [hold]
        #[allow(clippy::extra_unused_lifetimes)]
        #[diplomat::attr(auto, named_constructor)]
        pub fn transitivity<'a, 'b: 'a, 'c: 'b, 'd: 'c, 'e: 'd, 'x>(
            hold: &'x One<'e>,
            nohold: &One<'x>,
        ) -> Box<One<'a>> {
            let _ = (hold, nohold);
            unimplemented!()
        }

        // Holds: [hold]
        #[allow(clippy::extra_unused_lifetimes)]
        #[diplomat::attr(auto, named_constructor)]
        pub fn cycle<'a: 'b, 'b: 'c, 'c: 'a, 'x>(
            hold: &Two<'x, 'b>,
            nohold: &'x One<'x>,
        ) -> Box<One<'a>> {
            let _ = (hold, nohold);
            unimplemented!()
        }

        // Holds: [a, b, c, d]
        #[diplomat::attr(auto, named_constructor)]
        pub fn many_dependents<'a, 'b: 'a, 'c: 'a, 'd: 'b + 'x, 'x, 'y>(
            a: &'x One<'a>,
            b: &'b One<'a>,
            c: &Two<'x, 'c>,
            d: &'x Two<'d, 'y>,
            nohold: &'x Two<'x, 'y>,
        ) -> Box<One<'a>> {
            let _ = (a, b, c, d, nohold);
            unimplemented!()
        }

        // Holds: [hold]
        #[diplomat::attr(auto, named_constructor)]
        pub fn return_outlives_param<'short, 'long: 'short>(
            hold: &Two<'long, 'short>,
            nohold: &'short One<'short>,
        ) -> Box<One<'long>> {
            let _ = (hold, nohold);
            unimplemented!()
        }

        // Holds: [top, left, right, bottom]
        #[diplomat::attr(auto, named_constructor)]
        pub fn diamond_top<'top, 'left: 'top, 'right: 'top, 'bottom: 'left + 'right>(
            top: &One<'top>,
            left: &One<'left>,
            right: &One<'right>,
            bottom: &One<'bottom>,
        ) -> Box<One<'top>> {
            Box::new(match 0 {
                0 => *bottom,
                1 => *left,
                2 => *right,
                _ => *top,
            })
        }

        // Holds: [left, bottom]
        #[diplomat::attr(auto, named_constructor)]
        pub fn diamond_left<'top, 'left: 'top, 'right: 'top, 'bottom: 'left + 'right>(
            top: &One<'top>,
            left: &One<'left>,
            right: &One<'right>,
            bottom: &One<'bottom>,
        ) -> Box<One<'left>> {
            let _ = (top, right);
            Box::new(match 0 {
                0 => *bottom,
                _ => *left,
            })
        }

        // Holds: [right, bottom]
        #[diplomat::attr(auto, named_constructor)]
        pub fn diamond_right<'top, 'left: 'top, 'right: 'top, 'bottom: 'left + 'right>(
            top: &One<'top>,
            left: &One<'left>,
            right: &One<'right>,
            bottom: &One<'bottom>,
        ) -> Box<One<'right>> {
            let _ = (top, left);
            Box::new(match 0 {
                0 => *bottom,
                _ => *right,
            })
        }

        // Holds: [bottom]
        #[diplomat::attr(auto, named_constructor)]
        pub fn diamond_bottom<'top, 'left: 'top, 'right: 'top, 'bottom: 'left + 'right>(
            top: &One<'top>,
            left: &One<'left>,
            right: &One<'right>,
            bottom: &One<'bottom>,
        ) -> Box<One<'bottom>> {
            let _ = (top, left, right);
            Box::new(*bottom)
        }

        // Holds: [a, b, c, d]
        #[diplomat::attr(auto, named_constructor)]
        pub fn diamond_and_nested_types<'a, 'b: 'a, 'c: 'b, 'd: 'b + 'c, 'x, 'y>(
            a: &One<'a>,
            b: &'y One<'b>,
            c: &One<'c>,
            d: &One<'d>,
            nohold: &One<'x>,
        ) -> Box<One<'a>> {
            let _ = nohold;
            Box::new(match 0 {
                0 => *a,
                1 => *b,
                2 => *c,
                _ => *d,
            })
        }

        // Holds: [implicit_hold, explicit_hold]
        #[allow(clippy::extra_unused_lifetimes)]
        #[diplomat::attr(auto, named_constructor)]
        pub fn implicit_bounds<'a, 'b: 'a, 'c: 'b, 'd: 'c, 'x, 'y>(
            explicit_hold: &'d One<'x>, // implies that 'x: 'd
            implicit_hold: &One<'x>,
            nohold: &One<'y>,
        ) -> Box<One<'a>> {
            let _ = nohold;
            Box::new(match 0 {
                0 => *explicit_hold,
                _ => *implicit_hold,
            })
        }

        // Holds: [a, b, c]
        #[allow(clippy::needless_lifetimes)]
        #[diplomat::attr(auto, named_constructor)]
        pub fn implicit_bounds_deep<'a, 'b, 'c, 'd, 'x>(
            explicit_: &'a One<'b>,
            implicit_1: &'b One<'c>,
            implicit_2: &'c One<'d>,
            nohold: &'x One<'x>,
        ) -> Box<One<'a>> {
            let _ = nohold;
            Box::new(match 0 {
                0 => *explicit_,
                1 => *implicit_1,
                _ => *implicit_2,
            })
        }
    }

    // Test a common iterator pattern for exposing vectors of native elements
    // The Vec type stores the underlying type, and when it returns accessors, it does so
    // via transparent_convert and non-owning references. Iterators, iterables, and getters
    // are all handled via attributes, which may have slightly different codepaths.
    #[diplomat::opaque]
    #[diplomat::transparent_convert]
    #[diplomat::attr(demo_gen, disable)]
    pub struct OpaqueThin(pub crate::lifetimes::Internal);

    impl OpaqueThin {
        #[diplomat::attr(auto, getter)]
        pub fn a(&self) -> i32 {
            self.0.a
        }
        #[diplomat::attr(auto, getter)]
        pub fn b(&self) -> f32 {
            self.0.b
        }

        #[diplomat::attr(auto, getter)]
        pub fn c(&self, w: &mut DiplomatWrite) {
            w.write_str(&self.0.c).unwrap();
        }
    }

    #[diplomat::opaque_mut]
    pub struct OpaqueThinIter<'a>(pub std::slice::Iter<'a, crate::lifetimes::Internal>);

    impl<'a> OpaqueThinIter<'a> {
        #[diplomat::attr(auto, iterator)]
        pub fn next(&'a mut self) -> Option<&'a OpaqueThin> {
            self.0.next().map(OpaqueThin::transparent_convert)
        }
    }

    #[diplomat::opaque_mut]
    pub struct OpaqueThinVec(std::vec::Vec<crate::lifetimes::Internal>);

    impl OpaqueThinVec {
        #[diplomat::attr(auto, constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn create(a: &[i32], b: &[f32], c: &DiplomatStr) -> Box<Self> {
            assert!(a.len() == b.len(), "arrays must be of equal size");
            Box::new(Self(
                a.iter()
                    .zip(b.iter())
                    .map(|(a, b)| crate::lifetimes::Internal {
                        a: *a,
                        b: *b,
                        c: String::from_utf8(c.to_vec()).unwrap(),
                    })
                    .collect(),
            ))
        }

        // The .NET backend disables the slice-based `create`, so the dotnet
        // borrowed-return tests need a constructor they can call from C# to get
        // a real owner to borrow `First()`/`Get()` out of.
        #[diplomat::attr(not(dotnet), disable)]
        pub fn create_single(a: i32, b: f32, c: &DiplomatStr) -> Box<Self> {
            Box::new(Self(vec![crate::lifetimes::Internal {
                a,
                b,
                c: String::from_utf8(c.to_vec()).unwrap(),
            }]))
        }

        #[diplomat::attr(not(dotnet), disable)]
        pub fn reset_drop_probe() {
            super::OPAQUE_THIN_VEC_DROPS.store(0, super::Ordering::SeqCst);
            super::OPAQUE_THIN_ITER_DROPS.store(0, super::Ordering::SeqCst);
            super::OPAQUE_THIN_BAD_ORDER_DROPS.store(0, super::Ordering::SeqCst);
            super::OPAQUE_THIN_VEC_DROPPED.store(false, super::Ordering::SeqCst);
        }

        #[diplomat::attr(not(dotnet), disable)]
        pub fn drop_count() -> u64 {
            super::OPAQUE_THIN_VEC_DROPS.load(super::Ordering::SeqCst)
        }

        #[diplomat::attr(not(dotnet), disable)]
        pub fn iter_drop_count() -> u64 {
            super::OPAQUE_THIN_ITER_DROPS.load(super::Ordering::SeqCst)
        }

        #[diplomat::attr(not(dotnet), disable)]
        pub fn bad_order_drop_count() -> u64 {
            super::OPAQUE_THIN_BAD_ORDER_DROPS.load(super::Ordering::SeqCst)
        }

        // dotnet-only: the borrowed-return aliasing test replaces the owner's
        // heap-backed `String` here and reads it back through `first` to prove
        // the borrow isn't a copy. There is no matching getter, so this is also
        // the one accessor here that has to render as a write-only property.
        #[diplomat::attr(not(dotnet), disable)]
        #[diplomat::attr(auto, setter = "first_c")]
        pub fn set_first_c(&mut self, value: &DiplomatStr) {
            if let Some(first) = self.0.first_mut() {
                first.c = String::from_utf8(value.to_vec()).unwrap();
            }
        }

        #[diplomat::attr(auto, iterable)]
        #[allow(clippy::should_implement_trait)]
        pub fn iter<'a>(&'a self) -> Box<OpaqueThinIter<'a>> {
            Box::new(OpaqueThinIter(self.0.iter()))
        }

        #[diplomat::attr(nanobind, rename = "__len__")]
        #[allow(clippy::len_without_is_empty)]
        pub fn len(&self) -> usize {
            self.0.len()
        }

        #[diplomat::attr(auto, indexer)]
        pub fn get<'a>(&'a self, idx: usize) -> Option<&'a OpaqueThin> {
            self.0.get(idx).map(OpaqueThin::transparent_convert)
        }

        #[diplomat::attr(auto, getter)]
        #[diplomat::attr(dart, rename = "firstelement")]
        pub fn first<'a>(&'a self) -> Option<&'a OpaqueThin> {
            self.0.get(0).map(OpaqueThin::transparent_convert)
        }

        #[diplomat::attr(not(dotnet), disable)]
        pub fn try_first<'a>(&'a self, fail: bool) -> Result<&'a OpaqueThin, ()> {
            if fail {
                Err(())
            } else {
                self.0
                    .first()
                    .map(OpaqueThin::transparent_convert)
                    .ok_or(())
            }
        }

        #[diplomat::attr(not(dotnet), disable)]
        pub fn try_get<'a>(&'a self, idx: usize, fail: bool) -> Result<Option<&'a OpaqueThin>, ()> {
            if fail {
                Err(())
            } else {
                Ok(self.0.get(idx).map(OpaqueThin::transparent_convert))
            }
        }

        #[diplomat::attr(not(dotnet), disable)]
        pub fn try_iter<'a>(&'a self, fail: bool) -> Result<Box<OpaqueThinIter<'a>>, ()> {
            if fail {
                Err(())
            } else {
                Ok(Box::new(OpaqueThinIter(self.0.iter())))
            }
        }

        #[diplomat::attr(not(dotnet), disable)]
        pub fn optional_iter<'a>(&'a self, some: bool) -> Option<Box<OpaqueThinIter<'a>>> {
            if some {
                Some(Box::new(OpaqueThinIter(self.0.iter())))
            } else {
                None
            }
        }

        // Ok is owned (no edges), so any keep-alive edges ride on the thrown
        // exception and its inner error rather than on a success wrapper.
        #[diplomat::attr(not(dotnet), disable)]
        pub fn try_borrow<'a>(&'a self, fail: bool) -> Result<i32, Box<BorrowingError<'a>>> {
            if fail {
                Err(Box::new(BorrowingError(self)))
            } else {
                Ok(i32::try_from(self.0.len()).unwrap())
            }
        }
    }

    // A borrowing opaque error: a non-owning reference into the Vec it came
    // from, so a caught exception must root that owner or reads back through
    // the borrow would dangle.
    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct BorrowingError<'a>(&'a OpaqueThinVec);

    impl<'a> BorrowingError<'a> {
        // A real non-owning view into the owner's storage rather than a
        // copied-out value, so reads go through the live borrow into the owner.
        pub fn owner_first<'b>(&'b self) -> Option<&'b OpaqueThin> {
            let owner = self.0;
            owner.0.first().map(OpaqueThin::transparent_convert)
        }
    }

    // GC-race probe for the GC.KeepAlive fix: `drops_during_spin` sleeps without
    // touching `self`, then reports drops during the call — >= 1 means the
    // receiver was finalized mid-call (the UAF). dotnet-only to avoid churning
    // other backends.
    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct GcRaceProbe(u64);

    impl GcRaceProbe {
        pub fn create() -> Box<Self> {
            Box::new(GcRaceProbe(0))
        }

        pub fn drops_during_spin(&self, millis: u64) -> u64 {
            let before = super::PROBE_DROPS.load(super::Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(millis));
            super::PROBE_DROPS.load(super::Ordering::SeqCst) - before
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct DeterministicDropProbe;

    impl DeterministicDropProbe {
        pub fn create() -> Box<Self> {
            Box::new(Self)
        }

        pub fn reset_probe() {
            super::DETERMINISTIC_DROP_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn drop_count() -> u64 {
            super::DETERMINISTIC_DROP_DROPS.load(super::Ordering::SeqCst)
        }
    }

    // Finalizer-ordering probe for owned-but-borrowing outputs:
    // `make_dependent()` returns an owned Box borrowing `self`.
    //
    // The dependent stores an Arc flag that the source flips in Drop.
    // If source Drop runs first, dependent Drop observes that and bumps
    // BAD_ORDER_DROPS. A correct lease-backed implementation keeps this at 0.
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

        pub fn reset_probe() {
            super::reset_finalizer_pair_probes();
            super::FINALIZER_SOURCE_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_DEPENDENT_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_BAD_ORDER_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_ERROR_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_ERROR_BAD_ORDER_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_MULTI_DEPENDENT_DROPS.store(0, super::Ordering::SeqCst);
            super::FINALIZER_MULTI_BAD_ORDER_DROPS.store(0, super::Ordering::SeqCst);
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

// Bumped by GcRaceProbe's Drop. Outside the bridge so the macro doesn't see it.
pub(crate) static PROBE_DROPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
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
pub(crate) static OPAQUE_THIN_VEC_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static OPAQUE_THIN_ITER_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static OPAQUE_THIN_BAD_ORDER_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static OPAQUE_THIN_VEC_DROPPED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
pub(crate) static DETERMINISTIC_DROP_DROPS: std::sync::atomic::AtomicU64 =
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

impl Drop for ffi::GcRaceProbe {
    fn drop(&mut self) {
        PROBE_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

impl Drop for ffi::DeterministicDropProbe {
    fn drop(&mut self) {
        DETERMINISTIC_DROP_DROPS.fetch_add(1, Ordering::SeqCst);
    }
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

impl Drop for ffi::OpaqueThinVec {
    fn drop(&mut self) {
        OPAQUE_THIN_VEC_DROPPED.store(true, Ordering::SeqCst);
        OPAQUE_THIN_VEC_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

impl Drop for ffi::OpaqueThinIter<'_> {
    fn drop(&mut self) {
        if OPAQUE_THIN_VEC_DROPPED.load(Ordering::SeqCst) {
            OPAQUE_THIN_BAD_ORDER_DROPS.fetch_add(1, Ordering::SeqCst);
        }
        OPAQUE_THIN_ITER_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[derive(Copy, Clone)]
pub struct One<'a>(&'a ());

#[derive(Copy, Clone)]
pub struct Two<'a, 'b>(&'a (), &'b ());

pub struct Internal {
    a: i32,
    b: f32,
    c: String,
}
