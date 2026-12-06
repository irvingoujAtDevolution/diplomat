//! Trait lowering and C# generation (`interface`, `Raw.DiplomatTraitStruct_*`
//! with embedded `VTable`, and `Diplomat.Trait_*` static trampolines).

use std::collections::HashSet;

use askama::Template;
use diplomat_core::hir::{self, MaybeOwn, ReturnableStructDef, TraitDef, TraitId};

use super::fillable::{DotnetErrorType, DotnetResult};
use super::method::DotnetReturnType;
use super::{DotnetPrimitives, ItemGenContext};

/// Reserved filenames emitted by the `.NET` runtime helper templates. A user
/// trait whose stem matches one of these would collide in `FileMap::add_file`.
const RESERVED_RUNTIME_STEMS: &[&str] = &[
    "BorrowLease",
    "DiplomatBool",
    "DiplomatBorrowedSpan",
    "DiplomatOwnedSliceU8",
    "DiplomatPinnedMemory",
    "DiplomatSliceMutU32",
    "DiplomatSliceMutU8",
    "DiplomatSliceU16",
    "DiplomatSliceU32",
    "DiplomatSliceU8",
    "DiplomatTraitRuntime",
    "DiplomatWrite",
    "NativeLib",
    "RawRustVec",
    "RustHandle",
    "RustVec",
    "Utf8",
];

#[derive(Debug, Clone)]
pub(crate) struct LoweredTraitRef {
    pub(crate) stem: String,
    pub(crate) interface_name: String,
}

pub(crate) struct RenderedTrait {
    pub(crate) stem: String,
    pub(crate) interface_content: String,
    pub(crate) raw_content: String,
    pub(crate) glue_content: String,
}

#[derive(Template)]
#[template(path = "dotnet/trait.interface.cs.jinja", escape = "none")]
struct TraitInterfaceTemplate<'a> {
    namespace: &'a str,
    interface_name: &'a str,
    methods: &'a [DotnetTraitMethod],
}

#[derive(Template)]
#[template(path = "dotnet/trait.raw.cs.jinja", escape = "none")]
struct TraitRawTemplate<'a> {
    namespace: &'a str,
    stem: &'a str,
    methods: &'a [DotnetTraitMethod],
}

#[derive(Template)]
#[template(path = "dotnet/trait.glue.cs.jinja", escape = "none")]
struct TraitGlueTemplate<'a> {
    namespace: &'a str,
    stem: &'a str,
    interface_name: &'a str,
    methods: &'a [DotnetTraitMethod],
}

impl TraitGlueTemplate<'_> {
    fn needs_unsafe(&self) -> bool {
        self.methods.iter().any(DotnetTraitMethod::needs_unsafe)
    }

    fn has_void_methods(&self) -> bool {
        self.methods.iter().any(|m| m.ok.is_none())
    }
}

struct DotnetTraitMethod {
    rust_name: String,
    interface_name: String,
    interface_return_type: String,
    interface_params: String,
    ok: Option<TraitOkValue>,
    raw_result_type: String,
    exception_name: String,
    error_enum_type: String,
    ffi_error_variant: String,
    error_enum_valid_variants: Vec<String>,
    params: Vec<DotnetTraitParam>,
}

struct DotnetTraitParam {
    raw_decl: String,
    managed_expr: String,
    needs_unsafe: bool,
    scoped_borrow: Option<TraitScopedOpaqueBorrow>,
    owned_opaque: Option<TraitOwnedOpaqueParam>,
}

struct TraitOwnedOpaqueParam {
    wrapper_type: String,
    managed_var: String,
    raw_var: String,
    raw_name: String,
    is_optional: bool,
}

struct TraitScopedOpaqueBorrow {
    wrapper_type: String,
    managed_var: String,
    handle_var: String,
    raw_name: String,
    wrapper_kind: &'static str,
    is_optional: bool,
}

struct EnumFieldCheck {
    field_name: String,
    valid_variants: Vec<String>,
}

enum TraitOkValue {
    Primitive(DotnetPrimitives),
    Enum {
        name: String,
        valid_variants: Vec<String>,
    },
    Struct {
        name: String,
        enum_field_checks: Vec<EnumFieldCheck>,
    },
}

fn enum_valid_expr(expr: &str, valid_variants: &[String]) -> String {
    if valid_variants.is_empty() {
        "false".to_string()
    } else {
        format!("{expr} is {}", valid_variants.join(" or "))
    }
}

