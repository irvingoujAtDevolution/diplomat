//! Windows adapter for UltraVNC DSM plug-in DLLs.
//!
//! This module is deliberately only available with the `native-dsm` feature on Windows. It covers
//! the `IDSMPlugin` and `IDSMIntegratedPlugin` layouts documented by FreeVNC. The plug-in keeps
//! ownership of the pointers returned from its methods; this adapter copies returned buffers before
//! making another plug-in call or exposing data to Rust.

use alloc::vec::Vec;
use core::ffi::{CStr, c_char, c_int, c_void};
use core::fmt;
use core::mem::{self, size_of};
use core::ptr::{self, NonNull};
use std::os::windows::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use ironvnc_connector::{ConnectorError, ConnectorErrorExt as _, ConnectorResult};
use windows_sys::Win32::Foundation::{FreeLibrary, GetLastError, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LoadLibraryExW,
};

use super::{DsmChallengeResult, DsmPlugin, DsmResponse};

/// Failure while loading or controlling a native DSM plug-in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativeDsmError {
    /// Windows could not resolve a relative plug-in path.
    PathResolutionFailed { path: PathBuf, message: String },
    /// Windows could not load the requested DLL.
    LoadFailed { path: PathBuf, last_error: u32 },
    /// The DLL omitted an export required by the confirmed DSM ABI.
    MissingExport(&'static str),
    /// The DLL returned a null plug-in interface pointer.
    NullInterface(DsmInterfaceKind),
    /// A required virtual method was null.
    MissingMethod {
        interface: DsmInterfaceKind,
        method: &'static str,
    },
    /// `Startup` rejected the plug-in.
    StartupFailed(c_int),
    /// `Reset` rejected the plug-in.
    ResetFailed(c_int),
    /// `Shutdown` rejected the plug-in.
    ShutdownFailed(c_int),
    /// Windows could not unload the DLL.
    UnloadFailed(u32),
    /// The caller attempted to use an adapter after `close`.
    Closed,
}

impl fmt::Display for NativeDsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PathResolutionFailed { path, message } => {
                write!(f, "failed to resolve DSM plug-in path {}: {message}", path.display())
            }
            Self::LoadFailed { path, last_error } => {
                write!(
                    f,
                    "failed to load DSM plug-in {} (windows error {last_error})",
                    path.display()
                )
            }
            Self::MissingExport(name) => write!(f, "dsm plug-in is missing required export {name}"),
            Self::NullInterface(kind) => write!(f, "dsm plug-in returned a null {kind:?} interface"),
            Self::MissingMethod { interface, method } => {
                write!(f, "dsm plug-in {interface:?} interface has no {method} method")
            }
            Self::StartupFailed(status) => write!(f, "dsm plug-in Startup failed with status {status}"),
            Self::ResetFailed(status) => write!(f, "dsm plug-in Reset failed with status {status}"),
            Self::ShutdownFailed(status) => write!(f, "dsm plug-in Shutdown failed with status {status}"),
            Self::UnloadFailed(last_error) => write!(f, "failed to unload dsm plug-in (windows error {last_error})"),
            Self::Closed => f.write_str("dsm plug-in has already been closed"),
        }
    }
}

impl core::error::Error for NativeDsmError {}

/// The DSM object ABI selected from a DLL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsmInterfaceKind {
    /// FreeVNC's `IDSMPlugin` layout, used for the legacy type 114 security path.
    Legacy,
    /// FreeVNC's `IDSMIntegratedPlugin` layout, used for the type 115 integrated handshake.
    Integrated,
}

/// A loaded native library that can resolve DSM exports.
///
/// This is public so callers can substitute a test double. Implementations must keep every
/// resolved address valid until `unload` completes.
///
/// # Safety
///
/// `symbol` must return only addresses that remain valid until `unload` completes. The address for
/// each DSM export must use the ABI documented by FreeVNC; `NativeDsmPlugin` invokes those
/// addresses after converting them to the corresponding function-pointer type.
pub unsafe trait DsmLibrary: Send + Sync {
    /// Finds a null-terminated exported symbol.
    fn symbol(&self, name: &'static CStr) -> Option<NonNull<c_void>>;

    /// Releases the native module.
    fn unload(&mut self) -> Result<(), NativeDsmError>;
}

/// Native Windows module handle with safe DLL search flags.
pub struct WindowsDsmLibrary {
    handle: HMODULE,
}

// SAFETY: A module handle is reference-counted by Windows and all adapter calls require `&mut self`.
unsafe impl Send for WindowsDsmLibrary {}
// SAFETY: Immutable access only resolves exports while the handle remains loaded.
unsafe impl Sync for WindowsDsmLibrary {}

impl fmt::Debug for WindowsDsmLibrary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowsDsmLibrary")
            .field("handle", &self.handle)
            .finish()
    }
}

impl WindowsDsmLibrary {
    /// Loads a DSM DLL without searching the process current directory.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, NativeDsmError> {
        let requested_path = path.as_ref();
        let path = absolute_path(requested_path)?;
        let path_wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let handle = unsafe {
            // SAFETY: `path_wide` is nul-terminated and remains alive for the call. The flags
            // constrain dependent-DLL resolution to the plug-in directory and system defaults.
            LoadLibraryExW(
                path_wide.as_ptr(),
                ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
            )
        };

        if handle.is_null() {
            return Err(NativeDsmError::LoadFailed {
                path,
                last_error: unsafe {
                    // SAFETY: immediately retrieves the thread-local error from LoadLibraryExW.
                    GetLastError()
                },
            });
        }

        Ok(Self { handle })
    }
}

