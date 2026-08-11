#![allow(
    unused_crate_dependencies,
    reason = "integration test binary inherits package deps; only the native DSM API is needed here"
)]
#![cfg(all(windows, feature = "native-dsm"))]

use core::ffi::{CStr, c_void};
use core::ptr::NonNull;

use ironultravnc_impl::{DsmLibrary, NativeDsmError, NativeDsmPlugin};

struct MissingStartup;

// SAFETY: this mock intentionally resolves no symbols, so it cannot return an invalid address.
unsafe impl DsmLibrary for MissingStartup {
    fn symbol(&self, _name: &'static CStr) -> Option<NonNull<c_void>> {
        None
    }

    fn unload(&mut self) -> Result<(), NativeDsmError> {
        Ok(())
    }
}

#[test]
fn rejects_a_mock_dll_missing_a_required_export() {
    let error = NativeDsmPlugin::from_library(MissingStartup).expect_err("missing Startup must be rejected");

    assert_eq!(error, NativeDsmError::MissingExport("Startup"));
}