impl TraitOkValue {
    fn managed_type(&self) -> String {
        match self {
            Self::Primitive(p) => p.to_string(),
            Self::Enum { name, .. } | Self::Struct { name, .. } => name.clone(),
        }
    }

    fn to_raw_expr(&self, expr: &str) -> String {
        match self {
            Self::Struct { .. } => format!("{expr}.AsFFI()"),
            Self::Primitive(_) | Self::Enum { .. } => expr.to_string(),
        }
    }
}

impl DotnetTraitMethod {
    fn needs_unsafe(&self) -> bool {
        self.params.iter().any(|p| p.needs_unsafe)
    }

    fn owned_opaques(&self) -> Vec<&TraitOwnedOpaqueParam> {
        self.params
            .iter()
            .filter_map(|p| p.owned_opaque.as_ref())
            .collect()
    }

    fn scoped_borrows(&self) -> Vec<&TraitScopedOpaqueBorrow> {
        self.params
            .iter()
            .filter_map(|p| p.scoped_borrow.as_ref())
            .collect()
    }

    fn raw_params(&self) -> String {
        self.params
            .iter()
            .map(|p| format!(", {}", p.raw_decl))
            .collect()
    }

    fn error_enum_valid_expr(&self, expr: &str) -> String {
        enum_valid_expr(expr, &self.error_enum_valid_variants)
    }

    fn call_lines(&self) -> Vec<String> {
        let managed_args: Vec<&str> = self
            .params
            .iter()
            .map(|p| p.managed_expr.as_str())
            .collect();
        let call = format!(
            "instance.{}({})",
            self.interface_name,
            managed_args.join(", ")
        );
        let ffi_err_return = format!(
            "return Raw.{}.FromErr({}.{});",
            self.raw_result_type, self.error_enum_type, self.ffi_error_variant
        );

        match &self.ok {
            None => vec![
                format!("{call};"),
                format!("return Raw.{}.FromOk();", self.raw_result_type),
            ],
            Some(ok) => {
                let managed = ok.managed_type();
                let raw_value = ok.to_raw_expr("result");
                let mut lines = vec![format!("{managed} result = {call};")];
                match ok {
                    TraitOkValue::Primitive(_) => {}
                    TraitOkValue::Enum { valid_variants, .. } => {
                        let valid = enum_valid_expr("result", valid_variants);
                        lines.push(format!("if (!({valid})) {{ {ffi_err_return} }}"));
                    }
                    TraitOkValue::Struct {
                        enum_field_checks, ..
                    } => {
                        for check in enum_field_checks {
                            let valid = enum_valid_expr(
                                &format!("result.{}", check.field_name),
                                &check.valid_variants,
                            );
                            lines.push(format!("if (!({valid})) {{ {ffi_err_return} }}"));
                        }
                    }
                }
                lines.push(format!(
                    "return Raw.{}.FromOk({raw_value});",
                    self.raw_result_type
                ));
                lines
            }
        }
    }
}

impl<'ctx, 'tcx> ItemGenContext<'ctx, 'tcx> {
    fn enum_valid_variants(&self, enum_path: &hir::EnumPath) -> Option<(String, Vec<String>)> {
        let def = enum_path.resolve(self.tcx);
        if def.attrs.disable {
            self.errors.push_error(format!(
                "[.NET backend] trait signature references disabled enum `{}`",
                def.name
            ));
            return None;
        }
        let enum_name = self.enum_name(enum_path);
        let variants = def
            .variants
            .iter()
            .map(|v| format!("{enum_name}.{}", self.formatter.fmt_enum_variant(v)))
            .collect();
        Some((enum_name, variants))
    }

    fn validate_struct_for_trait(
        &self,
        struct_def: &'tcx hir::StructDef,
        struct_name: &str,
        context_desc: &str,
    ) -> Option<Vec<EnumFieldCheck>> {
        if struct_def.attrs.disable {
            self.errors.push_error(format!(
                "[.NET backend] {context_desc} references disabled struct `{struct_name}`"
            ));
            return None;
        }
        if struct_def.fields.is_empty() {
            self.errors.push_error(format!(
                "[.NET backend] {context_desc} cannot pass zero-sized struct `{struct_name}` by value"
            ));
            return None;
        }
        // Validate every field is supported by the .NET struct codegen and not disabled.
        let mut enum_checks = Vec::new();
        for field in &struct_def.fields {
            match &field.ty {
                hir::Type::Primitive(p) => {
                    self.lower_primitive(p)?;
                }
                hir::Type::Enum(enum_path) => {
                    let (_, valid_variants) = self.enum_valid_variants(enum_path)?;
                    let field_name = self
                        .formatter
                        .fmt_field_name(field.name.as_str())
                        .into_owned();
                    enum_checks.push(EnumFieldCheck {
                        field_name,
                        valid_variants,
                    });
                }
                other => {
                    self.errors.push_error(format!(
                        "[.NET backend] {context_desc} uses struct `{struct_name}` whose field `{}` \
                         has unsupported type `{other:?}`",
                        field.name
                    ));
                    return None;
                }
            }
        }
        Some(enum_checks)
    }

