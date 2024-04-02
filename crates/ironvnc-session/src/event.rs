use alloc::boxed::Box;
use alloc::collections::VecDeque;

use ironvnc_core::WriteBuf;
use ironvnc_rfc6143_pdu::clipboard::OwnedVncClipboard;

use crate::{Extension, FileTransferKind, Session, SessionResult};

pub type SessionCallback = Box<dyn FnOnce(&mut Session, &mut WriteBuf) -> SessionResult<()>>;

#[derive(Default)]
pub struct EventQueue {
    pub(crate) inner: VecDeque<SessionEvent>,
}

impl EventQueue {
    /// Returns the number of enqueued events
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns `true` if the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Enqueues a new session event
    pub fn enqueue(&mut self, event: SessionEvent) {
        self.inner.push_back(event);
    }

    /// Returns a back-to-front iterator, inspecting events from newer to older
    pub fn inspect(&self) -> impl Iterator<Item = &SessionEvent> {
        self.inner.iter().rev()
    }

    /// Returns a back-to-front iterator, for tampering with the events
    ///
    /// This is useful for transforming events when decorating another handler.
    pub fn tamper(&mut self) -> impl Iterator<Item = &mut SessionEvent> {
        self.inner.iter_mut()
    }

    // Note that it’s not possible to pop events from the queue directly.
    // Instead, it is intended that the user will use the `Session::pop_event` method.
}

/// Event fired by driving a [`Session`]
///
/// This typically indicates that something received from the server should be handled by a higher layer of the
/// application (e.g.: drawing the framebuffer, hiding the cursor, etc).
///
/// [`Range`] values should only be used to index into the previously processed frame, as that’s the only context
/// where it makes sense to do so.
pub enum SessionEvent {
    /// Server enabled or disabled framebuffer resizing capability
    FramebufferSetResizing {
        /// If enabled, the user may resize the framebuffer by feeding `ResizeFramebuffer` events to the [`Session`]
        enabled: bool,
    },
    /// The framebuffer has been resized by server
    FramebufferResized { width: usize, height: usize },
    /// The framebuffer has been updated at the specified region
    FramebufferUpdated {
        top: u16,
        left: u16,
        width: u16,
        height: u16,
    },
    /// The default system cursor should be restored
    PointerIconRestored,
    /// The cursor should be hidden
    PointerHidden,
    /// The cursor framebuffer has changed
    PointerIconChanged,
    /// The pointer has been moved by server
    PointerMoved { x: u16, y: u16 },
    /// Clipboard data received from the server.
    Clipboard(OwnedVncClipboard),
    /// A [`FnOnce`] which must be called on the [`Session`] which emitted it
    ///
    /// These callbacks are a way for handlers to defer changes to the [`Session`].
    /// This is typically used to register or remove handlers dynamically.
    Callback(SessionCallback),
    /// A user-defined extension which can be downcasted back into the original concrete type
    ///
    /// This is typically used for extending the client outside of the RFB specification.
    /// It is recommended to match on the [TypeId] of the extension first, in order to
    /// perform a non-linear lookup before attempting to downcast (in a then non fallible way).
    ///
    /// [TypeId]: core::any::TypeId
    Custom(Extension),
    /// A file transfer event happened.
    FileTransfer(FileTransferEvent),
    /// The session is terminated
    Terminate,
}

/// File transfer specific events.
pub enum FileTransferEvent {
    /// File transfer started.
    FileTransferStarted {
        file_name: alloc::string::String,
        size: usize,
        kind: FileTransferKind,
    },
    /// Received or sent a file chunk.
    TransferredChunk { size: usize },
    /// File tranfer finished.
    FileTransferFinished,
    /// File transferred finished with an error.
    FileTransferFailed { error: anyhow::Error },
}