// SAFETY: Windows keeps export addresses valid while its module handle remains loaded.
unsafe impl DsmLibrary for WindowsDsmLibrary {
    fn symbol(&self, name: &'static CStr) -> Option<NonNull<c_void>> {
        let proc = unsafe {
            // SAFETY: `name` is a static nul-terminated C string and `handle` is live until unload.
            GetProcAddress(self.handle, name.as_ptr().cast())
        }?;

        NonNull::new(raw_symbol_address(proc))
    }

    fn unload(&mut self) -> Result<(), NativeDsmError> {
        if self.handle.is_null() {
            return Ok(());
        }

        let handle = mem::replace(&mut self.handle, ptr::null_mut());
        let unloaded = unsafe {
            // SAFETY: `handle` came from LoadLibraryExW and is released exactly once.
            FreeLibrary(handle)
        };
        if unloaded == 0 {
            return Err(NativeDsmError::UnloadFailed(unsafe {
                // SAFETY: immediately retrieves the thread-local error from FreeLibrary.
                GetLastError()
            }));
        }

        Ok(())
    }
}

fn absolute_path(path: &Path) -> Result<PathBuf, NativeDsmError> {
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }

    std::env::current_dir()
        .map(|directory| directory.join(path))
        .map_err(|error| NativeDsmError::PathResolutionFailed {
            path: path.to_path_buf(),
            message: error.to_string(),
        })
}

impl Drop for WindowsDsmLibrary {
    fn drop(&mut self) {
        let _ = self.unload();
    }
}

#[expect(
    clippy::as_conversions,
    reason = "Windows FARPROC is intentionally stored as an opaque pointer before ABI-checked recovery."
)]
fn raw_symbol_address(proc: unsafe extern "system" fn() -> isize) -> *mut c_void {
    (proc as *const ()).cast_mut().cast()
}

type Startup = unsafe extern "system" fn() -> c_int;
type Shutdown = unsafe extern "system" fn() -> c_int;
type Reset = unsafe extern "system" fn() -> c_int;
type CreateLegacyPlugin = unsafe extern "system" fn() -> *mut LegacyPlugin;
type CreateIntegratedPlugin = unsafe extern "system" fn() -> *mut IntegratedPlugin;
type DisposeLegacy = unsafe extern "system" fn(*mut LegacyPlugin, u8) -> *mut c_void;
type DisposeIntegrated = unsafe extern "system" fn(*mut IntegratedPlugin, u8) -> *mut c_void;
type TransformLegacy = unsafe extern "system" fn(*mut LegacyPlugin, *mut u8, c_int, *mut c_int) -> *mut u8;
type TransformIntegrated = unsafe extern "system" fn(*mut IntegratedPlugin, *mut u8, c_int, *mut c_int) -> *mut u8;
type RestoreLegacy = unsafe extern "system" fn(*mut LegacyPlugin, *mut u8, c_int, *mut c_int) -> *mut u8;
type RestoreIntegrated = unsafe extern "system" fn(*mut IntegratedPlugin, *mut u8, c_int, *mut c_int) -> *mut u8;
type SetPasswordData = unsafe extern "system" fn(*mut IntegratedPlugin, *const u8, c_int);
type HandleChallenge = unsafe extern "system" fn(*mut IntegratedPlugin, *const u8, c_int, c_int, *mut u8, *mut u8);
type GetResponse = unsafe extern "system" fn(*mut IntegratedPlugin, *mut *mut u8, *mut c_int, c_int, *mut u8);
type SetHandshakeComplete = unsafe extern "system" fn(*mut IntegratedPlugin);

#[repr(C)]
struct LegacyPlugin {
    vtable: *const LegacyVtable,
}

#[repr(C)]
struct LegacyVtable {
    dispose: Option<DisposeLegacy>,
    transform: Option<TransformLegacy>,
    restore: Option<RestoreLegacy>,
}

#[repr(C)]
struct IntegratedPlugin {
    vtable: *const IntegratedVtable,
}

#[repr(C)]
struct IntegratedVtable {
    dispose: Option<DisposeIntegrated>,
    transform: Option<TransformIntegrated>,
    restore: Option<RestoreIntegrated>,
    _free_memory: Option<unsafe extern "system" fn(*mut IntegratedPlugin, u8)>,
    _last_error: Option<unsafe extern "system" fn(*mut IntegratedPlugin) -> *const c_char>,
    _describe_settings: Option<unsafe extern "system" fn(*mut IntegratedPlugin) -> *const c_char>,
    set_handshake_complete: Option<SetHandshakeComplete>,
    _encrypt_bytes_with_key: Option<unsafe extern "system" fn()>,
    _decrypt_bytes_with_key: Option<unsafe extern "system" fn()>,
    _set_server_identification: Option<unsafe extern "system" fn()>,
    _set_server_options: Option<unsafe extern "system" fn()>,
    set_password_data: Option<SetPasswordData>,
    _get_challenge: Option<unsafe extern "system" fn()>,
    _handle_response: Option<unsafe extern "system" fn()>,
    _set_viewer_options: Option<unsafe extern "system" fn()>,
    handle_challenge: Option<HandleChallenge>,
    get_response: Option<GetResponse>,
}

#[derive(Clone, Copy)]
struct LegacyMethods {
    object: NonNull<LegacyPlugin>,
    dispose: DisposeLegacy,
    transform: TransformLegacy,
    restore: RestoreLegacy,
}

#[derive(Clone, Copy)]
struct IntegratedMethods {
    object: NonNull<IntegratedPlugin>,
    dispose: DisposeIntegrated,
    transform: TransformIntegrated,
    restore: RestoreIntegrated,
    set_password_data: SetPasswordData,
    handle_challenge: HandleChallenge,
    get_response: GetResponse,
    set_handshake_complete: SetHandshakeComplete,
}