    fn lower_trait_ok_value(
        &self,
        ty: &hir::Type<hir::InputOnly>,
        trait_name: &str,
        method_name: &str,
    ) -> Option<(TraitOkValue, DotnetReturnType)> {
        match ty {
            hir::Type::Primitive(p) => {
                let primitive = self.lower_primitive(p)?;
                Some((
                    TraitOkValue::Primitive(primitive),
                    DotnetReturnType::Primitive(primitive),
                ))
            }
            hir::Type::Enum(path) => {
                let (name, valid_variants) = self.enum_valid_variants(path)?;
                Some((
                    TraitOkValue::Enum {
                        name: name.clone(),
                        valid_variants,
                    },
                    DotnetReturnType::Enum(name),
                ))
            }
            hir::Type::Struct(path) => {
                let struct_def = path.resolve(self.tcx);
                let name = self.struct_name(path);
                let enum_field_checks = self.validate_struct_for_trait(
                    struct_def,
                    &name,
                    &format!("trait method `{trait_name}::{method_name}` return"),
                )?;
                Some((
                    TraitOkValue::Struct {
                        name: name.clone(),
                        enum_field_checks,
                    },
                    DotnetReturnType::Struct(name),
                ))
            }
            other => {
                self.errors.push_error(format!(
                    "[.NET backend] trait method `{trait_name}::{method_name}` returns an \
                     unsupported `Result` Ok type `{other:?}`; only `()`, supported primitives, \
                     enums, and non-zero-sized by-value structs are supported"
                ));
                None
            }
        }
    }

