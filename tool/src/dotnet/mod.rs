//! .NET backend for Diplomat.
//!
//! Generates C# bindings that call into the Diplomat-generated C ABI via
//! P/Invoke (`[DllImport]` externs with the `Cdecl` calling convention).
//! Opaque Rust handles map to `IDisposable` partial classes backed by
//! `RustHandle<T>`, which records whether C# or Rust owns the pointer. Slices
//! and strings copy across the boundary; callbacks are pinned via `GCHandle`.
//!
//! This file is the entry point that the Diplomat CLI dispatches to. Codegen
//! itself lives in [`gen`] and naming/type-formatting concerns live in
//! [`formatter`].
//!
//! ## Borrowing / lifetime model
//!
//! The backend does not encode Rust lifetimes in C# types. It uses HIR
//! lifetime-edge analysis to root supported borrowed outputs and reject the
//! unsafe cases:
//!
//! * `&[u8]` / `&[u32]` / `&DiplomatStr` params are pinned with `fixed (...)`
//!   (or copied into a pinned `byte[]`) for the call and unpinned immediately
//!   after. When an owned opaque success return borrows a `&[u8]` / `&[u32]`
//!   param, that param instead surfaces as `ReadOnlyMemory` and is pinned via
//!   `DiplomatPinnedMemory`, rooted as a keep-alive edge and unpinned after the
//!   Rust destructor runs. String params and other borrow positions (borrowed
//!   errors, Option-wrapped or non-opaque returns) are still rejected with a
//!   diagnostic. Because `ReadOnlyMemory` / `MemoryHandle` need the
//!   `System.Memory` package on the netstandard2.0 / .NET Framework floor, the
//!   `DiplomatPinnedMemory` helper and its `Dispose` sweep are emitted only when
//!   a run actually pins (see `uses_pinned_memory`), so runs that never borrow a
//!   slice don't inherit the dependency.
//! * Borrowed opaque returns (`&T`, `&mut T`, `Option<&T>`) use non-owning
//!   handles plus keep-alive edges.
//! * Borrowed opaque errors (`Result<_, &E>`) are rejected; without a success
//!   arm to carry keep-alive edges, `Dispose` would call `Destroy` on a pointer
//!   Rust still owns (double-free).
//! * Lifetime-carrying owned returns (`Box<T<'a>>`) from opaque wrappers get
//!   XML lifetime remarks.

use askama::Template;
use diplomat_core::hir::{BackendAttrSupport, DocsUrlGenerator, TypeContext};
use heck::ToUpperCamelCase;
use serde::{Deserialize, Serialize};

use crate::{dotnet::formatter::DotnetFormatter, Config, ErrorStore, FileMap};

mod formatter;
mod gen;

// ─────────────────────────────────────────────────────────────────────────────
// Runtime helpers — emitted once per generation run, independent of HIR.
// ─────────────────────────────────────────────────────────────────────────────

/// `DiplomatSliceU8` — the `repr(C)` fat pointer that crosses the FFI
/// boundary for every `&DiplomatStr` / `&[u8]` param. Namespace is
/// project-specific, so this is templated rather than `include_str!`'d.
#[derive(Template)]
#[template(path = "dotnet/DiplomatSliceU8.cs.jinja", escape = "none")]
struct DiplomatSliceU8Template<'a> {
    namespace: &'a str,
}

/// `DiplomatSliceMutU8` — the mutable counterpart, used for `&mut [u8]`
/// params. Same layout as `DiplomatSliceU8`; the distinct C# type keeps
/// the binding's intent (read-only vs writeable) clear at the call site.
#[derive(Template)]
#[template(path = "dotnet/DiplomatSliceMutU8.cs.jinja", escape = "none")]
struct DiplomatSliceMutU8Template<'a> {
    namespace: &'a str,
}

#[derive(Template)]
#[template(path = "dotnet/DiplomatSliceU32.cs.jinja", escape = "none")]
struct DiplomatSliceU32Template<'a> {
    namespace: &'a str,
}

#[derive(Template)]
#[template(path = "dotnet/DiplomatSliceMutU32.cs.jinja", escape = "none")]
struct DiplomatSliceMutU32Template<'a> {
    namespace: &'a str,
}

/// `DiplomatWriteable` — caller-provided buffer Rust appends UTF-8 bytes
/// into. Carries function pointers for `flush` and `grow` callbacks so
/// Rust can ask C# to enlarge the buffer when it runs out. Used for
/// every "return string" API on the Rust side (`fn foo(&self, write: &mut DiplomatWrite)`).
#[derive(Template)]
#[template(path = "dotnet/DiplomatWriteable.cs.jinja", escape = "none")]
struct DiplomatWriteableTemplate<'a> {
    namespace: &'a str,
}

/// `DiplomatNativeLib` — the single shared `[DllImport]` library-name
/// constant referenced by every raw extern. Emitted once so the
/// iOS-vs-other `#if __IOS__` block isn't duplicated per type.
#[derive(Template)]
#[template(path = "dotnet/NativeLib.cs.jinja", escape = "none")]
struct NativeLibTemplate<'a> {
    namespace: &'a str,
    dylib_name: &'a str,
}

/// `RustHandle<T>` — a pointer that carries its own free decision (owned
/// runs the destructor, borrowed doesn't), so a borrow-returning wrapper
/// doesn't need an ownership flag field.
#[derive(Template)]
#[template(path = "dotnet/RustHandle.cs.jinja", escape = "none")]
struct RustHandleTemplate<'a> {
    namespace: &'a str,
}

/// `DiplomatPinnedMemory` — pins a caller `ReadOnlyMemory` buffer while a
/// Rust value borrows it, and unpins when the borrowing wrapper is disposed.
#[derive(Template)]
#[template(path = "dotnet/DiplomatPinnedMemory.cs.jinja", escape = "none")]
struct DiplomatPinnedMemoryTemplate<'a> {
    namespace: &'a str,
}

