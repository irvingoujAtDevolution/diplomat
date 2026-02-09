use ironrdp_cliprdr::backend::CliprdrBackendFactory;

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
    /// # Notes
    /// - [`WinClipboard`] must be kept alive for the lifetime of the [`crate::CliprdrProxy`] instance. If
    ///   [`WinClipboard`] is dropped, the [`crate::CliprdrProxy`] instance will be unusable (channel receiver
    ///   will be closed).
    ///
    /// # Errors
    ///
    /// Returns an error if the underlying [`WinClipboard::new`](ironrdp_cliprdr_native::WinClipboard::new) call fails.
    pub fn init(
        cliprdr_event_sender: impl CliprdrMessageSender + 'static,
    ) -> anyhow::Result<(WinClipboardGuard, Box<dyn CliprdrBackendFactory + Send>)> {
        let cliprdr = ironrdp_cliprdr_native::WinClipboard::new(cliprdr_event_sender)?;
        let backend_factory = cliprdr.backend_factory();

        Ok((WinClipboardGuard { _guard: cliprdr }, backend_factory))
    }
}