    fn lower_trait_method(
        &self,
        trait_name: &str,
        method: &'tcx hir::Callback,
        pending_results: &mut Vec<DotnetResult>,
    ) -> Option<(DotnetTraitMethod, Vec<String>)> {
        let rust_name = match &method.name {
            Some(ident) => ident.as_str().to_string(),
            None => {
                self.errors.push_error(format!(
                    "[.NET backend] trait `{trait_name}` has an unnamed method"
                ));
                return None;
            }
        };
        if method.param_self.is_none() {
            self.errors.push_error(format!(
                "[.NET backend] trait method `{trait_name}::{rust_name}` must take a `self` receiver"
            ));
            return None;
        }

        let (ok, ok_ret_ty, err_enum_path) = match &*method.output {
            hir::ReturnType::Fallible(ok_ty, Some(hir::Type::Enum(err_enum))) => {
                let (ok, ok_ret_ty) = match ok_ty {
                    hir::SuccessType::Unit => (None, DotnetReturnType::Unit),
                    hir::SuccessType::OutType(ty) => {
                        let (value, ret_ty) =
                            self.lower_trait_ok_value(ty, trait_name, &rust_name)?;
                        (Some(value), ret_ty)
                    }
                    other => {
                        self.errors.push_error(format!(
                            "[.NET backend] trait method `{trait_name}::{rust_name}` has \
                             unsupported `Result` success type `{other:?}`"
                        ));
                        return None;
                    }
                };
                (ok, ok_ret_ty, err_enum)
            }
            other => {
                self.errors.push_error(format!(
                    "[.NET backend] trait method `{trait_name}::{rust_name}` must return \
                     `Result<T, E>` where `E` is an enum with a `#[diplomat::attr(*, ffi_error)]` \
                     variant. Found: {other:?}"
                ));
                return None;
            }
        };

        let (error_enum_type, error_enum_valid_variants) =
            self.enum_valid_variants(err_enum_path)?;
        let err_enum_def = err_enum_path.resolve(self.tcx);
        let Some(ffi_variant) = err_enum_def.variants.iter().find(|v| v.attrs.ffi_error) else {
            self.errors.push_error(format!(
                "[.NET backend] trait method `{trait_name}::{rust_name}` error enum \
                 `{error_enum_type}` must mark one variant with `#[diplomat::attr(*, ffi_error)]`"
            ));
            return None;
        };
        let ffi_error_variant = self.formatter.fmt_enum_variant(ffi_variant).into_owned();
        let error_type = DotnetErrorType::Enum(error_enum_type.clone());
        let exception_name = error_type.exception_name(self.exception_trim_suffix);
        let result_struct = DotnetResult::new(
            self.namespace.to_string(),
            ok_ret_ty,
            error_type,
            exception_name.clone(),
        );
        let raw_result_type = result_struct.result_struct_name.to_string();
        pending_results.push(result_struct);

        let interface_name = self.formatter.fmt_trait_method_name(method).into_owned();
        let interface_return_type = ok
            .as_ref()
            .map_or_else(|| "void".to_string(), TraitOkValue::managed_type);

        let mut interface_params = Vec::with_capacity(method.params.len());
        let mut signature_param_types = Vec::with_capacity(method.params.len());
        let mut params = Vec::with_capacity(method.params.len());

        for (index, param) in method.params.iter().enumerate() {
            let raw_name = format!("arg{index}");
            let iface_param_name = match &param.name {
                Some(n) => self.formatter.fmt_param_name(n.as_str()).into_owned(),
                None => raw_name.clone(),
            };
            let (iface_ty, raw_decl, managed_expr, needs_unsafe, scoped_borrow, owned_opaque) =
                match &param.ty {
                    hir::Type::Primitive(p) => {
                        let primitive = self.lower_primitive(p)?;
                        let raw_decl = if primitive.is_bool() {
                            format!("[MarshalAs(UnmanagedType.U1)] bool {raw_name}")
                        } else {
                            format!("{primitive} {raw_name}")
                        };
                        (primitive.to_string(), raw_decl, raw_name, false, None, None)
                    }
                    hir::Type::Enum(path) => {
                        let (ty, _) = self.enum_valid_variants(path)?;
                        let raw_decl = format!("{ty} {raw_name}");
                        (ty, raw_decl, raw_name, false, None, None)
                    }
                    hir::Type::Struct(path) => match path.resolve(self.tcx) {
                        ReturnableStructDef::Struct(def) => {
                            let ty = self.returnable_struct_name(path)?;
                            self.validate_struct_for_trait(
                                def,
                                &ty,
                                &format!("trait method `{trait_name}::{rust_name}` parameter"),
                            )?;
                            let raw_decl = format!("Raw.{ty} {raw_name}");
                            let managed_expr = format!("{ty}.FromFFI({raw_name})");
                            (ty, raw_decl, managed_expr, false, None, None)
                        }
                        ReturnableStructDef::OutStruct(def) => {
                            self.errors.push_error(format!(
                                "[.NET backend] trait method `{trait_name}::{rust_name}` takes \
                                 unsupported out-struct parameter `{}`",
                                def.name
                            ));
                            return None;
                        }
                        _ => {
                            self.errors.push_error(format!(
                                "[.NET backend] trait method `{trait_name}::{rust_name}` takes \
                                 unsupported struct parameter"
                            ));
                            return None;
                        }
                    },
                    hir::Type::Slice(slice) => match slice {
                        hir::Slice::Str(_, hir::StringEncoding::Utf8) => (
                            "string".to_string(),
                            format!("DiplomatSliceU8 {raw_name}"),
                            format!("DiplomatTraitRuntime.CopyUtf8({raw_name})"),
                            false,
                            None,
                            None,
                        ),
                        hir::Slice::Str(_, hir::StringEncoding::UnvalidatedUtf8) => (
                            "byte[]".to_string(),
                            format!("DiplomatSliceU8 {raw_name}"),
                            format!("DiplomatTraitRuntime.CopyU8({raw_name})"),
                            false,
                            None,
                            None,
                        ),
                        hir::Slice::Str(_, hir::StringEncoding::UnvalidatedUtf16) => (
                            "string".to_string(),
                            format!("DiplomatSliceU16 {raw_name}"),
                            format!("DiplomatTraitRuntime.CopyUtf16({raw_name})"),
                            false,
                            None,
                            None,
                        ),
                        hir::Slice::Primitive(MaybeOwn::Borrow(borrow), prim)
                            if borrow.mutability == hir::Mutability::Immutable =>
                        {
                            match self.lower_primitive(prim)? {
                                DotnetPrimitives::Byte => (
                                    "byte[]".to_string(),
                                    format!("DiplomatSliceU8 {raw_name}"),
                                    format!("DiplomatTraitRuntime.CopyU8({raw_name})"),
                                    false,
                                    None,
                                    None,
                                ),
                                DotnetPrimitives::UShort => (
                                    "ushort[]".to_string(),
                                    format!("DiplomatSliceU16 {raw_name}"),
                                    format!("DiplomatTraitRuntime.CopyU16({raw_name})"),
                                    false,
                                    None,
                                    None,
                                ),
                                DotnetPrimitives::UInt => (
                                    "uint[]".to_string(),
                                    format!("DiplomatSliceU32 {raw_name}"),
                                    format!("DiplomatTraitRuntime.CopyU32({raw_name})"),
                                    false,
                                    None,
                                    None,
                                ),
                                other => {
                                    self.errors.push_error(format!(
                                        "[.NET backend] trait method `{trait_name}::{rust_name}` \
                                         takes unsupported slice element type `{other}`; `&[u8]`, \
                                         `&[u16]`, and `&[u32]` are supported"
                                    ));
                                    return None;
                                }
                            }
                        }
                        other => {
                            self.errors.push_error(format!(
                                "[.NET backend] trait method `{trait_name}::{rust_name}` takes \
                                 unsupported slice parameter `{other:?}`"
                            ));
                            return None;
                        }
                    },
                    hir::Type::Opaque(path) => {
                        let opaque_def = path.resolve(self.tcx);
                        let ty = self.opaque_name(path);
                        if opaque_def.attrs.disable {
                            self.errors.push_error(format!(
                                "[.NET backend] trait method `{trait_name}::{rust_name}` \
                                 references disabled opaque `{ty}`"
                            ));
                            return None;
                        }
                        let raw_decl = format!("Raw.{ty}* {raw_name}");
                        let is_optional = path.is_optional();
                        let iface_ty = if is_optional {
                            format!("{ty}?")
                        } else {
                            ty.clone()
                        };
                        let managed_var = format!("managedArg{index}");
                        if path.is_owned() {
                            if path
                                .lifetimes
                                .lifetimes()
                                .any(|lt| matches!(lt, hir::MaybeStatic::NonStatic(_)))
                            {
                                self.errors.push_error(format!(
                                    "[.NET backend] trait method `{trait_name}::{rust_name}` takes \
                                     owned opaque `{ty}` carrying a non-'static borrow; that borrow \
                                     could outlive the trait call"
                                ));
                                return None;
                            }
                            let owned = TraitOwnedOpaqueParam {
                                wrapper_type: ty,
                                managed_var: managed_var.clone(),
                                raw_var: format!("rawArg{index}"),
                                raw_name,
                                is_optional,
                            };
                            (iface_ty, raw_decl, managed_var, true, None, Some(owned))
                        } else {
                            if !opaque_def.attrs.manually_disposable {
                                self.errors.push_error(format!(
                                    "[.NET backend] trait method `{trait_name}::{rust_name}` takes \
                                     borrowed opaque `{ty}`, which is disposed when the method \
                                     returns; mark `{ty}` `#[diplomat::attr(dotnet, manually_disposable)]` \
                                     so it cannot hand out retained borrows that outlive the call"
                                ));
                                return None;
                            }
                            let wrapper_kind = match path.owner.mutability() {
                                hir::Mutability::Immutable => "WrapperKind.SharedView",
                                hir::Mutability::Mutable => "WrapperKind.ExclusiveView",
                            };
                            let borrow = TraitScopedOpaqueBorrow {
                                wrapper_type: ty,
                                managed_var: managed_var.clone(),
                                handle_var: format!("arg{index}Handle"),
                                raw_name,
                                wrapper_kind,
                                is_optional,
                            };
                            (iface_ty, raw_decl, managed_var, true, Some(borrow), None)
                        }
                    }
                    other => {
                        self.errors.push_error(format!(
                            "[.NET backend] trait method `{trait_name}::{rust_name}` takes \
                             unsupported parameter type `{other:?}`"
                        ));
                        return None;
                    }
                };

            signature_param_types.push(iface_ty.clone());
            interface_params.push(format!("{iface_ty} {iface_param_name}"));
            params.push(DotnetTraitParam {
                raw_decl,
                managed_expr,
                needs_unsafe,
                scoped_borrow,
                owned_opaque,
            });
        }

        Some((
            DotnetTraitMethod {
                rust_name,
                interface_name,
                interface_return_type,
                interface_params: interface_params.join(", "),
                ok,
                raw_result_type,
                exception_name,
                error_enum_type,
                ffi_error_variant,
                error_enum_valid_variants,
                params,
            },
            signature_param_types,
        ))
    }

