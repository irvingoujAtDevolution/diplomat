use alloc::boxed::Box;
use alloc::collections::VecDeque;
use core::ops::Range;

use ironvnc_core::WriteBuf;

use crate::{Extension, Session, SessionResult};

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
    /// The cursor icon should be updated with the provided image
    PointerIconChanged {
        // TODO(#118): Support for client-side cursor rendering
        /// Span in the server frame where the icon data is to be found
        data_span: Range<usize>,
    },
    /// The pointer has been moved by server
    PointerMoved { x: u16, y: u16 },
    /// Clipboard data was received from the server
    Clipboard {
        // TODO(#98): Basic support for clipboard
        format: (),
        /// Span in the server frame where the clipboard data is to be found
        data_span: Range<usize>,
    },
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
    /// The session is terminated
    Terminate,
}