#[derive(Clone, Copy)]
enum DsmInterface {
    Legacy(LegacyMethods),
    Integrated(IntegratedMethods),
}

impl DsmInterface {
    fn create(exports: DsmExports) -> Result<Self, NativeDsmError> {
        if let Some(create) = exports.create_integrated {
            let plugin = unsafe {
                // SAFETY: `create` was resolved as the confirmed CREATEINTEGRATEDPLUGININTERFACE ABI.
                create()
            };
            unsafe {
                // SAFETY: `plugin` is the result of the matching confirmed factory function.
                Self::integrated(plugin)
            }
        } else {
            let create = exports.create_legacy.ok_or(NativeDsmError::MissingExport(
                "CreatePluginInterface or CreateIntegratedPluginInterface",
            ))?;
            let plugin = unsafe {
                // SAFETY: `create` was resolved as the confirmed CREATEPLUGININTERFACE ABI.
                create()
            };
            unsafe {
                // SAFETY: `plugin` is the result of the matching confirmed factory function.
                Self::legacy(plugin)
            }
        }
    }

    unsafe fn legacy(plugin: *mut LegacyPlugin) -> Result<Self, NativeDsmError> {
        let object = NonNull::new(plugin).ok_or(NativeDsmError::NullInterface(DsmInterfaceKind::Legacy))?;
        let vtable = unsafe {
            // SAFETY: `object` was returned by CreatePluginInterface and has the FreeVNC layout.
            object.as_ref().vtable
        };
        let vtable = NonNull::new(vtable.cast_mut()).ok_or(NativeDsmError::MissingMethod {
            interface: DsmInterfaceKind::Legacy,
            method: "vtable",
        })?;
        let vtable = unsafe {
            // SAFETY: a non-null vtable pointer is part of the confirmed IDSMPlugin ABI.
            vtable.as_ref()
        };

        Ok(Self::Legacy(LegacyMethods {
            object,
            dispose: required_method(vtable.dispose, DsmInterfaceKind::Legacy, "Dispose")?,
            transform: required_method(vtable.transform, DsmInterfaceKind::Legacy, "TransformBuffer")?,
            restore: required_method(vtable.restore, DsmInterfaceKind::Legacy, "RestoreBuffer")?,
        }))
    }

    unsafe fn integrated(plugin: *mut IntegratedPlugin) -> Result<Self, NativeDsmError> {
        let object = NonNull::new(plugin).ok_or(NativeDsmError::NullInterface(DsmInterfaceKind::Integrated))?;
        let vtable = unsafe {
            // SAFETY: `object` was returned by CreateIntegratedPluginInterface and has FreeVNC's layout.
            object.as_ref().vtable
        };
        let vtable = NonNull::new(vtable.cast_mut()).ok_or(NativeDsmError::MissingMethod {
            interface: DsmInterfaceKind::Integrated,
            method: "vtable",
        })?;
        let vtable = unsafe {
            // SAFETY: a non-null vtable pointer is part of the confirmed IDSMIntegratedPlugin ABI.
            vtable.as_ref()
        };

        Ok(Self::Integrated(IntegratedMethods {
            object,
            dispose: required_method(vtable.dispose, DsmInterfaceKind::Integrated, "Dispose")?,
            transform: required_method(vtable.transform, DsmInterfaceKind::Integrated, "TransformBuffer")?,
            restore: required_method(vtable.restore, DsmInterfaceKind::Integrated, "RestoreBuffer")?,
            set_password_data: required_method(
                vtable.set_password_data,
                DsmInterfaceKind::Integrated,
                "SetPasswordData",
            )?,
            handle_challenge: required_method(
                vtable.handle_challenge,
                DsmInterfaceKind::Integrated,
                "HandleChallenge",
            )?,
            get_response: required_method(vtable.get_response, DsmInterfaceKind::Integrated, "GetResponse")?,
            set_handshake_complete: required_method(
                vtable.set_handshake_complete,
                DsmInterfaceKind::Integrated,
                "SetHandshakeComplete",
            )?,
        }))
    }

    fn kind(self) -> DsmInterfaceKind {
        match self {
            Self::Legacy(_) => DsmInterfaceKind::Legacy,
            Self::Integrated(_) => DsmInterfaceKind::Integrated,
        }
    }

    fn dispose(self) {
        match self {
            Self::Legacy(methods) => unsafe {
                // SAFETY: this adapter exclusively owns the interface created by the DLL.
                (methods.dispose)(methods.object.as_ptr(), 1);
            },
            Self::Integrated(methods) => unsafe {
                // SAFETY: this adapter exclusively owns the interface created by the DLL.
                (methods.dispose)(methods.object.as_ptr(), 1);
            },
        }
    }

    fn transform_or_restore(
        self,
        input: *mut u8,
        input_length: c_int,
        output_length: *mut c_int,
        restore: bool,
    ) -> *mut u8 {
        match self {
            Self::Legacy(methods) if restore => unsafe {
                // SAFETY: the vtable method is validated and pointers are valid for this synchronous call.
                (methods.restore)(methods.object.as_ptr(), input, input_length, output_length)
            },
            Self::Legacy(methods) => unsafe {
                // SAFETY: the vtable method is validated and pointers are valid for this synchronous call.
                (methods.transform)(methods.object.as_ptr(), input, input_length, output_length)
            },
            Self::Integrated(methods) if restore => unsafe {
                // SAFETY: the vtable method is validated and pointers are valid for this synchronous call.
                (methods.restore)(methods.object.as_ptr(), input, input_length, output_length)
            },
            Self::Integrated(methods) => unsafe {
                // SAFETY: the vtable method is validated and pointers are valid for this synchronous call.
                (methods.transform)(methods.object.as_ptr(), input, input_length, output_length)
            },
        }
    }