pub(crate) fn attr_support() -> BackendAttrSupport {
    let mut a = BackendAttrSupport::default();

    // Conservative defaults — flip to `true` as features land in `gen`.
    //
    // `namespacing = false` because every generated file lands in the
    // single configured root namespace (`{namespace}.Raw` for the raw
    // layer, `{namespace}` for the idiomatic layer). HIR
    // `#[diplomat::attr(*, namespace = "...")]` annotations would flatten
    // silently otherwise, producing wrong APIs / type collisions.
    a.namespacing = false;
    a.memory_sharing = false;
    a.non_exhaustive_structs = true;
    a.method_overloading = true;
    a.utf8_strings = true;
    a.utf16_strings = false;
    // `option` and `mutable_slices` are advertised but coverage is
    // narrower than the flag suggests:
    //   - `mutable_slices`: only `&mut [DiplomatByte]`, `&mut [u8]`, and
    //     `&mut [u32]` lower today; other primitive element types report a
    //     diagnostic in the slice-primitive arm of `gen::method::lower_input`.
    //   - `option`: works for primitive / enum / struct success values;
    //     unsupported non-primitive struct fields report a diagnostic during
    //     struct codegen.
    // The granularity needed to express this in `attr_support` doesn't
    // exist (no per-primitive flag), so we keep the broad flags `true`
    // and document the gaps here + via the diagnostics themselves.
    a.option = true;
    a.mutable_slices = true;
    // `static_slices` and `owned_slices` would advertise support for
    // `&'static [T]` / `Box<[T]>` style inputs and outputs. The backend
    // reports diagnostics on those paths today (see `method.rs` slice arms),
    // so we tell the HIR validator to reject them at lowering.
    a.static_slices = false;
    a.owned_slices = false;

    a.constructors = true;
    a.named_constructors = true;
    a.fallible_constructors = false;
    a.accessors = true;
    a.static_accessors = true;
    a.stringifiers = true;
    a.comparators = true;
    a.iterators = true;
    a.iterables = true;
    a.indexing = true;
    a.callbacks = false;
    a.traits = false;
    a.custom_errors = false;
    a.traits_are_send = false;
    a.traits_are_sync = false;
    a.generate_mocking_interface = false;

    a
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct DotnetConfig {
    /// Root .NET namespace for the generated bindings (e.g. `Icu4x`).
    pub namespace: Option<String>,
    /// The native library name passed to `LibraryImport`. Defaults to the
    /// crate's `lib_name`.
    pub dylib_name: Option<String>,
    /// Suffix trimmed when generating exception names from error types,
    /// e.g. trimming `Error` so `FooError` -> `FooException`.
    pub exception_trim_suffix: Option<String>,
    /// Error method used for exception messages, e.g. `ToDisplay`.
    pub exception_message_method: Option<String>,
    /// Prefix identifying property getters, e.g. `get_`.
    pub getters_prefix: Option<String>,
    /// Prefix identifying property setters, e.g. `set_`.
    pub setters_prefix: Option<String>,
    /// If `true`, emit a `.csproj` scaffold next to the generated sources.
    pub scaffold: Option<bool>,
}

impl DotnetConfig {
    pub fn set(&mut self, key: &str, value: toml::Value) {
        match key {
            "namespace" if value.is_str() => {
                self.namespace = value.as_str().map(str::to_string);
            }
            "dylib_name" | "native_lib" if value.is_str() => {
                self.dylib_name = value.as_str().map(str::to_string);
            }
            "exception_trim_suffix" | "exceptions.trim_suffix" if value.is_str() => {
                self.exception_trim_suffix = value.as_str().map(str::to_string);
            }
            "exception_message_method" | "exceptions.error_message_method" if value.is_str() => {
                self.exception_message_method = value.as_str().map(str::to_string);
            }
            "getters_prefix" | "properties.getters_prefix" if value.is_str() => {
                self.getters_prefix = value.as_str().map(str::to_string);
            }
            "setters_prefix" | "properties.setters_prefix" if value.is_str() => {
                self.setters_prefix = value.as_str().map(str::to_string);
            }
            "scaffold" => {
                self.scaffold = value
                    .as_bool()
                    .or_else(|| value.as_str().map(|v| v == "true"));
            }
            _ => {}
        }
    }
}

/// Normalize a rendered template into the on-disk shape we check in:
/// LF-only line endings (templates may be checked out as CRLF on
/// Windows via `core.autocrlf`), no trailing whitespace per line
/// (Jinja indent-then-include patterns leave stray spaces on
/// otherwise-blank lines). Preserves a trailing newline if the
/// rendered string had one. Keeps `git diff --check` clean across
/// platforms.
fn normalize_output(rendered: String) -> String {
    let trailing_newline = rendered.ends_with('\n');
    let mut out: String = rendered
        .split('\n')
        .map(|line| line.trim_end())
        .collect::<Vec<_>>()
        .join("\n");
    if !trailing_newline && out.ends_with('\n') {
        out.pop();
    }
    out
}

fn add_cs_file(files: &FileMap, name: String, rendered: String) {
    files.add_file(name, normalize_output(rendered));
}

pub(crate) fn run<'tcx>(
    tcx: &'tcx TypeContext,
    config: &'tcx Config,
    docs_url_gen: &'tcx DocsUrlGenerator,
) -> (FileMap, ErrorStore<'tcx, String>) {
    let files = FileMap::default();
    let errors: ErrorStore<'tcx, String> = ErrorStore::default();
    let formatter = DotnetFormatter::new(tcx, config, docs_url_gen);

    let lib_name = config
        .shared_config
        .lib_name
        .clone()
        .or_else(|| config.dotnet_config.dylib_name.clone())
        .expect("Missing required field `lib_name` in [shared] or `native_lib`/`dylib_name` in .NET config");

    let dylib_name = config
        .dotnet_config
        .dylib_name
        .clone()
        .unwrap_or_else(|| lib_name.clone());

    let namespace = config
        .dotnet_config
        .namespace
        .clone()
        .unwrap_or_else(|| lib_name.to_upper_camel_case());

    let ctx = gen::ItemGenContext {
        tcx,
        formatter: &formatter,
        errors: &errors,
        docs_url_gen,
        lib_name: &lib_name,
        dylib_name: &dylib_name,
        namespace: &namespace,
        exception_trim_suffix: config.dotnet_config.exception_trim_suffix.as_deref(),
        exception_message_method: config.dotnet_config.exception_message_method.as_deref(),
        getters_prefix: config.dotnet_config.getters_prefix.as_deref(),
        setters_prefix: config.dotnet_config.setters_prefix.as_deref(),
        result_struct_registry: std::cell::RefCell::new(std::collections::HashMap::new()),
        option_struct_registry: std::cell::RefCell::new(std::collections::HashMap::new()),
        callback_struct_registry: std::cell::RefCell::new(std::collections::HashMap::new()),
    };

    /*
     * Raw represents the layer of C# that directly manipulates the C ABI. It is expected to be unsafe and low-level, and is not intended for direct consumption by end-users.
     * The content layer represents the safe, idiomatic C# API that end-users will interact with.
     * It may wrap or compose multiple raw items, and should prioritize usability and safety.
     */
    let (uses_pinned_memory, rendered_types) = ctx.render_all_types();
    for rendered in rendered_types {
        let file_name = format!("{}.cs", rendered.display_name);
        if let Some(raw) = rendered.raw {
            add_cs_file(&files, format!("Raw{}.cs", rendered.display_name), raw);
        }
        add_cs_file(&files, file_name, rendered.content);
    }

    // Emit result structs + their exception classes. One exception per
    // unique error type, dedup'd via a HashSet on the way through. The
    // key uses `dedup_key()` (variant-tag prefixed) rather than the
    // bare display name, so an opaque `Foo` and a struct `Foo` are not
    // collapsed into one exception class.
    let mut emitted_exceptions: std::collections::HashSet<String> =
        std::collections::HashSet::new();
    for result_struct in ctx.result_struct_registry.into_inner().into_values() {
        let error_key = result_struct.error.dedup_key();
        // Skip exception emission for the unit-error case: it maps to the
        // built-in BCL `InvalidOperationException`, no per-method class.
        if !result_struct.error.is_unit() && emitted_exceptions.insert(error_key) {
            let exception = gen::fillable::DotnetException {
                namespace: namespace.clone(),
                error: result_struct.error.clone(),
                exception_name: result_struct.exception_name.clone(),
                message_method: config.dotnet_config.exception_message_method.clone(),
            };
            add_cs_file(
                &files,
                format!("{}.cs", result_struct.exception_name),
                exception
                    .render()
                    .expect("DotnetException template render failed"),
            );
        }

        let file_name = format!("{}.cs", result_struct.result_struct_name);
        add_cs_file(&files, file_name, result_struct.render().unwrap());
    }

    // Emit option structs — one per unique inner type encountered in any
    // Option<value-type> return. Pointer-nullable Options (Option<Box<T>>)
    // don't register anything; the inner opaque pointer carries null
    // natively and needs no wrapper.
    for option_struct in ctx.option_struct_registry.into_inner().into_values() {
        let file_name = format!("{}.cs", option_struct.option_struct_name);
        add_cs_file(
            &files,
            file_name,
            option_struct
                .render()
                .expect("DotnetOption template render failed"),
        );
    }

    // Runtime helpers — emit once, independent of which types exist.
    add_cs_file(
        &files,
        "DiplomatSliceU8.cs".to_string(),
        DiplomatSliceU8Template {
            namespace: &namespace,
        }
        .render()
        .expect("DiplomatSliceU8 template render failed"),
    );
    add_cs_file(
        &files,
        "DiplomatSliceMutU8.cs".to_string(),
        DiplomatSliceMutU8Template {
            namespace: &namespace,
        }
        .render()
        .expect("DiplomatSliceMutU8 template render failed"),
    );
    add_cs_file(
        &files,
        "DiplomatSliceU32.cs".to_string(),
        DiplomatSliceU32Template {
            namespace: &namespace,
        }
        .render()
        .expect("DiplomatSliceU32 template render failed"),
    );
    add_cs_file(
        &files,
        "DiplomatSliceMutU32.cs".to_string(),
        DiplomatSliceMutU32Template {
            namespace: &namespace,
        }
        .render()
        .expect("DiplomatSliceMutU32 template render failed"),
    );
    add_cs_file(
        &files,
        "DiplomatWriteable.cs".to_string(),
        DiplomatWriteableTemplate {
            namespace: &namespace,
        }
        .render()
        .expect("DiplomatWriteable template render failed"),
    );
    add_cs_file(
        &files,
        "NativeLib.cs".to_string(),
        NativeLibTemplate {
            namespace: &namespace,
            dylib_name: &dylib_name,
        }
        .render()
        .expect("NativeLib template render failed"),
    );
    add_cs_file(
        &files,
        "RustHandle.cs".to_string(),
        RustHandleTemplate {
            namespace: &namespace,
        }
        .render()
        .expect("RustHandle template render failed"),
    );
    // The helper pulls in System.Memory, which the netstandard2.0 floor lacks
    // by default — so only ship it when the run actually pins a slice.
    if uses_pinned_memory {
        add_cs_file(
            &files,
            "DiplomatPinnedMemory.cs".to_string(),
            DiplomatPinnedMemoryTemplate {
                namespace: &namespace,
            }
            .render()
            .expect("DiplomatPinnedMemory template render failed"),
        );
    }

    (files, errors)
}