    fn lower_trait(
        &self,
        id: TraitId,
        trait_def: &'tcx TraitDef,
        used_public_names: &mut HashSet<String>,
    ) -> Option<RenderedTrait> {
        let _guard = self.errors.set_context_ty((&trait_def.name).into());
        let stem = self.formatter.fmt_trait_ident(id).into_owned();
        let interface_name = self.formatter.fmt_trait_name(id).into_owned();

        if RESERVED_RUNTIME_STEMS.contains(&stem.as_str()) {
            self.errors.push_error(format!(
                "[.NET backend] trait `{stem}` collides with reserved generated helper `{stem}.cs`; \
                 rename the trait with `#[diplomat::attr(dotnet, rename = \"...\")]`"
            ));
            return None;
        }
        if !used_public_names.insert(stem.clone()) {
            self.errors.push_error(format!(
                "[.NET backend] trait `{stem}` collides with another generated type or trait named `{stem}`"
            ));
            return None;
        }
        if trait_def.has_disabled_methods {
            self.errors.push_error(format!(
                "[.NET backend] trait `{stem}` has one or more disabled methods; disabling \
                 individual trait methods desynchronizes the C ABI VTable layout. Disable the \
                 entire trait instead"
            ));
            return None;
        }
        if trait_def.lifetimes.num_lifetimes() != 0 {
            self.errors.push_error(format!(
                "[.NET backend] trait `{stem}` declares lifetime parameters, which are not \
                 supported yet"
            ));
            return None;
        }

        let mut methods = Vec::with_capacity(trait_def.methods.len());
        let mut pending_results = Vec::new();
        let mut seen_signatures: HashSet<(String, Vec<String>)> = HashSet::new();
        let mut all_ok = true;

        for method in &trait_def.methods {
            match self.lower_trait_method(&stem, method, &mut pending_results) {
                Some((lowered, param_types)) => {
                    if !seen_signatures.insert((lowered.interface_name.clone(), param_types)) {
                        self.errors.push_error(format!(
                            "[.NET backend] trait `{stem}` has duplicate C# interface method \
                             signature `{}`",
                            lowered.interface_name
                        ));
                        all_ok = false;
                    } else {
                        methods.push(lowered);
                    }
                }
                None => {
                    all_ok = false;
                }
            }
        }

        // Whole-trait rejection: never emit a partial VTable with fewer slots than Rust.
        if !all_ok {
            return None;
        }

        {
            let mut registry = self.result_struct_registry.borrow_mut();
            for result in pending_results {
                registry.insert(result.key(), result);
            }
        }

        let interface_content = TraitInterfaceTemplate {
            namespace: self.namespace,
            interface_name: &interface_name,
            methods: &methods,
        }
        .render()
        .expect("Failed to render trait interface template");

        let raw_content = TraitRawTemplate {
            namespace: self.namespace,
            stem: &stem,
            methods: &methods,
        }
        .render()
        .expect("Failed to render trait raw template");

        let glue_content = TraitGlueTemplate {
            namespace: self.namespace,
            stem: &stem,
            interface_name: &interface_name,
            methods: &methods,
        }
        .render()
        .expect("Failed to render trait glue template");

        self.valid_traits.borrow_mut().insert(
            id,
            LoweredTraitRef {
                stem: stem.clone(),
                interface_name,
            },
        );

        Some(RenderedTrait {
            stem,
            interface_content,
            raw_content,
            glue_content,
        })
    }

    pub(crate) fn render_all_traits(&self) -> Vec<RenderedTrait> {
        // Pre-seed with all non-disabled type names so trait stems cannot collide
        // with any generated class/struct/enum filename or public type name.
        let mut used_public_names: HashSet<String> = self
            .tcx
            .all_types()
            .filter(|(_, ty)| !ty.attrs().disable)
            .map(|(id, _)| {
                self.formatter
                    .fmt_type_name(id)
                    .trim_start_matches('@')
                    .to_string()
            })
            .collect();

        let mut rendered = Vec::new();
        for (id, trait_def) in self.tcx.all_traits() {
            if trait_def.attrs.disable {
                continue;
            }
            if let Some(tr) = self.lower_trait(id, trait_def, &mut used_public_names) {
                rendered.push(tr);
            }
        }
        rendered
    }

    pub(super) fn lookup_valid_trait(&self, id: TraitId) -> Option<LoweredTraitRef> {
        self.valid_traits.borrow().get(&id).cloned()
    }
}