    fn restored_input_length(self, cleartext_length: c_int, ciphertext_length: *mut c_int) {
        match self {
            Self::Legacy(methods) => unsafe {
                // SAFETY: FreeVNC queries RestoreBuffer with null input; output storage is valid.
                (methods.restore)(
                    methods.object.as_ptr(),
                    ptr::null_mut(),
                    cleartext_length,
                    ciphertext_length,
                );
            },
            Self::Integrated(methods) => unsafe {
                // SAFETY: FreeVNC queries RestoreBuffer with null input; output storage is valid.
                (methods.restore)(
                    methods.object.as_ptr(),
                    ptr::null_mut(),
                    cleartext_length,
                    ciphertext_length,
                );
            },
        }
    }
}

fn required_method<T: Copy>(
    method: Option<T>,
    interface: DsmInterfaceKind,
    name: &'static str,
) -> Result<T, NativeDsmError> {
    method.ok_or(NativeDsmError::MissingMethod {
        interface,
        method: name,
    })
}

#[derive(Clone, Copy, Debug)]
struct DsmExports {
    startup: Startup,
    shutdown: Shutdown,
    reset: Reset,
    create_legacy: Option<CreateLegacyPlugin>,
    create_integrated: Option<CreateIntegratedPlugin>,
}

impl DsmExports {
    fn resolve(library: &dyn DsmLibrary) -> Result<Self, NativeDsmError> {
        // SAFETY: each export name is paired with its matching FreeVNC typedef below.
        let startup = unsafe { function(library.required_symbol(c"Startup")?) };
        // SAFETY: each export name is paired with its matching FreeVNC typedef below.
        let shutdown = unsafe { function(library.required_symbol(c"Shutdown")?) };
        // SAFETY: each export name is paired with its matching FreeVNC typedef below.
        let reset = unsafe { function(library.required_symbol(c"Reset")?) };
        let create_legacy = library.symbol(c"CreatePluginInterface").map(|address| unsafe {
            // SAFETY: the export name has the confirmed CREATEPLUGININTERFACE ABI.
            function(address)
        });
        let create_integrated = library
            .symbol(c"CreateIntegratedPluginInterface")
            .map(|address| unsafe {
                // SAFETY: the export name has the confirmed CREATEINTEGRATEDPLUGININTERFACE ABI.
                function(address)
            });

        if create_legacy.is_none() && create_integrated.is_none() {
            return Err(NativeDsmError::MissingExport(
                "CreatePluginInterface or CreateIntegratedPluginInterface",
            ));
        }

        Ok(Self {
            startup,
            shutdown,
            reset,
            create_legacy,
            create_integrated,
        })
    }
}

trait DsmLibraryExt {
    fn required_symbol(&self, name: &'static CStr) -> Result<NonNull<c_void>, NativeDsmError>;
}

impl<T: DsmLibrary + ?Sized> DsmLibraryExt for T {
    fn required_symbol(&self, name: &'static CStr) -> Result<NonNull<c_void>, NativeDsmError> {
        self.symbol(name)
            .ok_or_else(|| NativeDsmError::MissingExport(name.to_str().unwrap_or("<invalid DSM export name>")))
    }
}

/// Casts a resolved export address to its ABI-confirmed function type.
///
/// # Safety
///
/// The caller must use the exact function signature documented for the export. Every call site in
/// this module is paired with a FreeVNC typedef from `dsm.cpp`.
unsafe fn function<T: Copy>(address: NonNull<c_void>) -> T {
    assert_eq!(size_of::<T>(), size_of::<*mut c_void>());
    unsafe {
        // SAFETY: enforced by the caller contract and the pointer-size assertion above.
        mem::transmute_copy(&address.as_ptr())
    }
}

/// Safe `DsmPlugin` implementation backed by an existing Windows DSM DLL.
///
/// Construct this adapter, then pass it to [`super::DsmRuntime`]. Use `DsmRuntime::new_for` with
/// type 114 for `DsmInterfaceKind::Legacy`; type 115 requires `DsmInterfaceKind::Integrated`.
pub struct NativeDsmPlugin<L: DsmLibrary = WindowsDsmLibrary> {
    library: Option<L>,
    exports: DsmExports,
    interface: Option<DsmInterface>,
}

impl NativeDsmPlugin<WindowsDsmLibrary> {
    /// Loads, starts, and validates a Windows DSM DLL.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, NativeDsmError> {
        Self::from_library(WindowsDsmLibrary::load(path)?)
    }
}

impl<L: DsmLibrary> NativeDsmPlugin<L> {
    /// Creates an adapter from an already-loaded module.
    ///
    /// This supports deterministic tests and lets hosts enforce their own module-loading policy.
    pub fn from_library(mut library: L) -> Result<Self, NativeDsmError> {
        let exports = match DsmExports::resolve(&library) {
            Ok(exports) => exports,
            Err(error) => return close_library_after_error(&mut library, error),
        };

        let startup = unsafe {
            // SAFETY: `startup` was resolved as the confirmed DSM STARTUP ABI.
            (exports.startup)()
        };
        if startup < 0 {
            return close_library_after_error(&mut library, NativeDsmError::StartupFailed(startup));
        }

        let interface = match DsmInterface::create(exports) {
            Ok(interface) => interface,
            Err(error) => return shutdown_and_close_after_error(library, exports, error),
        };

        Ok(Self {
            library: Some(library),
            exports,
            interface: Some(interface),
        })
    }

    /// Returns the validated DLL interface kind.
    pub fn interface_kind(&self) -> Result<DsmInterfaceKind, NativeDsmError> {
        self.interface.map(DsmInterface::kind).ok_or(NativeDsmError::Closed)
    }