#[cfg(test)]
mod test {
    use std::collections::HashMap;

    use diplomat_core::hir::{BasicAttributeValidator, DocsUrlGenerator, TypeContext};
    use quote::quote;

    use crate::Config;

    fn new_tcx(tk_stream: proc_macro2::TokenStream) -> TypeContext {
        let file = syn::parse2::<syn::File>(tk_stream).expect("failed to parse test module");

        let mut attr_validator = BasicAttributeValidator::new("dotnet_test");
        attr_validator.support = super::attr_support();

        match TypeContext::from_syn(
            &file,
            Default::default(),
            attr_validator,
            None,
            &diplomat_core::ast::SpanLocation::None,
        ) {
            Ok(context) => context,
            Err(e) => {
                for (_cx, err) in e {
                    eprintln!("Lowering error: {err}");
                }
                panic!("Failed to create context")
            }
        }
    }

    fn run_dotnet(tk_stream: proc_macro2::TokenStream) -> (HashMap<String, String>, Vec<String>) {
        let tcx = new_tcx(tk_stream);
        let mut config = Config::default();
        config.shared_config.lib_name = Some("somelib".to_string());
        let docs_url_gen = DocsUrlGenerator::with_base_urls(None, HashMap::new());

        let (files, errors) = super::run(&tcx, &config, &docs_url_gen);
        let errors = errors
            .take_all()
            .into_iter()
            .map(|e| format!("{}: {}", e.0, e.1))
            .collect();
        (files.take_files(), errors)
    }

    // Some comparator misuses (two comparators on one type, a partial
    // comparator when unsupported) are rejected by core itself, before
    // `new_tcx` would even hand back a `TypeContext` — so assert directly
    // on `from_syn`'s `Err` instead of panicking through `new_tcx`.
    fn expect_lowering_rejected(tk_stream: proc_macro2::TokenStream) -> String {
        let file = syn::parse2::<syn::File>(tk_stream).expect("failed to parse test module");
        let mut attr_validator = BasicAttributeValidator::new("dotnet_test");
        attr_validator.support = super::attr_support();
        let Err(errors) = TypeContext::from_syn(
            &file,
            Default::default(),
            attr_validator,
            None,
            &diplomat_core::ast::SpanLocation::None,
        ) else {
            panic!("expected lowering to be rejected, but it succeeded");
        };
        errors
            .into_iter()
            .map(|(_, err)| err.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn native_lib_and_dylib_name_config_aliases_are_supported() {
        let mut native_lib_config = super::DotnetConfig::default();
        native_lib_config.set(
            "native_lib",
            toml::Value::String("diplomat_example".to_string()),
        );
        assert_eq!(
            native_lib_config.dylib_name.as_deref(),
            Some("diplomat_example")
        );

        let mut dylib_name_config = super::DotnetConfig::default();
        dylib_name_config.set(
            "dylib_name",
            toml::Value::String("diplomat_example".to_string()),
        );
        assert_eq!(
            dylib_name_config.dylib_name.as_deref(),
            Some("diplomat_example")
        );
    }

    #[test]
    fn borrowed_opaque_error_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct ResultOpaque(i32);

                impl ResultOpaque {
                    pub fn borrowed_error<'a>(&'a self) -> Result<(), &'a Self> {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        assert_eq!(errors.len(), 1);
        let error_str = errors.join("\n");
        assert!(
            errors[0].contains("borrowed opaque error"),
            "unexpected diagnostics: {error_str}"
        );
    }

    #[test]
    fn borrowing_struct_error_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Owner;

                pub struct BorrowingStructError<'a> {
                    owner: &'a Owner,
                }

