use ironrdp_cliprdr::backend::CliprdrBackendFactory;
use ironrdp_cliprdr_native::HWND as CliprdrHwnd;

use crate::CliprdrMessageSender;

/// Windows-specific clipboard backend implementation. See [`WinClipboard::init`] for more usage
/// information.
pub struct WinClipboard;

/// Guard for [`WinClipboard`] instance.
#[must_use]
pub struct WinClipboardGuard {
    _guard: ironrdp_cliprdr_native::WinClipboard,
}

impl WinClipboard {
    /// Initialize Windows clipboard backend.
    ///
    /// # Safety
    /// - `handle` must be a valid window handle which should be valid for the lifetime of
    ///   the [`WinClipboard`] instance.
    ///
    /// # Notes
    /// - [`WinClipboard`] must be kept alive for the lifetime of the [`crate::CliprdrProxy`] instance. If
    ///   [`WinClipboard`] is dropped, the [`crate::CliprdrProxy`] instance will be unusable (channel receiver
    ///   will be closed).
    pub unsafe fn init(
        handle: windows::Win32::Foundation::HWND,
        cliprdr_event_sender: impl CliprdrMessageSender + 'static,
    ) -> anyhow::Result<(WinClipboardGuard, Box<dyn CliprdrBackendFactory + Send>)> {
        let cliprdr = ironrdp_cliprdr_native::WinClipboard::new(CliprdrHwnd(handle.0), cliprdr_event_sender)?;
        let backend_factory = cliprdr.backend_factory();

        Ok((WinClipboardGuard { _guard: cliprdr }, backend_factory))
    }
}