    /// Resets the native plug-in before another connection using the same adapter.
    pub fn reset(&mut self) -> Result<(), NativeDsmError> {
        self.require_open()?;
        let status = unsafe {
            // SAFETY: `reset` is valid while `library` is retained by this adapter.
            (self.exports.reset)()
        };
        if status < 0 {
            return Err(NativeDsmError::ResetFailed(status));
        }

        Ok(())
    }

    /// Disposes the DSM object, shuts down its DLL, and unloads the module.
    ///
    /// Call this explicitly to observe shutdown or unload errors. `Drop` performs the same cleanup
    /// but cannot report a failure. When `Shutdown` fails, the module stays loaded so code that the
    /// plug-in may still execute cannot be unmapped.
    pub fn close(&mut self) -> Result<(), NativeDsmError> {
        if self.library.is_none() {
            return Ok(());
        }

        if let Some(interface) = self.interface.take() {
            interface.dispose();
        }

        let shutdown = unsafe {
            // SAFETY: the module remains loaded until the successful unload below.
            (self.exports.shutdown)()
        };
        if shutdown == 0 {
            let library = self.library.take().ok_or(NativeDsmError::Closed)?;
            // A failing Shutdown means plug-in code may still be executing. Do not permit a
            // later Drop to retry shutdown and potentially unload the module.
            Box::leak(Box::new(library));
            return Err(NativeDsmError::ShutdownFailed(shutdown));
        }

        let mut library = self.library.take().ok_or(NativeDsmError::Closed)?;
        library.unload()
    }

    fn require_open(&self) -> Result<DsmInterface, NativeDsmError> {
        self.interface.ok_or(NativeDsmError::Closed)
    }

    fn transform_or_restore(&mut self, input: &[u8], restore: bool) -> ConnectorResult<Vec<u8>> {
        let interface = self.connector_interface()?;
        let input_length = dsm_length(input.len())?;
        // DSM declares this parameter mutable. Keep plug-ins from mutating the caller's Rust slice.
        let mut input = input.to_vec();
        let mut output_length = 0;
        let output = interface.transform_or_restore(input.as_mut_ptr(), input_length, &mut output_length, restore);

        copy_plugin_buffer(output, output_length)
    }

    fn connector_interface(&self) -> ConnectorResult<DsmInterface> {
        self.require_open()
            .map_err(|_| ConnectorError::general("native dsm plugin has been closed"))
    }
}

impl<L: DsmLibrary> fmt::Debug for NativeDsmPlugin<L> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NativeDsmPlugin")
            .field("loaded", &self.library.is_some())
            .field("interface", &self.interface.map(DsmInterface::kind))
            .finish()
    }
}

// SAFETY: All calls require `&mut self`, native interface pointers never escape, and output
// buffers are copied before another native call can invalidate them.
unsafe impl<L: DsmLibrary> Send for NativeDsmPlugin<L> {}
// SAFETY: The adapter exposes no shared native calls; `Sync` only permits immutable inspection.
unsafe impl<L: DsmLibrary> Sync for NativeDsmPlugin<L> {}

impl<L: DsmLibrary> Drop for NativeDsmPlugin<L> {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

impl<L: DsmLibrary> DsmPlugin for NativeDsmPlugin<L> {
    fn set_password(&mut self, password: Option<&[u8]>) -> ConnectorResult<()> {
        let DsmInterface::Integrated(methods) = self.connector_interface()? else {
            return Err(ConnectorError::general(
                "legacy DSM plug-ins do not implement the integrated password interface",
            ));
        };
        let (password, password_length) = match password {
            Some(password) => (password.as_ptr(), dsm_length(password.len())?),
            None => (ptr::null(), 0),
        };

        unsafe {
            // SAFETY: SetPasswordData is validated during construction; a null pointer with zero
            // length is the FreeVNC reset call and a non-null slice pointer remains valid for the call.
            (methods.set_password_data)(methods.object.as_ptr(), password, password_length);
        }
        Ok(())
    }

    fn handle_challenge(&mut self, challenge: &[u8], sequence: usize) -> ConnectorResult<DsmChallengeResult> {
        let DsmInterface::Integrated(methods) = self.connector_interface()? else {
            return Err(ConnectorError::general(
                "legacy DSM plug-ins do not implement the integrated challenge interface",
            ));
        };
        let challenge_length = dsm_length(challenge.len())?;
        let sequence = dsm_length(sequence)?;
        let mut password_ok = 0;
        let mut passphrase_required = 0;

        unsafe {
            // SAFETY: HandleChallenge is validated during construction and all input/output pointers
            // are valid for the duration of this synchronous call.
            (methods.handle_challenge)(
                methods.object.as_ptr(),
                challenge.as_ptr(),
                challenge_length,
                sequence,
                &mut password_ok,
                &mut passphrase_required,
            );
        }

        if password_ok != 0 {
            Ok(DsmChallengeResult::PasswordAccepted)
        } else {
            let _ = passphrase_required;
            Ok(DsmChallengeResult::PasswordRequired)
        }
    }

    fn response(&mut self, sequence: usize) -> ConnectorResult<DsmResponse> {
        let DsmInterface::Integrated(methods) = self.connector_interface()? else {
            return Err(ConnectorError::general(
                "legacy DSM plug-ins do not implement the integrated response interface",
            ));
        };
        let sequence = dsm_length(sequence)?;
        let mut response = ptr::null_mut();
        let mut response_length = 0;
        let mut expects_challenge = 0;

        unsafe {
            // SAFETY: GetResponse is validated during construction and output parameter storage is
            // valid for the call. The returned DLL-owned buffer is copied before returning.
            (methods.get_response)(
                methods.object.as_ptr(),
                &mut response,
                &mut response_length,
                sequence,
                &mut expects_challenge,
            );
        }

        Ok(DsmResponse {
            // FreeVNC's confirmed IDSMIntegratedPlugin ABI exposes only pointerless
            // `FreeMemory(this, bool)`, and its client does not call it after GetResponse. The
            // returned pointer therefore remains DLL-owned; copy it before any subsequent DLL call.
            data: copy_plugin_buffer(response, response_length)?,
            expects_challenge: expects_challenge != 0,
        })
    }

