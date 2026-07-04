//! Opaque-type codegen.
//!
//! Two outputs per `OpaqueDef`:
//!
//! 1. **Raw layer** (`Raw<Name>.cs`) — `[DllImport]` declarations, one per
//!    user method plus the auto-generated `<Name>_destroy`. Fed to
//!    `opaque.raw.cs.jinja`.
//! 2. **Idiomatic layer** (`<Name>.cs`) — `IDisposable`-shaped wrapper class
//!    that calls into the raw layer. Fed to `opaque.impl.cs.jinja`.
//!
//! Both templates consume the same [`super::method::MethodInfo`] — the
//! kind-agnostic, layer-agnostic method view. The split between raw and
//! idiomatic lives entirely in the template files.

use askama::Template;
use diplomat_core::hir::{IdentBuf, OpaqueDef};

use super::method::{MethodInfo, PropertyInfo};
use super::ItemGenContext;

// ─────────────────────────────────────────────────────────────────────────────
// Templates
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Template)]
#[template(path = "dotnet/opaque.raw.cs.jinja", escape = "none")]
struct OpaqueRawTemplate<'ctx> {
    /// C#-side name after `#[diplomat::rename]` + keyword escaping.
    name: String,
    methods: Vec<MethodInfo<'ctx>>,
    namespace: &'ctx str,
    dtor_abi_name: &'ctx IdentBuf,
}

#[derive(Template)]
#[template(path = "dotnet/opaque.impl.cs.jinja", escape = "none")]
struct OpaqueImplTemplate<'ctx> {
    /// C#-side name after `#[diplomat::rename]` + keyword escaping.
    name: String,
    namespace: &'ctx str,
    methods: Vec<MethodInfo<'ctx>>,
    properties: Vec<PropertyInfo<'ctx>>,
    indexers: Vec<MethodInfo<'ctx>>,
    comparison: Option<MethodInfo<'ctx>>,
    iterator: Option<MethodInfo<'ctx>>,
    iterable: Option<MethodInfo<'ctx>>,
    /// True when the iterator's elements borrow (its next method carries
    /// keep-alive edges). `foreach`/LINQ auto-dispose the enumerator the
    /// moment the loop ends, so an eager Dispose would free the storage an
    /// escaped element still points into — the template defers the native
    /// free and the edge release to the finalizer instead.
    defer_native_release: bool,
    /// Member disposed-checks test this. `_inner.IsNull` normally; deferred
    /// enumerators never null `_inner` on Dispose, so they check the managed
    /// `_disposed` flag too.
    disposed_condition: &'static str,
    constructors: Vec<MethodInfo<'ctx>>,
    /// Run-level: true iff any type in this generation run pins a slice. Gates
    /// the `DiplomatPinnedMemory` Dispose sweep so a run with no pinned returns
    /// emits nothing referencing the (System.Memory-dependent) helper.
    uses_pinned_memory: bool,
}

// ─────────────────────────────────────────────────────────────────────────────
// Codegen entry points
// ─────────────────────────────────────────────────────────────────────────────

impl<'ctx, 'tcx> ItemGenContext<'ctx, 'tcx> {
    // `methods` are lowered once by `gen_opaque` and shared with both
    // templates, so an unsupported shape is reported once, not twice.
    pub(super) fn gen_opaque_raw(
        &self,
        display_name: String,
        opaque_def: &'tcx OpaqueDef,
        methods: Vec<MethodInfo<'tcx>>,
    ) -> String {
        OpaqueRawTemplate {
            // Declaration site name flows through the same formatter
            // as type references — `#[diplomat::rename]` applied,
            // C# reserved words escaped with `@`.
            name: display_name,
            namespace: self.namespace,
            methods,
            dtor_abi_name: &opaque_def.dtor_abi_name,
        }
        .render()
        .unwrap()
    }

    pub(super) fn gen_opaque_impl(
        &self,
        display_name: String,
        methods: Vec<MethodInfo<'tcx>>,
        uses_pinned_memory: bool,
    ) -> String {
        let properties = self.collect_properties(&methods);
        let indexers = self.collect_indexers(&methods);
        let comparison = self.collect_comparison(&methods);
        let iterator = self.collect_iterator(&methods);
        let iterable = self.collect_iterable(&methods);
        let defer_native_release = iterator
            .as_ref()
            .is_some_and(|method| !method.keep_alive_edges.is_empty());
        let disposed_condition = if defer_native_release {
            "_disposed || _inner.IsNull"
        } else {
            "_inner.IsNull"
        };
        let constructors = self.collect_constructors(&methods);
        // Attr-driven accessors, indexers, the comparator, the
        // iterator/iterable, and constructors render as their own
        // construct, not as a method.
        let methods: Vec<_> = methods
            .into_iter()
            .filter(MethodInfo::renders_as_method)
            .collect();
        self.check_indexer_item_collisions(&indexers, &methods, &properties, &[]);
        self.check_comparison_compare_to_collisions(&comparison, &methods, &properties);

        OpaqueImplTemplate {
            name: display_name,
            namespace: self.namespace,
            methods,
            properties,
            indexers,
            comparison,
            iterator,
            iterable,
            defer_native_release,
            disposed_condition,
            constructors,
            uses_pinned_memory,
        }
        .render()
        .unwrap()
    }
}