                impl Owner {
                    pub fn borrowed_struct_error<'a>(
                        &'a self,
                    ) -> Result<i32, BorrowingStructError<'a>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("error value of type `BorrowingStructError` borrows"),
            "unexpected diagnostics: {error_str}"
        );
    }

    #[test]
    fn borrowed_opaque_return_generates_non_owning() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Foo;

                impl Foo {
                    pub fn borrowed_return<'a>(&'a self) -> &'a Self {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let foo = files.get("Foo.cs").expect("expected Foo.cs output");
        assert!(
            foo.contains(".Borrowed("),
            "borrowed return should build the wrapper via the non-owning Borrowed factory:\n{foo}"
        );
        assert!(
            foo.contains("RustHandle<Raw.Foo>") && foo.contains("_inner.Release()"),
            "a borrow-target wrapper should carry ownership in the handle and free via Release:\n{foo}"
        );
        assert!(
            !foo.contains("_owned"),
            "the ownership flag field should be gone — ownership lives in the handle:\n{foo}"
        );
    }

    #[test]
    fn lifetime_carrying_owned_return_borrowing_slice_input_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                use diplomat_runtime::DiplomatStr;

                #[diplomat::opaque]
                pub struct Foo<'a>(&'a DiplomatStr);

                impl<'a> Foo<'a> {
                    pub fn new(x: &'a DiplomatStr) -> Box<Self> {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        assert_eq!(errors.len(), 1);
        let error_str = errors.join("\n");
        assert!(
            errors[0].contains("return value borrows from slice/string parameter"),
            "unexpected diagnostics: {error_str}"
        );
    }

    #[test]
    fn lifetime_carrying_owned_return_borrowing_opaque_gets_warning() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Parent;

                #[diplomat::opaque]
                pub struct Child<'a>(&'a Parent);

                impl Parent {
                    pub fn child<'a>(&'a self) -> Box<Child<'a>> {
                        unimplemented!()
                    }
                }

                #[diplomat::opaque]
                pub struct OwnedFoo;

                impl OwnedFoo {
                    pub fn new() -> Box<Self> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let parent = files.get("Parent.cs").expect("expected Parent.cs output");
        assert!(
            parent.contains("Lifetime: the returned native-backed value may borrow"),
            "expected lifetime warning in Parent.cs:\n{parent}"
        );

        let owned_foo = files
            .get("OwnedFoo.cs")
            .expect("expected OwnedFoo.cs output");
        assert!(
            !owned_foo.contains("Lifetime: the returned native-backed value may borrow"),
            "unexpected lifetime warning in OwnedFoo.cs:\n{owned_foo}"
        );
    }

    // An owned opaque return borrowing `&[u8]` must pin the input for the
    // wrapper's whole lifetime: ReadOnlyMemory -> pinned holder -> edge.
    #[test]
    fn fallible_owned_return_borrowing_byte_slice_pins_input() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Parsed<'a>(&'a [u8]);

                #[diplomat::opaque]
                pub struct ParseError;

                impl<'a> Parsed<'a> {
                    pub fn parse(data: &'a [u8]) -> Result<Box<Parsed<'a>>, Box<ParseError>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let list = files.get("Parsed.cs").expect("expected Parsed.cs output");
        assert!(
            list.contains("public static Parsed Parse(ReadOnlyMemory<byte> data)"),
            "borrowed slice param should surface as ReadOnlyMemory<byte>:\n{list}"
        );
        assert!(
            list.contains("DiplomatPinnedMemory? dataPin = null;")
                && list.contains("dataPin = DiplomatPinnedMemory.Pin(data);"),
            "borrowed slice should be pinned into a holder before the raw call:\n{list}"
        );
        assert!(
            list.contains("Ptr = (byte*)dataPin.Pointer"),
            "raw call should pass the pinned pointer:\n{list}"
        );
        assert!(
            list.contains("new Parsed(result.Ok, new object[] { dataPin })"),
            "the returned wrapper should root the pin holder as an edge:\n{list}"
        );
        assert!(
            list.contains(
                "            catch\n            {\n                dataPin?.Dispose();\n                throw;\n            }"
            ),
            "any exception before the wrapper owns the pin (P/Invoke failure, error-arm throw) \
             must dispose the pin and rethrow:\n{list}"
        );
        assert!(
            files.contains_key("DiplomatPinnedMemory.cs"),
            "the DiplomatPinnedMemory runtime helper should be emitted"
        );
    }

    // Rust's Drop may still read the buffer, so the unpin lives in the
    // wrapper's Dispose after Release() — never in a holder finalizer.
    #[test]
    fn owned_return_borrowing_byte_slice_unpins_on_dispose() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Foo<'a>(&'a [u8]);

                impl<'a> Foo<'a> {
                    pub fn new(data: &'a [u8]) -> Box<Self> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let foo = files.get("Foo.cs").expect("expected Foo.cs output");
        assert!(
            foo.contains("new Foo(result, new object[] { dataPin })"),
            "infallible owned return should root the pin holder as an edge:\n{foo}"
        );
        let release_at = foo
            .find("_inner.Release();")
            .expect("Dispose should release the Rust handle");
        let unpin_at = foo
            .find("(edge as DiplomatPinnedMemory)?.Dispose();")
            .expect("Dispose should unpin holder edges");
        assert!(
            release_at < unpin_at,
            "unpin must run AFTER Release() so Rust's Drop can still read the buffer:\n{foo}"
        );
    }

    // The pin edge lands on the RETURNED type's wrapper, so the Dispose sweep
    // must exist on every opaque, not just those with pinning methods (#1194).
    #[test]
    fn cross_type_pinned_return_unpins_on_dispose() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Factory;

                #[diplomat::opaque]
                pub struct Product<'a>(&'a [u8]);

                impl Factory {
                    pub fn build<'a>(data: &'a [u8]) -> Box<Product<'a>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let product = files.get("Product.cs").expect("expected Product.cs output");
        assert!(
            product.contains("(edge as DiplomatPinnedMemory)?.Dispose();"),
            "a type returned pinned from another type's method must sweep pin edges on Dispose:\n{product}"
        );
    }

    // Two slice params borrowed by the same output lifetime must each get their
    // own pin local, disposed independently on throw and rooted together.
    #[test]
    fn multiple_pinned_slices_each_get_a_distinct_pin() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Pair<'a>(&'a [u8], &'a [u8]);

                impl<'a> Pair<'a> {
                    pub fn combine(a: &'a [u8], b: &'a [u8]) -> Box<Pair<'a>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let pair = files.get("Pair.cs").expect("expected Pair.cs output");
        assert!(
            pair.contains("DiplomatPinnedMemory? aPin = null;")
                && pair.contains("DiplomatPinnedMemory? bPin = null;"),
            "both pins should be declared nullable before the try:\n{pair}"
        );
        assert!(
            pair.contains("aPin = DiplomatPinnedMemory.Pin(a);")
                && pair.contains("bPin = DiplomatPinnedMemory.Pin(b);"),
            "both pins should be assigned inside the try:\n{pair}"
        );
        assert!(
            pair.contains("aPin?.Dispose();") && pair.contains("bPin?.Dispose();"),
            "the catch should dispose both pins independently:\n{pair}"
        );
        assert!(
            pair.contains("new Pair(result, new object[] { aPin, bPin })"),
            "both distinct pin locals should be rooted on the returned wrapper:\n{pair}"
        );
    }

    // The `&[u32]` element type surfaces as ReadOnlyMemory<uint> with a `uint*`
    // pinned pointer — the whole contract, not just the `&[u8]` case.
    #[test]
    fn pinned_u32_slice_uses_readonly_memory_uint() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct View<'a>(&'a [u32]);

                impl<'a> View<'a> {
                    pub fn parse(data: &'a [u32]) -> Box<View<'a>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let view = files.get("View.cs").expect("expected View.cs output");
        assert!(
            view.contains("public static View Parse(ReadOnlyMemory<uint> data)"),
            "a &[u32] borrowed param should surface as ReadOnlyMemory<uint>:\n{view}"
        );
        assert!(
            view.contains("Ptr = (uint*)dataPin.Pointer"),
            "the raw call should pass the pinned pointer as uint*:\n{view}"
        );
    }

    // Struct methods share the pin lowering, so their docs need the same
    // "stays pinned until disposed" remark the opaque template emits.
    #[test]
    fn struct_method_pinned_return_gets_pin_remark() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                pub struct BuilderOptions {
                    pub flag: bool,
                }

                #[diplomat::opaque]
                pub struct Built<'a>(&'a [u8]);

                impl BuilderOptions {
                    pub fn make<'a>(data: &'a [u8]) -> Box<Built<'a>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let builder = files
            .get("BuilderOptions.cs")
            .expect("expected BuilderOptions.cs output");
        assert!(
            builder.contains("stays pinned until the returned value is disposed; do not mutate it"),
            "struct methods with pinned inputs should carry the pin remark:\n{builder}"
        );
    }

    // A slice whose lifetime is NOT used by the output keeps the cheap
    // call-scoped `fixed` pinning — no ReadOnlyMemory, no holder.
    #[test]
    fn temporary_byte_slice_keeps_fixed_pinning() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Hasher;

                impl Hasher {
                    pub fn hash(data: &[u8]) -> u32 {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let hasher = files.get("Hasher.cs").expect("expected Hasher.cs output");
        assert!(
            hasher.contains("public static uint Hash(byte[] data)")
                && hasher.contains("fixed (byte* dataPtr = data)"),
            "temporary slice should keep the byte[] + fixed lowering:\n{hasher}"
        );
        assert!(
            !hasher.contains("DiplomatPinnedMemory.Pin("),
            "temporary slice method should not pin the input:\n{hasher}"
        );
    }

    // If only the ERROR borrows the slice, the thrown exception would have to
    // own the pin, but nothing ever disposes an exception — reject.
    #[test]
    fn error_borrowing_byte_slice_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Validator;

                #[diplomat::opaque]
                pub struct BadData<'a>(&'a [u8]);

                impl Validator {
                    pub fn check<'a>(data: &'a [u8]) -> Result<(), Box<BadData<'a>>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("error return borrows from slice/string parameter"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // A `null` success would leave the pin holder with no owner to unpin it.
    #[test]
    fn optional_owned_return_borrowing_byte_slice_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Finder<'a>(&'a [u8]);

                impl<'a> Finder<'a> {
                    pub fn find(data: &'a [u8]) -> Option<Box<Finder<'a>>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("Option-wrapped return borrowing from a slice parameter"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // ReadOnlyMemory can't hand Rust a `&mut [u8]` view; a borrowed mutable
    // slice would need Memory<T> plumbing that doesn't exist yet.
    #[test]
    fn mutable_borrowed_byte_slice_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Wrapper<'a>(&'a mut [u8]);

                impl<'a> Wrapper<'a> {
                    pub fn wrap(data: &'a mut [u8]) -> Box<Wrapper<'a>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("mutable slice parameter")
                && error_str.contains("borrowed by the output"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // A run with NO pinned-slice return must not ship the System.Memory-
    // dependent pin helper, nor the Dispose sweep that references it — the
    // netstandard2.0 floor would fail to compile it.
    #[test]
    fn run_without_pinning_omits_pin_helper_and_sweep() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Plain;

                impl Plain {
                    pub fn make() -> Box<Plain> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );
        assert!(
            !files.contains_key("DiplomatPinnedMemory.cs"),
            "no pinned return means the pin helper must not be emitted"
        );
        let plain = files.get("Plain.cs").expect("expected Plain.cs output");
        assert!(
            !plain.contains("(edge as DiplomatPinnedMemory)"),
            "no pinned return means the Dispose sweep must be absent:\n{plain}"
        );
    }

    // A run WITH a pinned-slice return ships the helper and the sweep on every
    // opaque (cross-type: the sweep must be present regardless of which type
    // declares the pinning method).
    #[test]
    fn run_with_pinning_emits_pin_helper_and_sweep() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Viewer<'a>(&'a [u8]);

                impl<'a> Viewer<'a> {
                    pub fn open(data: &'a [u8]) -> Box<Viewer<'a>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );
        assert!(
            files.contains_key("DiplomatPinnedMemory.cs"),
            "a pinned return should emit the pin helper"
        );
        let viewer = files.get("Viewer.cs").expect("expected Viewer.cs output");
        assert!(
            viewer.contains("(edge as DiplomatPinnedMemory)?.Dispose();"),
            "a pinned return should emit the Dispose sweep:\n{viewer}"
        );
    }

    // A borrowed opaque return builds a non-owning wrapper whose Dispose never
    // runs the Rust destructor, so it must not root a pin — unpinning there
    // would free the buffer while Rust still holds the slice. Reject it.
    #[test]
    fn borrowed_opaque_return_borrowing_slice_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct SliceView<'a>(&'a [u8]);

                impl<'a> SliceView<'a> {
                    pub fn peek(&'a self, data: &'a [u8]) -> &'a SliceView<'a> {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("only owned opaque success returns borrowing from"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // A borrowing error (`Box<BorrowingError<'a>>`) must thread the receiver edge onto
    // both the Ok wrapper and the thrown exception, or the owner can be finalized while
    // either is still live.
    #[test]
    fn fallible_borrowed_return_with_borrowing_error_threads_edges_to_exception() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Owner;

                #[diplomat::opaque]
                pub struct BorrowingError<'a>(&'a Owner);

                impl Owner {
                    pub fn try_borrow<'a>(
                        &'a self,
                        fail: bool,
                    ) -> Result<&'a Self, Box<BorrowingError<'a>>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let owner = files.get("Owner.cs").expect("expected Owner.cs output");
        assert!(
            owner.contains(".Borrowed("),
            "Ok path should use the non-owning Borrowed factory:\n{owner}"
        );
        assert!(
            owner.contains(
                "throw new BorrowingErrorException(new BorrowingError(result.Err, new object[] { this }), this);"
            ),
            "error path should pass the receiver edge to the inner error and exception:\n{owner}"
        );

        let exc = files
            .get("BorrowingErrorException.cs")
            .expect("expected BorrowingErrorException.cs output");
        assert!(
            exc.contains("params object[] edges"),
            "exception class should accept keep-alive edges in its constructor:\n{exc}"
        );
    }

    #[test]
    fn fallible_owned_return_with_borrowing_error_threads_edges_to_exception() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Owner;

                #[diplomat::opaque]
                pub struct BorrowingError<'a>(&'a Owner);

                impl Owner {
                    // Ok is i32 (owned, no edges), but the error borrows 'a from self.
                    pub fn try_get<'a>(&'a self) -> Result<i32, Box<BorrowingError<'a>>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let owner = files.get("Owner.cs").expect("expected Owner.cs output");
        assert!(
            owner.contains(
                "throw new BorrowingErrorException(new BorrowingError(result.Err, new object[] { this }), this);"
            ),
            "error path should pass the receiver edge to the inner error and exception:\n{owner}"
        );

        let exc = files
            .get("BorrowingErrorException.cs")
            .expect("expected BorrowingErrorException.cs output");
        assert!(
            exc.contains("params object[] edges"),
            "exception class should accept keep-alive edges in its constructor:\n{exc}"
        );
    }

    // A stringifier replaces its plain named method with the `ToString()`
    // override on the idiomatic layer; the raw layer keeps the method's name.
    #[test]
    fn stringifier_renders_as_to_string_override() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, stringifier)]
                    pub fn display(&self, w: &mut DiplomatWrite) {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let person = files.get("Person.cs").expect("expected Person.cs output");
        assert!(
            person.contains("public override string ToString()"),
            "stringifier should render as the ToString() override:\n{person}"
        );
        assert!(
            !person.contains("public string Display("),
            "the plain named method should be replaced, not duplicated:\n{person}"
        );

        let raw = files
            .get("RawPerson.cs")
            .expect("expected RawPerson.cs output");
        assert!(
            raw.contains("Display("),
            "the raw layer should keep the method's own name:\n{raw}"
        );
    }

    #[test]
    fn static_stringifier_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Banner;

                impl Banner {
                    #[diplomat::attr(auto, stringifier)]
                    pub fn motd(w: &mut DiplomatWrite) {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("static stringifier is not supported"),
            "unexpected diagnostics: {error_str}"
        );
    }

    #[test]
    fn fallible_stringifier_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Shaky;

                impl Shaky {
                    #[diplomat::attr(auto, stringifier)]
                    pub fn stringify(&self, w: &mut DiplomatWrite) -> Result<(), Box<Shaky>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("fallible or nullable stringifier is not supported"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // A stringifier and a parameterless `to_string` would both emit
    // `override string ToString()` — a C# duplicate-member error.
    #[test]
    fn duplicate_to_string_overrides_are_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Twice;

                impl Twice {
                    #[diplomat::attr(auto, stringifier)]
                    pub fn display(&self, w: &mut DiplomatWrite) {
                        unimplemented!()
                    }

                    pub fn to_string(&self, w: &mut DiplomatWrite) {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("multiple methods render as the `ToString()` override"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // An attr-driven getter is consumed into a property on the idiomatic
    // layer; the raw layer keeps the plain method.
    #[test]
    fn getter_renders_as_property() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, getter)]
                    pub fn age(&self) -> u8 {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let person = files.get("Person.cs").expect("expected Person.cs output");
        assert!(
            person.contains("public byte Age"),
            "getter should render as a property:\n{person}"
        );
        assert!(
            !person.contains("public byte Age("),
            "the plain named method should be consumed, not duplicated:\n{person}"
        );

        let raw = files
            .get("RawPerson.cs")
            .expect("expected RawPerson.cs output");
        assert!(
            raw.contains("Age("),
            "the raw layer should keep the plain method:\n{raw}"
        );
    }

    #[test]
    fn getter_and_setter_merge_into_one_property() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, getter = "name")]
                    pub fn get_name(&self) -> u8 {
                        unimplemented!()
                    }

                    #[diplomat::attr(auto, setter = "name")]
                    pub fn set_name(&self, v: u8) {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let person = files.get("Person.cs").expect("expected Person.cs output");
        assert_eq!(
            person.matches("public byte Name").count(),
            1,
            "getter and setter should merge into ONE property:\n{person}"
        );
        assert!(
            person.contains("byte v = value;"),
            "the setter body should re-declare its param from `value`:\n{person}"
        );
        assert!(
            person.contains("Raw.Person.SetName("),
            "the set accessor should call the raw setter:\n{person}"
        );
        assert!(
            !person.contains("public byte GetName(") && !person.contains("public void SetName("),
            "consumed accessor methods should not render:\n{person}"
        );
    }

    #[test]
    fn static_getter_renders_static_property() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, getter)]
                    pub fn default_age() -> u8 {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let person = files.get("Person.cs").expect("expected Person.cs output");
        assert!(
            person.contains("public static byte DefaultAge"),
            "static getter should render as a static property:\n{person}"
        );
    }

    // Fallible accessors render as accessors that throw the mapped
    // exception, exactly like the plain method would. This also covers
    // set-only properties (valid C#; the consumed method must not vanish).
    #[test]
    fn fallible_setter_renders_throwing_set_accessor() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, setter = "name")]
                    pub fn set_name(&self, v: u8) -> Result<(), Box<Person>> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let person = files.get("Person.cs").expect("expected Person.cs output");
        assert!(
            person.contains("public byte Name"),
            "a set-only property should still render:\n{person}"
        );
        assert!(
            person.contains("set") && person.contains("throw new PersonException"),
            "the set accessor should throw the mapped exception:\n{person}"
        );
        assert!(
            !person.contains("get\n"),
            "no get accessor should render without a getter:\n{person}"
        );
    }

    #[test]
    fn mismatched_accessor_types_are_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, getter = "name")]
                    pub fn get_name(&self) -> u8 {
                        unimplemented!()
                    }

                    #[diplomat::attr(auto, setter = "name")]
                    pub fn set_name(&self, v: u16) {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("mismatched accessor types"),
            "unexpected diagnostics: {error_str}"
        );
    }

    #[test]
    fn unit_returning_getter_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, getter)]
                    pub fn nothing(&self) {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("getter returning `()` is not supported"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // A static and an instance accessor can't share one C# property.
    #[test]
    fn static_instance_accessor_mix_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, getter = "name")]
                    pub fn get_name() -> u8 {
                        unimplemented!()
                    }

                    #[diplomat::attr(auto, setter = "name")]
                    pub fn set_name(&self, v: u8) {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("merges a static and an instance accessor"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // An indexer replaces its plain named method with a `this[...]`
    // accessor on the idiomatic layer; the raw layer keeps the method's name.
    #[test]
    fn indexer_renders_as_this_indexer() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Vector;

                impl Vector {
                    #[diplomat::attr(auto, indexer)]
                    pub fn get(&self, i: usize) -> Option<u8> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let vector = files.get("Vector.cs").expect("expected Vector.cs output");
        assert!(
            vector.contains("public byte? this[nuint i]"),
            "indexer should render as a `this[...]` accessor:\n{vector}"
        );
        assert!(
            !vector.contains("public byte? Get("),
            "the plain named method should be replaced, not duplicated:\n{vector}"
        );

        let raw = files
            .get("RawVector.cs")
            .expect("expected RawVector.cs output");
        assert!(
            raw.contains("Get("),
            "the raw layer should keep the method's own name:\n{raw}"
        );
    }

    // Indexers work on non-opaque (value-type) structs too — same `this[...]`
    // shape, minus the disposed check structs don't have.
    #[test]
    fn struct_indexer_renders_as_this_indexer() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                pub struct Point {
                    pub x: u8,
                    pub y: u8,
                }

                impl Point {
                    #[diplomat::attr(auto, indexer)]
                    pub fn get(self, i: usize) -> u8 {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let point = files.get("Point.cs").expect("expected Point.cs output");
        assert!(
            point.contains("public byte this[nuint i]"),
            "struct indexer should render as a `this[...]` accessor:\n{point}"
        );
        assert!(
            !point.contains("public byte Get("),
            "the plain named method should be replaced, not duplicated:\n{point}"
        );
    }

    // Two indexers with the same lowered parameter type would collide as the
    // same C# `this[...]` member; only the first survives.
    #[test]
    fn duplicate_indexer_same_param_type_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Vector;

                impl Vector {
                    #[diplomat::attr(auto, indexer)]
                    pub fn get(&self, i: usize) -> u8 {
                        unimplemented!()
                    }

                    #[diplomat::attr(auto, indexer)]
                    pub fn get_other(&self, i: usize) -> u8 {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("two indexers take the same parameter type"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // `Foo` vs `Foo?` params only differ by a nullable-reference annotation,
    // which the CLR erases — `this[Foo]` and `this[Foo?]` are duplicate
    // members, not overloads. (`byte` vs `byte?` = `Nullable<byte>` WOULD
    // overload, but optional primitive params don't lower yet.)
    #[test]
    fn duplicate_indexer_nullable_reference_param_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Key;

                #[diplomat::opaque]
                pub struct Table;

                impl Table {
                    #[diplomat::attr(auto, indexer)]
                    pub fn get(&self, i: &Key) -> u8 {
                        unimplemented!()
                    }

                    #[diplomat::attr(auto, indexer)]
                    pub fn get_opt(&self, i: Option<&Key>) -> u8 {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("two indexers take the same parameter type `Key`"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // An indexer occupies the metadata property name `Item` (CS0102), so a
    // sibling member rendering as `Item` is a duplicate-member error.
    #[test]
    fn indexer_item_member_collision_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Vector;

                impl Vector {
                    #[diplomat::attr(auto, indexer)]
                    pub fn get(&self, i: usize) -> u8 {
                        unimplemented!()
                    }

                    pub fn item(&self) -> u8 {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("collides with the indexer's reserved metadata property name"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // A struct's public fields render into the same type body, so a field
    // spelling `Item` collides with an indexer just like a method would.
    #[test]
    fn struct_indexer_item_field_collision_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                pub struct Point {
                    pub item: u8,
                }

                impl Point {
                    #[diplomat::attr(auto, indexer)]
                    pub fn get(self, i: usize) -> u8 {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("collides with the indexer's reserved metadata property name"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // C# overloads `this[...]` on parameter type, so two indexers with
    // different parameter types both survive as separate accessors.
    #[test]
    fn indexers_with_different_param_types_both_render() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Vector;

                impl Vector {
                    #[diplomat::attr(auto, indexer)]
                    pub fn get(&self, i: usize) -> u8 {
                        unimplemented!()
                    }

                    #[diplomat::attr(auto, indexer)]
                    pub fn get_by_byte(&self, i: u8) -> u8 {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let vector = files.get("Vector.cs").expect("expected Vector.cs output");
        assert!(
            vector.contains("this[nuint i]"),
            "expected the usize-indexed overload:\n{vector}"
        );
        assert!(
            vector.contains("this[byte i]"),
            "expected the byte-indexed overload:\n{vector}"
        );
    }

    // A full comparator replaces its plain named method with the
    // `IComparable<T>.CompareTo` implementation; the raw layer keeps the
    // method's own name.
    #[test]
    fn comparison_renders_as_icomparable() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Item;

                impl Item {
                    #[diplomat::attr(auto, comparison)]
                    pub fn cmp(&self, other: &Item) -> core::cmp::Ordering {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let item = files.get("Item.cs").expect("expected Item.cs output");
        assert!(
            item.contains("IComparable<Item>"),
            "the class should implement IComparable<T>:\n{item}"
        );
        assert!(
            item.contains("public int CompareTo(Item? other)"),
            "the comparator should render as CompareTo:\n{item}"
        );
        assert!(
            item.contains("if (other == null) return 1;"),
            "CompareTo(null) should sort this instance after null:\n{item}"
        );
        assert_eq!(
            item.matches("other == null").count(),
            1,
            "exactly ONE null branch — no dead ArgumentNullException check:\n{item}"
        );
        assert!(
            !item.contains("public sbyte Cmp("),
            "the plain named method should be consumed, not duplicated:\n{item}"
        );

        let raw = files.get("RawItem.cs").expect("expected RawItem.cs output");
        assert!(
            raw.contains("Cmp("),
            "the raw layer should keep the method's own name:\n{raw}"
        );
    }

    // Core enforces "only one comparator per type" unconditionally, before
    // any backend runs — the .NET backend needs no duplicate guard of its own.
    #[test]
    fn duplicate_comparison_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Item;

                impl Item {
                    #[diplomat::attr(auto, comparison)]
                    pub fn cmp(&self, other: &Item) -> core::cmp::Ordering {
                        unimplemented!()
                    }

                    #[diplomat::attr(auto, comparison)]
                    pub fn cmp2(&self, other: &Item) -> core::cmp::Ordering {
                        unimplemented!()
                    }
                }
            }
        };

        let error_str = expect_lowering_rejected(tk_stream);
        assert!(
            error_str.contains("Cannot define two comparators on the same type"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // `partial_comparators` stays off — a comparator returning
    // `Option<Ordering>` never reaches the .NET backend's own codegen.
    #[test]
    fn partial_comparison_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Item;

                impl Item {
                    #[diplomat::attr(auto, comparison)]
                    pub fn cmp(&self, other: &Item) -> Option<core::cmp::Ordering> {
                        unimplemented!()
                    }
                }
            }
        };

        let error_str = expect_lowering_rejected(tk_stream);
        assert!(
            error_str
                .contains("Comparators that return `Option` are not supported by this backend"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // Struct comparators take the value-type param non-nullable — a C#
    // struct has no null to sort after — and skip the disposed/null
    // preamble opaque CompareTo needs.
    #[test]
    fn struct_comparison_renders_as_icomparable() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                pub struct Pair {
                    pub a: u8,
                }

                impl Pair {
                    #[diplomat::attr(auto, comparison)]
                    pub fn cmp(self, other: Pair) -> core::cmp::Ordering {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let pair = files.get("Pair.cs").expect("expected Pair.cs output");
        assert!(
            pair.contains("public partial struct Pair : IComparable<Pair>"),
            "the struct should implement IComparable<T>:\n{pair}"
        );
        assert!(
            pair.contains("public int CompareTo(Pair other)"),
            "the value-type CompareTo should take a non-nullable param:\n{pair}"
        );
        assert!(
            !pair.contains("public sbyte Cmp("),
            "the plain named method should be consumed, not duplicated:\n{pair}"
        );

        let raw = files.get("RawPair.cs").expect("expected RawPair.cs output");
        assert!(
            raw.contains("Cmp("),
            "the raw layer should keep the method's own name:\n{raw}"
        );
    }

    // C# enums compare by discriminant and can't implement IComparable<T>;
    // silently dropping a Rust-defined ordering would swap the sort order
    // out from under the caller.
    #[test]
    fn enum_comparison_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                pub enum Level {
                    Low,
                    High,
                }

                impl Level {
                    #[diplomat::attr(auto, comparison)]
                    pub fn cmp(&self, other: Level) -> core::cmp::Ordering {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("comparator `cmp` on enum `Level` is not supported"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // A plain method spelling `CompareTo` with the comparator's parameter
    // type is the same CLR signature as the generated CompareTo (`T` vs
    // `T?` doesn't distinguish overloads) — a C# duplicate-member error.
    #[test]
    fn compare_to_method_with_comparator_signature_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Item;

                impl Item {
                    #[diplomat::attr(auto, comparison)]
                    pub fn cmp(&self, other: &Item) -> core::cmp::Ordering {
                        unimplemented!()
                    }

                    pub fn compare_to(&self, other: &Item) -> i32 {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("colliding with the generated `IComparable<Item>.CompareTo`"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // A `CompareTo` method with a DIFFERENT parameter type is a legal C#
    // overload next to the generated CompareTo — both must render.
    #[test]
    fn compare_to_overload_with_different_signature_renders() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Item;

                impl Item {
                    #[diplomat::attr(auto, comparison)]
                    pub fn cmp(&self, other: &Item) -> core::cmp::Ordering {
                        unimplemented!()
                    }

                    pub fn compare_to(&self, x: u8) -> i32 {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let item = files.get("Item.cs").expect("expected Item.cs output");
        assert!(
            item.contains("public int CompareTo(Item? other)"),
            "the comparator's CompareTo should render:\n{item}"
        );
        assert!(
            item.contains("public int CompareTo(byte x)"),
            "the differently-signed overload should render alongside it:\n{item}"
        );
    }

    // An iterable replaces its plain named method with `GetEnumerator()` and
    // an iterator replaces its next method with the `IEnumerator<T>` members;
    // the raw layer keeps both methods' own names.
    #[test]
    fn iterable_and_iterator_render_as_ienumerable_and_ienumerator() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Chunks(Vec<u8>);

                impl Chunks {
                    #[diplomat::attr(auto, iterable)]
                    pub fn iter<'a>(&'a self) -> Box<ChunkIterator<'a>> {
                        unimplemented!()
                    }
                }

                #[diplomat::opaque_mut]
                pub struct ChunkIterator<'a>(std::slice::Iter<'a, u8>);

                impl<'a> ChunkIterator<'a> {
                    #[diplomat::attr(auto, iterator)]
                    pub fn next(&mut self) -> Option<u8> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let chunks = files.get("Chunks.cs").expect("expected Chunks.cs output");
        assert!(
            chunks.contains("System.Collections.Generic.IEnumerable<byte>"),
            "the iterable should implement IEnumerable<T>:\n{chunks}"
        );
        assert!(
            chunks.contains("public System.Collections.Generic.IEnumerator<byte> GetEnumerator()"),
            "the iterable method should render as GetEnumerator:\n{chunks}"
        );
        assert!(
            chunks.contains(
                "System.Collections.IEnumerator System.Collections.IEnumerable.GetEnumerator()"
            ),
            "the non-generic bridge is required by IEnumerable<T>:\n{chunks}"
        );
        assert!(
            !chunks.contains("public ChunkIterator Iter("),
            "the plain named method should be consumed, not duplicated:\n{chunks}"
        );

        let iterator = files
            .get("ChunkIterator.cs")
            .expect("expected ChunkIterator.cs output");
        assert!(
            iterator.contains("System.Collections.Generic.IEnumerator<byte>"),
            "the iterator should implement IEnumerator<T>:\n{iterator}"
        );
        assert!(
            iterator.contains("public byte Current")
                && iterator.contains("public bool MoveNext()")
                && iterator.contains("void System.Collections.IEnumerator.Reset()"),
            "the iterator should render the IEnumerator members:\n{iterator}"
        );
        assert!(
            iterator.contains("private byte? Next()") && !iterator.contains("public byte? Next("),
            "the next method should be consumed into a private helper:\n{iterator}"
        );
        assert!(
            iterator.contains("private bool _finished;")
                && iterator.contains("if (_finished)")
                && iterator.contains("_finished = _current == null;"),
            "MoveNext must stay false once exhausted (the Rust iterator may not be fused):\n{iterator}"
        );
        assert!(
            iterator.contains("GC.SuppressFinalize(this);")
                && !iterator.contains("_disposed")
                && !iterator.contains("GCHandle.Alloc"),
            "an owned-element enumerator keeps the eager Dispose, no edges root:\n{iterator}"
        );

        let raw_chunks = files
            .get("RawChunks.cs")
            .expect("expected RawChunks.cs output");
        let raw_iterator = files
            .get("RawChunkIterator.cs")
            .expect("expected RawChunkIterator.cs output");
        assert!(
            raw_chunks.contains("Iter(") && raw_iterator.contains("Next("),
            "the raw layer should keep both methods' own names:\n{raw_chunks}\n{raw_iterator}"
        );
    }

    // When the elements borrow (the next method carries keep-alive edges),
    // `foreach`'s auto-Dispose of the enumerator must not free the native
    // iterator or drop its edges — an escaped element wrapper still points
    // into that storage. Dispose only sets a flag; the finalizer frees.
    #[test]
    fn borrowed_element_iterator_defers_native_release() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Item(u8);

                #[diplomat::opaque]
                pub struct Bag(Vec<Item>);

                impl Bag {
                    #[diplomat::attr(auto, iterable)]
                    pub fn iter<'a>(&'a self) -> Box<ItemIterator<'a>> {
                        unimplemented!()
                    }
                }

                #[diplomat::opaque_mut]
                pub struct ItemIterator<'a>(std::slice::Iter<'a, Item>);

                impl<'a> ItemIterator<'a> {
                    #[diplomat::attr(auto, iterator)]
                    pub fn next(&'a mut self) -> Option<&'a Item> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let iterator = files
            .get("ItemIterator.cs")
            .expect("expected ItemIterator.cs output");
        assert!(
            iterator.contains("private bool _disposed;") && iterator.contains("_disposed = true;"),
            "Dispose should only set the managed flag:\n{iterator}"
        );
        assert!(
            iterator.contains("the native iterator is freed by the finalizer"),
            "the deferred Dispose should say why it doesn't free:\n{iterator}"
        );
        assert!(
            !iterator.contains("GC.SuppressFinalize"),
            "the finalizer IS the release path — it must never be suppressed:\n{iterator}"
        );
        assert_eq!(
            iterator.matches("_inner.Release();").count(),
            1,
            "exactly one release site (the finalizer):\n{iterator}"
        );
        assert!(
            iterator.contains("if (_disposed || _inner.IsNull)"),
            "disposed checks must trip on the managed flag (Dispose no longer nulls _inner):\n{iterator}"
        );
        assert_eq!(
            iterator.matches("if (_disposed)").count(),
            2,
            "MoveNext and Current each guard on the flag directly:\n{iterator}"
        );
        assert_eq!(
            iterator
                .matches("_edgesHandle = GCHandle.Alloc(_edges);")
                .count(),
            3,
            "every constructor roots the edges until the finalizer releases:\n{iterator}"
        );
        let release_pos = iterator
            .find("_inner.Release();")
            .expect("the finalizer must release the native iterator");
        let free_pos = iterator
            .find("_edgesHandle.Free();")
            .expect("the finalizer must drop the edges root");
        assert!(
            release_pos < free_pos,
            "the native release must run while the edges are still rooted — \
             .NET does not order finalizers by reachability:\n{iterator}"
        );

        // The owner is untouched by the deferral — its Dispose stays eager.
        let bag = files.get("Bag.cs").expect("expected Bag.cs output");
        assert!(
            bag.contains("GC.SuppressFinalize(this);") && !bag.contains("_disposed"),
            "only the borrowed-element enumerator defers:\n{bag}"
        );
        assert!(
            !bag.contains("GCHandle.Alloc"),
            "only the borrowed-element enumerator roots its edges:\n{bag}"
        );
    }

    // A struct can be an iterable too (only iterators are opaque-only in HIR);
    // it grows the same GetEnumerator surface, minus the disposed check.
    #[test]
    fn struct_iterable_renders_as_ienumerable() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::attr(auto, abi_compatible)]
                pub struct Grid {
                    size: u8,
                }

                impl Grid {
                    #[diplomat::attr(auto, iterable)]
                    pub fn iter(self) -> Box<GridIterator> {
                        unimplemented!()
                    }
                }

                #[diplomat::opaque_mut]
                pub struct GridIterator;

                impl GridIterator {
                    #[diplomat::attr(auto, iterator)]
                    pub fn next(&mut self) -> Option<u8> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let grid = files.get("Grid.cs").expect("expected Grid.cs output");
        assert!(
            grid.contains(
                "public partial struct Grid : System.Collections.Generic.IEnumerable<byte>"
            ),
            "the struct should implement IEnumerable<T>:\n{grid}"
        );
        assert!(
            grid.contains("public System.Collections.Generic.IEnumerator<byte> GetEnumerator()"),
            "the iterable method should render as GetEnumerator:\n{grid}"
        );
    }

    // Core only checks that an iterable returns a custom opaque — nothing
    // guarantees that opaque IS an iterator, and without one the element type
    // for `IEnumerable<T>` is unknowable.
    #[test]
    fn iterable_returning_non_iterator_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Bag;

                impl Bag {
                    #[diplomat::attr(auto, iterable)]
                    pub fn iter(&self) -> Box<NotAnIterator> {
                        unimplemented!()
                    }
                }

                #[diplomat::opaque]
                pub struct NotAnIterator;
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("iterable must return an iterator"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // `GetEnumerator()` has no null arm, so `Option<Box<Iter>>` iterables
    // can't be expressed.
    #[test]
    fn nullable_iterable_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Chunks(Vec<u8>);

                impl Chunks {
                    #[diplomat::attr(auto, iterable)]
                    pub fn iter<'a>(&'a self) -> Option<Box<ChunkIterator<'a>>> {
                        unimplemented!()
                    }
                }

                #[diplomat::opaque_mut]
                pub struct ChunkIterator<'a>(std::slice::Iter<'a, u8>);

                impl<'a> ChunkIterator<'a> {
                    #[diplomat::attr(auto, iterator)]
                    pub fn next(&mut self) -> Option<u8> {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("nullable iterable is not supported"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // Core enforces "one iterator method per type" unconditionally — the
    // .NET backend needs no duplicate guard of its own.
    #[test]
    fn duplicate_iterator_is_rejected_by_core() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque_mut]
                pub struct TwoHeaded;

                impl TwoHeaded {
                    #[diplomat::attr(auto, iterator)]
                    pub fn next(&mut self) -> Option<u8> {
                        unimplemented!()
                    }

                    #[diplomat::attr(auto, iterator)]
                    pub fn next2(&mut self) -> Option<u8> {
                        unimplemented!()
                    }
                }
            }
        };

        let error_str = expect_lowering_rejected(tk_stream);
        assert!(
            error_str.contains("Cannot mark type as iterator twice"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // A constructor replaces its plain named method with a real C#
    // constructor; the raw layer keeps the method's own name.
    #[test]
    fn constructor_renders_as_real_ctor() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, constructor)]
                    pub fn create() -> Box<Person> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let person = files.get("Person.cs").expect("expected Person.cs output");
        assert!(
            person.contains(
                "public unsafe Person() : this(__DiplomatCtor_Person_create(), System.Array.Empty<object>())"
            ),
            "constructor should chain to the from-raw-handle ctor via the reserved-name helper:\n{person}"
        );
        assert!(
            !person.contains("public static Person Create("),
            "the plain named method should be consumed, not duplicated:\n{person}"
        );

        let raw = files
            .get("RawPerson.cs")
            .expect("expected RawPerson.cs output");
        assert!(
            raw.contains("Create("),
            "the raw layer should keep the method's own name:\n{raw}"
        );
    }

    // A named constructor keeps rendering as a static method — it is NOT
    // consumed — just under the resolved (explicit-name-wins) name instead
    // of the method's own, same as an attr-driven accessor.
    #[test]
    fn named_constructor_renders_under_resolved_name() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, named_constructor = "fromAge")]
                    pub fn with_age(age: u8) -> Box<Person> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let person = files.get("Person.cs").expect("expected Person.cs output");
        assert!(
            person.contains("public static Person FromAge(byte age)"),
            "named constructor should render under its resolved name:\n{person}"
        );
        assert!(
            !person.contains("public static Person WithAge("),
            "the method's own derived name should not also render:\n{person}"
        );
    }

    // C# allows overloaded constructors with different param lists; two
    // constructors with the exact same lowered parameter types would
    // collide as the same C# member. `method_overloading = true` means core
    // lets any number of unnamed constructors through unchecked, so this
    // dedup is entirely the backend's job.
    #[test]
    fn duplicate_constructor_same_params_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, constructor)]
                    pub fn create(age: u8) -> Box<Person> {
                        unimplemented!()
                    }

                    #[diplomat::attr(auto, constructor)]
                    pub fn create_other(age: u8) -> Box<Person> {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("two constructors take the same parameter types"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // ... but constructors with DIFFERENT parameter types both survive as
    // overloads.
    #[test]
    fn constructors_with_different_params_both_render() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, constructor)]
                    pub fn create() -> Box<Person> {
                        unimplemented!()
                    }

                    #[diplomat::attr(auto, constructor)]
                    pub fn create_with_age(age: u8) -> Box<Person> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let person = files.get("Person.cs").expect("expected Person.cs output");
        assert!(
            person.contains("public unsafe Person() :"),
            "expected the zero-arg overload:\n{person}"
        );
        assert!(
            person.contains("public unsafe Person(byte age) :"),
            "expected the one-arg overload:\n{person}"
        );
    }

    // C# < 10 forbids an explicit parameterless struct constructor; no
    // dotnet-enabled feature-test struct needs that shape, so it's a scope
    // cut rather than untested machinery.
    #[test]
    fn parameterless_struct_constructor_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                pub struct Point {
                    pub x: u8,
                    pub y: u8,
                }

                impl Point {
                    #[diplomat::attr(auto, constructor)]
                    pub fn origin() -> Point {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("parameterless constructor on a struct type is not supported"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // A struct constructor with at least one param has no handle to steal
    // (a value type, not a managed wrapper), so it's implemented for real —
    // a private static helper builds the full value, and the constructor
    // bulk-assigns every field from it via `this = ...;`.
    #[test]
    fn struct_constructor_with_param_renders() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                pub struct Point {
                    pub x: u8,
                    pub y: u8,
                }

                impl Point {
                    #[diplomat::attr(auto, constructor)]
                    pub fn create(x: u8) -> Point {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let point = files.get("Point.cs").expect("expected Point.cs output");
        assert!(
            point.contains("public Point(byte x)")
                && point.contains("this = __DiplomatCtor_Point_create(x);"),
            "struct constructor should bulk-assign from its reserved-name helper:\n{point}"
        );
    }

    // `fallible_constructors` stays off — a constructor returning
    // `Result<Self, E>` is rejected by core itself (this check runs for any
    // backend with `constructors` on and `fallible_constructors` off,
    // regardless of `auto` vs an explicit backend attr), so the .NET
    // backend needs no fallible-constructor guard of its own.
    #[test]
    fn fallible_constructor_is_rejected_by_core() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct PersonError;

                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, constructor)]
                    pub fn create() -> Result<Box<Person>, Box<PersonError>> {
                        unimplemented!()
                    }
                }
            }
        };

        let error_str = expect_lowering_rejected(tk_stream);
        assert!(
            error_str.contains("This backend doesn't support fallible constructors"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // `Bar` vs `Bar?` on a reference type is only a nullable-reference
    // annotation — the CLR erases it, so these two constructors are the
    // same member. The dedup must key on the erased signature.
    #[test]
    fn duplicate_constructor_differing_only_in_nullability_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Bar;

                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, constructor)]
                    pub fn create(bar: &Bar) -> Box<Person> {
                        unimplemented!()
                    }

                    #[diplomat::attr(auto, constructor)]
                    pub fn create_optional(bar: Option<&Bar>) -> Box<Person> {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("two constructors take the same parameter types (Bar)"),
            "unexpected diagnostics: {error_str}"
        );
    }

    // C# member identity ignores return type, so a helper named after the
    // consumed method would collide with any same-name-same-params member —
    // here a named constructor resolving to `Create(byte)`. The reserved
    // `__DiplomatCtor_{abi_name}` spelling can't come from Rust, so both
    // members coexist.
    #[test]
    fn ctor_helper_name_cannot_collide_with_named_constructor() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                pub struct Person;

                impl Person {
                    #[diplomat::attr(auto, constructor)]
                    pub fn create(age: u8) -> Box<Person> {
                        unimplemented!()
                    }

                    #[diplomat::attr(auto, named_constructor = "create")]
                    pub fn make(age: u8) -> Box<Person> {
                        unimplemented!()
                    }
                }
            }
        };

        let (files, errors) = run_dotnet(tk_stream);
        assert!(
            errors.is_empty(),
            "unexpected diagnostics: {}",
            errors.join("\n")
        );

        let person = files.get("Person.cs").expect("expected Person.cs output");
        assert!(
            person.contains("public static Person Create(byte age)"),
            "the named constructor should render under its resolved name:\n{person}"
        );
        assert!(
            person.contains("__DiplomatCtor_Person_create(byte age)"),
            "the constructor helper should use the reserved name:\n{person}"
        );
        assert!(
            !person.contains("Raw.Person* Create("),
            "no helper may share the named constructor's spelling:\n{person}"
        );
    }

    // Enum methods don't render at all, so a constructor attr on one would
    // vanish silently — same guard shape as `enum_comparison_is_rejected`.
    #[test]
    fn enum_constructor_is_rejected() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                pub enum Level {
                    Low,
                    High,
                }

                impl Level {
                    #[diplomat::attr(auto, constructor)]
                    pub fn create() -> Level {
                        unimplemented!()
                    }
                }
            }
        };

        let (_files, errors) = run_dotnet(tk_stream);
        let error_str = errors.join("\n");
        assert!(
            error_str.contains("constructor `create` on enum `Level` is not supported"),
            "unexpected diagnostics: {error_str}"
        );
    }
}