    fn set_handshake_complete(&mut self) -> ConnectorResult<()> {
        let DsmInterface::Integrated(methods) = self.connector_interface()? else {
            return Err(ConnectorError::general(
                "legacy DSM plug-ins do not implement the integrated handshake interface",
            ));
        };

        unsafe {
            // SAFETY: SetHandshakeComplete is validated during construction.
            (methods.set_handshake_complete)(methods.object.as_ptr());
        }
        Ok(())
    }

    fn transform(&mut self, cleartext: &[u8]) -> ConnectorResult<Vec<u8>> {
        self.transform_or_restore(cleartext, false)
    }

    fn restored_input_length(&mut self, cleartext_len: usize) -> ConnectorResult<usize> {
        let interface = self.connector_interface()?;
        let cleartext_len = dsm_length(cleartext_len)?;
        let mut ciphertext_len = 0;

        // FreeVNC queries RestoreBuffer with a null buffer to calculate the transport input size.
        // This ABI behavior is confirmed in freevnc/netbuffer.c.
        interface.restored_input_length(cleartext_len, &mut ciphertext_len);

        checked_output_length(ciphertext_len)
    }

    fn restore(&mut self, ciphertext: &[u8]) -> ConnectorResult<Vec<u8>> {
        self.transform_or_restore(ciphertext, true)
    }
}

fn close_library_after_error<T, L: DsmLibrary>(library: &mut L, error: NativeDsmError) -> Result<T, NativeDsmError> {
    match library.unload() {
        Ok(()) => Err(error),
        Err(unload) => Err(unload),
    }
}

fn shutdown_and_close_after_error<T, L: DsmLibrary>(
    mut library: L,
    exports: DsmExports,
    error: NativeDsmError,
) -> Result<T, NativeDsmError> {
    let shutdown = unsafe {
        // SAFETY: the module was started successfully and remains loaded for the shutdown call.
        (exports.shutdown)()
    };
    if shutdown == 0 {
        // Like FreeVNC, keep a module mapped after Shutdown fails. Returning it by value would
        // invoke the library drop handler and unload code that may still be executing.
        Box::leak(Box::new(library));
        return Err(NativeDsmError::ShutdownFailed(shutdown));
    }

    close_library_after_error(&mut library, error)
}

fn dsm_length(length: usize) -> ConnectorResult<c_int> {
    c_int::try_from(length).map_err(|_| ConnectorError::general("DSM buffer exceeds the native ABI size limit"))
}

fn checked_output_length(length: c_int) -> ConnectorResult<usize> {
    usize::try_from(length).map_err(|_| ConnectorError::general("DSM plug-in returned a negative buffer length"))
}

fn copy_plugin_buffer(buffer: *mut u8, length: c_int) -> ConnectorResult<Vec<u8>> {
    let length = checked_output_length(length)?;
    if length == 0 {
        return Ok(Vec::new());
    }
    let buffer = NonNull::new(buffer).ok_or_else(|| ConnectorError::general("DSM plug-in returned a null buffer"))?;
    let data = unsafe {
        // SAFETY: a non-zero output length requires a non-null pointer. The confirmed DSM ABI keeps
        // the returned buffer valid until the next plug-in call, and this copies it immediately.
        core::slice::from_raw_parts(buffer.as_ptr(), length)
    };
    Ok(data.to_vec())
}

#[cfg(test)]
mod tests {
    use core::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
    use std::sync::Mutex;

    use super::*;

    static TEST_LOCK: Mutex<()> = Mutex::new(());
    static DISPOSED: AtomicUsize = AtomicUsize::new(0);
    static UNLOADED: AtomicUsize = AtomicUsize::new(0);
    static SHUTDOWN_STATUS: AtomicI32 = AtomicI32::new(1);
    static PASSWORD_SET: AtomicUsize = AtomicUsize::new(0);
    static CHALLENGE_HANDLED: AtomicUsize = AtomicUsize::new(0);
    static RESPONSE_REQUESTED: AtomicUsize = AtomicUsize::new(0);
    static HANDSHAKE_COMPLETED: AtomicUsize = AtomicUsize::new(0);
    static TRANSFORMED: [u8; 2] = [0xAA, 0xBB];
    static RESTORED: [u8; 1] = [0xCC];
    static RESPONSE: [u8; 2] = [0xDD, 0xEE];

    fn test_symbol<T: Copy>(function: T) -> NonNull<c_void> {
        assert_eq!(size_of::<T>(), size_of::<*mut c_void>());
        let pointer = unsafe {
            // SAFETY: test functions have pointer-sized representations and are cast back only to
            // their original ABI by the mock library.
            mem::transmute_copy::<T, *mut c_void>(&function)
        };
        unsafe {
            // SAFETY: function pointers are non-null.
            NonNull::new_unchecked(pointer)
        }
    }

    unsafe extern "system" fn startup() -> c_int {
        0
    }

    unsafe extern "system" fn shutdown() -> c_int {
        SHUTDOWN_STATUS.load(Ordering::SeqCst)
    }

    unsafe extern "system" fn reset() -> c_int {
        0
    }

