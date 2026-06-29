//! Struct-type codegen.
//!
//! Two outputs per `StructDef`, mirroring the opaque split:
//!
//! 1. **Raw layer** (`Raw<Name>.cs`) — `[StructLayout(Sequential)]` struct
//!    holding the public fields by value, plus `[DllImport]` declarations
//!    for the struct's methods.
//! 2. **Idiomatic layer** (`<Name>.cs`) — public C# `partial struct` with
//!    PascalCase fields and wrapper methods that forward to the raw layer
//!    via `AsFFI()` / `FromFFI(...)` bridge helpers.
//!
//! No `IDisposable`, no `_inner`, no destructor — value type, GC handles
//! cleanup. The bridge methods exist because the raw and idiomatic structs
//! are *separate* C# types (in `Raw.X` vs `X` namespaces) even though they
//! share `[StructLayout(Sequential)]` layout.

use std::collections::BTreeMap;

use askama::Template;
use diplomat_core::hir::{self, Lifetime, MaybeStatic, StructDef};

use crate::dotnet::r#gen::method::{self, MethodInfo, PropertyInfo};
use crate::dotnet::r#gen::{DotnetPrimitives, ItemGenContext};

// ─────────────────────────────────────────────────────────────────────────────
// Shared field view (used by both raw and idiomatic templates)
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Clone)]
pub(super) struct StructField {
    /// PascalCase C# field name (e.g. `X`, `Y`), already run through the
    /// formatter so the template can drop it in verbatim.
    name: String,
    field_type: StructFieldType,
}

/// Field type that templates render verbatim. Enums use the same C# type
/// name on both the raw and idiomatic side (they're declared once in the
/// project namespace, not under `Raw.`), and they P/Invoke as their
/// underlying integer with zero ceremony.
#[derive(Clone)]
enum StructFieldType {
    Primitive(DotnetPrimitives),
    Enum(String),
    /// A borrowed opaque reference (`&'a T`). The idiomatic field holds the
    /// managed wrapper class; the raw field holds `Raw.T*`.
    OpaqueRef(String),
}

impl StructFieldType {
    /// True only for `bool` — used to gate `[MarshalAs(UnmanagedType.U1)]`
    /// on the field. Enums never need this; C#'s default marshaling already
    /// matches Rust's discriminant width.
    fn is_bool(&self) -> bool {
        matches!(self, Self::Primitive(p) if p.is_bool())
    }

    fn is_opaque_ref(&self) -> bool {
        matches!(self, Self::OpaqueRef(_))
    }
}

impl std::fmt::Display for StructFieldType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Primitive(p) => p.fmt(f),
            Self::Enum(name) => f.write_str(name),
            Self::OpaqueRef(name) => f.write_str(name),
        }
    }
}

/// A generated `FieldsForLifetimeX()` method on the idiomatic struct.
///
/// Each method returns `object[]` containing the GC-rooted managed wrappers
/// for every opaque field that directly carries the named lifetime. Method
/// codegen calls these when building keep-alive edge arrays for borrowed
/// returns that borrow through this struct's lifetime.
#[derive(Clone)]
pub(super) struct LifetimeFieldsMethod {
    /// PascalCase lifetime name (e.g. `"A"` for `'a`, `"Body"` for `'body`).
    pub(super) lifetime_name: String,
    /// C# field names whose values carry this lifetime.
    pub(super) field_names: Vec<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// Templates
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Template)]
#[template(path = "dotnet/struct.raw.cs.jinja", escape = "none")]
struct RawStructTemplate<'ctx, 'tcx> {
    /// C#-side name after `#[diplomat::rename]` + keyword escaping.
    name: String,
    fields: Vec<StructField>,
    methods: Vec<MethodInfo<'tcx>>,
    namespace: &'ctx str,
    /// True when any field renders as a pointer (`Raw.T*`) in the raw struct,
    /// requiring the struct declaration to be marked `unsafe`.
    has_pointer_fields: bool,
}

#[derive(Template)]
#[template(path = "dotnet/struct.impl.cs.jinja", escape = "none")]
struct ImplStructTemplate<'ctx, 'tcx> {
    /// C#-side name after `#[diplomat::rename]` + keyword escaping.
    name: String,
    namespace: &'ctx str,
    fields: Vec<StructField>,
    methods: Vec<MethodInfo<'tcx>>,
    properties: Vec<PropertyInfo>,
    /// Per-lifetime list of field names to expose via `FieldsForLifetimeX()`.
    /// Empty when no opaque-ref fields exist.
    lifetime_fields_methods: Vec<LifetimeFieldsMethod>,
    /// True when the struct has at least one opaque-ref field. Suppresses
    /// `[StructLayout(Sequential)]` on the idiomatic struct (which cannot be
    /// Sequential when it holds managed reference-type fields).
    has_opaque_fields: bool,
}