    unsafe extern "system" fn dispose_legacy(plugin: *mut LegacyPlugin, _free: u8) -> *mut c_void {
        DISPOSED.fetch_add(1, Ordering::SeqCst);
        unsafe {
            // SAFETY: `plugin` was allocated by create_legacy below.
            drop(Box::from_raw(plugin));
        }
        ptr::null_mut()
    }

    unsafe extern "system" fn transform_legacy(
        _plugin: *mut LegacyPlugin,
        _input: *mut u8,
        _input_length: c_int,
        output_length: *mut c_int,
    ) -> *mut u8 {
        unsafe {
            // SAFETY: the test adapter provides storage for the output length.
            *output_length = c_int::try_from(TRANSFORMED.len()).expect("test length fits c_int");
        }
        TRANSFORMED.as_ptr().cast_mut()
    }

    unsafe extern "system" fn restore_legacy(
        _plugin: *mut LegacyPlugin,
        input: *mut u8,
        _input_length: c_int,
        output_length: *mut c_int,
    ) -> *mut u8 {
        unsafe {
            // SAFETY: the test adapter provides storage for the output length.
            *output_length = if input.is_null() {
                3
            } else {
                c_int::try_from(RESTORED.len()).expect("test length fits c_int")
            };
        }
        RESTORED.as_ptr().cast_mut()
    }

    static LEGACY_VTABLE: LegacyVtable = LegacyVtable {
        dispose: Some(dispose_legacy),
        transform: Some(transform_legacy),
        restore: Some(restore_legacy),
    };

    unsafe extern "system" fn create_legacy() -> *mut LegacyPlugin {
        Box::into_raw(Box::new(LegacyPlugin { vtable: &LEGACY_VTABLE }))
    }

    unsafe extern "system" fn dispose_integrated(plugin: *mut IntegratedPlugin, _free: u8) -> *mut c_void {
        DISPOSED.fetch_add(1, Ordering::SeqCst);
        unsafe {
            // SAFETY: `plugin` was allocated by create_integrated below.
            drop(Box::from_raw(plugin));
        }
        ptr::null_mut()
    }

    unsafe extern "system" fn transform_integrated(
        _plugin: *mut IntegratedPlugin,
        _input: *mut u8,
        _input_length: c_int,
        output_length: *mut c_int,
    ) -> *mut u8 {
        unsafe {
            // SAFETY: the test adapter provides storage for the output length.
            *output_length = c_int::try_from(TRANSFORMED.len()).expect("test length fits c_int");
        }
        TRANSFORMED.as_ptr().cast_mut()
    }

    unsafe extern "system" fn restore_integrated(
        _plugin: *mut IntegratedPlugin,
        _input: *mut u8,
        _input_length: c_int,
        output_length: *mut c_int,
    ) -> *mut u8 {
        unsafe {
            // SAFETY: the test adapter provides storage for the output length.
            *output_length = c_int::try_from(RESTORED.len()).expect("test length fits c_int");
        }
        RESTORED.as_ptr().cast_mut()
    }

    unsafe extern "system" fn set_password_data(
        _plugin: *mut IntegratedPlugin,
        _password: *const u8,
        _password_length: c_int,
    ) {
        PASSWORD_SET.fetch_add(1, Ordering::SeqCst);
    }

    unsafe extern "system" fn handle_challenge(
        _plugin: *mut IntegratedPlugin,
        _challenge: *const u8,
        _challenge_length: c_int,
        _sequence: c_int,
        password_ok: *mut u8,
        passphrase_required: *mut u8,
    ) {
        CHALLENGE_HANDLED.fetch_add(1, Ordering::SeqCst);
        unsafe {
            // SAFETY: the adapter provides storage for this callback result.
            *password_ok = 1;
        }
        unsafe {
            // SAFETY: the adapter provides storage for this callback result.
            *passphrase_required = 0;
        }
    }

    unsafe extern "system" fn get_response(
        _plugin: *mut IntegratedPlugin,
        response: *mut *mut u8,
        response_length: *mut c_int,
        _sequence: c_int,
        expects_challenge: *mut u8,
    ) {
        RESPONSE_REQUESTED.fetch_add(1, Ordering::SeqCst);
        unsafe {
            // SAFETY: the adapter provides storage for this callback result.
            *response = RESPONSE.as_ptr().cast_mut();
        }
        unsafe {
            // SAFETY: the adapter provides storage for this callback result.
            *response_length = c_int::try_from(RESPONSE.len()).expect("test length fits c_int");
        }
        unsafe {
            // SAFETY: the adapter provides storage for this callback result.
            *expects_challenge = 1;
        }
    }

    unsafe extern "system" fn set_handshake_complete(_plugin: *mut IntegratedPlugin) {
        HANDSHAKE_COMPLETED.fetch_add(1, Ordering::SeqCst);
    }

    static INTEGRATED_VTABLE: IntegratedVtable = IntegratedVtable {
        dispose: Some(dispose_integrated),
        transform: Some(transform_integrated),
        restore: Some(restore_integrated),
        _free_memory: None,
        _last_error: None,
        _describe_settings: None,
        set_handshake_complete: Some(set_handshake_complete),
        _encrypt_bytes_with_key: None,
        _decrypt_bytes_with_key: None,
        _set_server_identification: None,
        _set_server_options: None,
        set_password_data: Some(set_password_data),
        _get_challenge: None,
        _handle_response: None,
        _set_viewer_options: None,
        handle_challenge: Some(handle_challenge),
        get_response: Some(get_response),
    };

    unsafe extern "system" fn create_integrated() -> *mut IntegratedPlugin {
        Box::into_raw(Box::new(IntegratedPlugin {
            vtable: &INTEGRATED_VTABLE,
        }))
    }

    #[derive(Default)]
    struct MockLibrary {
        missing_startup: bool,
        integrated: bool,
    }

    // SAFETY: every symbol is a matching static mock function that remains valid until unload.
    unsafe impl DsmLibrary for MockLibrary {
        fn symbol(&self, name: &'static CStr) -> Option<NonNull<c_void>> {
            if self.missing_startup && name == c"Startup" {
                return None;
            }

            let symbol = match name {
                name if name == c"Startup" => test_symbol::<Startup>(startup),
                name if name == c"Shutdown" => test_symbol::<Shutdown>(shutdown),
                name if name == c"Reset" => test_symbol::<Reset>(reset),
                name if name == c"CreatePluginInterface" && !self.integrated => {
                    test_symbol::<CreateLegacyPlugin>(create_legacy)
                }
                name if name == c"CreateIntegratedPluginInterface" && self.integrated => {
                    test_symbol::<CreateIntegratedPlugin>(create_integrated)
                }
                _ => return None,
            };
            Some(symbol)
        }

        fn unload(&mut self) -> Result<(), NativeDsmError> {
            UNLOADED.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    #[test]
    fn rejects_a_dll_missing_a_required_export() {
        let _guard = TEST_LOCK.lock().expect("test lock");
        let error = DsmExports::resolve(&MockLibrary {
            missing_startup: true,
            ..Default::default()
        })
        .expect_err("missing Startup must be rejected");

        assert_eq!(error, NativeDsmError::MissingExport("Startup"));
    }

    #[test]
    fn qualifies_relative_dll_paths() {
        let _guard = TEST_LOCK.lock().expect("test lock");

        assert!(
            absolute_path(Path::new("plugin.dsm"))
                .expect("relative path resolves")
                .is_absolute()
        );
    }

    #[test]
    fn legacy_adapter_copies_buffers_and_runs_the_full_lifecycle() {
        let _guard = TEST_LOCK.lock().expect("test lock");
        DISPOSED.store(0, Ordering::SeqCst);
        UNLOADED.store(0, Ordering::SeqCst);
        SHUTDOWN_STATUS.store(1, Ordering::SeqCst);
        let mut plugin = NativeDsmPlugin::from_library(MockLibrary::default()).expect("mock DLL loads");

        assert_eq!(plugin.interface_kind(), Ok(DsmInterfaceKind::Legacy));
        assert_eq!(plugin.transform(&[1]).expect("transform"), TRANSFORMED);
        assert_eq!(plugin.restored_input_length(1).expect("length query"), 3);
        assert_eq!(plugin.restore(&[1, 2, 3]).expect("restore"), RESTORED);
        plugin.reset().expect("reset");
        plugin.close().expect("close");

        assert_eq!(DISPOSED.load(Ordering::SeqCst), 1);
        assert_eq!(UNLOADED.load(Ordering::SeqCst), 1);
        assert_eq!(plugin.interface_kind(), Err(NativeDsmError::Closed));
    }

    #[test]
    fn failed_shutdown_keeps_the_library_mapped_without_retrying() {
        let _guard = TEST_LOCK.lock().expect("test lock");
        DISPOSED.store(0, Ordering::SeqCst);
        UNLOADED.store(0, Ordering::SeqCst);
        SHUTDOWN_STATUS.store(0, Ordering::SeqCst);

        {
            let mut plugin = NativeDsmPlugin::from_library(MockLibrary::default()).expect("mock DLL loads");

            assert_eq!(plugin.close(), Err(NativeDsmError::ShutdownFailed(0)));
            assert_eq!(UNLOADED.load(Ordering::SeqCst), 0);
            assert_eq!(plugin.interface_kind(), Err(NativeDsmError::Closed));
        }

        assert_eq!(UNLOADED.load(Ordering::SeqCst), 0);
        SHUTDOWN_STATUS.store(1, Ordering::SeqCst);
    }

    #[test]
    fn integrated_adapter_dispatches_the_confirmed_handshake_callbacks() {
        let _guard = TEST_LOCK.lock().expect("test lock");
        DISPOSED.store(0, Ordering::SeqCst);
        UNLOADED.store(0, Ordering::SeqCst);
        SHUTDOWN_STATUS.store(1, Ordering::SeqCst);
        PASSWORD_SET.store(0, Ordering::SeqCst);
        CHALLENGE_HANDLED.store(0, Ordering::SeqCst);
        RESPONSE_REQUESTED.store(0, Ordering::SeqCst);
        HANDSHAKE_COMPLETED.store(0, Ordering::SeqCst);
        let mut plugin = NativeDsmPlugin::from_library(MockLibrary {
            integrated: true,
            ..Default::default()
        })
        .expect("mock DLL loads");

        assert_eq!(plugin.interface_kind(), Ok(DsmInterfaceKind::Integrated));
        plugin.set_password(Some(b"password")).expect("set password");
        assert_eq!(
            plugin.handle_challenge(b"challenge", 0).expect("handle challenge"),
            DsmChallengeResult::PasswordAccepted
        );
        assert_eq!(
            plugin.response(0).expect("response"),
            DsmResponse {
                data: RESPONSE.to_vec(),
                expects_challenge: true,
            }
        );
        plugin.set_handshake_complete().expect("complete handshake");
        plugin.close().expect("close");

        assert_eq!(PASSWORD_SET.load(Ordering::SeqCst), 1);
        assert_eq!(CHALLENGE_HANDLED.load(Ordering::SeqCst), 1);
        assert_eq!(RESPONSE_REQUESTED.load(Ordering::SeqCst), 1);
        assert_eq!(HANDSHAKE_COMPLETED.load(Ordering::SeqCst), 1);
        assert_eq!(DISPOSED.load(Ordering::SeqCst), 1);
        assert_eq!(UNLOADED.load(Ordering::SeqCst), 1);
    }
}