// ─────────────────────────────────────────────────────────────────────────────
// Codegen entry points
// ─────────────────────────────────────────────────────────────────────────────

impl<'ctx, 'tcx> ItemGenContext<'ctx, 'tcx> {
    // `fields` and `methods` are lowered once by `gen_struct` and shared with
    // both templates, so an unsupported shape is reported once, not twice.
    pub(super) fn gen_struct_raw(
        &self,
        display_name: String,
        fields: Vec<StructField>,
        methods: Vec<MethodInfo<'tcx>>,
    ) -> String {
        let has_pointer_fields = fields.iter().any(|f| f.field_type.is_opaque_ref());
        RawStructTemplate {
            namespace: self.namespace,
            name: display_name,
            fields,
            methods,
            has_pointer_fields,
        }
        .render()
        .expect("Failed to render struct raw template")
    }

    pub(super) fn gen_struct_impl(
        &self,
        display_name: String,
        fields: Vec<StructField>,
        methods: Vec<MethodInfo<'tcx>>,
        lifetime_fields_methods: Vec<LifetimeFieldsMethod>,
    ) -> String {
        let properties = method::collect_properties(&methods);
        let has_opaque_fields = fields.iter().any(|f| f.field_type.is_opaque_ref());

        ImplStructTemplate {
            name: display_name,
            namespace: self.namespace,
            fields,
            methods,
            properties,
            lifetime_fields_methods,
            has_opaque_fields,
        }
        .render()
        .expect("Failed to render struct impl template")
    }

    /// Lower a struct's fields into the `StructField` view used by both raw
    /// and idiomatic templates. Returns `None` (after recording a diagnostic)
    /// for a field type the regular struct templates can't represent, so the
    /// caller skips the whole struct.
    pub(super) fn lower_fields(&self, struct_def: &'tcx StructDef) -> Option<Vec<StructField>> {
        struct_def
            .fields
            .iter()
            .map(|field| {
                let field_type = match &field.ty {
                    hir::Type::Primitive(p) => StructFieldType::Primitive(self.lower_primitive(p)?),
                    hir::Type::Enum(enum_path) => StructFieldType::Enum(self.enum_name(enum_path)),
                    hir::Type::Opaque(opaque_path) => {
                        let name = self
                            .formatter
                            .fmt_type_name(opaque_path.tcx_id.into())
                            .into_owned();
                        StructFieldType::OpaqueRef(name)
                    }
                    other => {
                        self.errors.push_error(format!(
                            "[.NET backend] struct field `{}` has unsupported type {:?}; \
                             only primitive, enum, and borrowed opaque fields are supported",
                            field.name, other
                        ));
                        return None;
                    }
                };
                Some(StructField {
                    name: self
                        .formatter
                        .fmt_field_name(field.name.as_str())
                        .into_owned(),
                    field_type,
                })
            })
            .collect()
    }

    /// Compute `FieldsForLifetimeX()` methods for a struct's opaque-ref fields.
    ///
    /// For each lifetime in the struct, collects the names of opaque fields
    /// that carry that lifetime. Only the directly-carrying fields are included;
    /// transitivity is handled by method codegen (via [`BorrowingParamVisitor`]).
    pub(super) fn lower_lifetime_fields_methods(
        &self,
        struct_def: &'tcx StructDef,
        fields: &[StructField],
    ) -> Vec<LifetimeFieldsMethod> {
        // Map from def-lifetime to C# field names carrying it.
        let mut lt_to_fields: BTreeMap<Lifetime, Vec<String>> = BTreeMap::new();

        for (field_def, field) in struct_def.fields.iter().zip(fields.iter()) {
            if !field.field_type.is_opaque_ref() {
                continue;
            }
            for lt in field_def.ty.lifetimes() {
                let MaybeStatic::NonStatic(lt) = lt else {
                    continue;
                };
                lt_to_fields
                    .entry(lt)
                    .or_default()
                    .push(field.name.clone());
            }
        }

        if lt_to_fields.is_empty() {
            return Vec::new();
        }

        let env = &struct_def.lifetimes;
        lt_to_fields
            .into_iter()
            .map(|(lt, field_names)| {
                let lt_name = capitalize_first(env.fmt_lifetime(lt).as_ref());
                // Deduplicate: a field with two uses of the same lifetime only
                // needs to appear once (e.g. `foo: &'a Foo<'a>`).
                let mut seen = std::collections::HashSet::new();
                let field_names = field_names
                    .into_iter()
                    .filter(|n| seen.insert(n.clone()))
                    .collect();
                LifetimeFieldsMethod {
                    lifetime_name: lt_name,
                    field_names,
                }
            })
            .collect()
    }
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
    }
}
