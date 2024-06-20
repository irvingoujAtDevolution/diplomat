use alloc::boxed::Box;
use alloc::collections::VecDeque;
use core::fmt::{Debug, Formatter};

use ironvnc_core::{Map, WriteBuf};
use ironvnc_rfc6143_pdu::clipboard::OwnedVncClipboard;

use crate::{DisplayCtx, Extension, FileTransferKind, Session, SessionResult};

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
    FramebufferResized {
        width: usize,
        height: usize,
    },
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
    PointerMoved {
        x: u16,
        y: u16,
    },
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
    AvailableDisplays(Map<u32, DisplayCtx>),
    /// Chat event happened.
    Chat(ChatEvent),
    /// The session is terminated
    Terminate,
}

impl Debug for SessionEvent {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        match &self {
            SessionEvent::FramebufferSetResizing { enabled } => {
                write!(f, "FramebufferSetResizing {{ enabled: {enabled} }}")
            }
            SessionEvent::FramebufferResized { width, height } => {
                write!(f, "FramebufferResized {{ width: {width}, height: {height} }}")
            }
            SessionEvent::FramebufferUpdated {
                top,
                left,
                width,
                height,
            } => {
                write!(
                    f,
                    "FramebufferUpdated {{ top: {top}, left: {left}, width: {width}, height: {height} }}",
                )
            }
            SessionEvent::PointerIconRestored => {
                write!(f, "PointerIconRestored")
            }
            SessionEvent::PointerHidden => {
                write!(f, "PointerHidden")
            }
            SessionEvent::PointerIconChanged => {
                write!(f, "PointerIconChanged")
            }
            SessionEvent::PointerMoved { x, y } => {
                write!(f, "PointerMoved {{ x: {x}, y: {y} }}")
            }
            SessionEvent::Clipboard(clipboard) => {
                write!(f, "Clipboard({clipboard:?})")
            }
            SessionEvent::Callback(_) => {
                write!(f, "Callback")
            }
            SessionEvent::Custom(_) => {
                write!(f, "Custom")
            }
            SessionEvent::FileTransfer(file_transfer) => {
                write!(f, "FileTransfer({file_transfer:?})")
            }
            SessionEvent::Chat(chat) => {
                write!(f, "Chat({chat:?})")
            }
            SessionEvent::AvailableDisplays(displays_event) => {
                write!(f, "AvailableDisplays({displays_event:?})")
            }
            SessionEvent::Terminate => {
                write!(f, "Terminate")
            }
        }
    }
}

impl PartialEq for SessionEvent {
    fn eq(&self, other: &Self) -> bool {
        match (&self, other) {
            (
                SessionEvent::FramebufferSetResizing { enabled: lhs },
                SessionEvent::FramebufferSetResizing { enabled: rhs },
            ) => lhs == rhs,
            (SessionEvent::FramebufferSetResizing { .. }, _) => false,
            (
                SessionEvent::FramebufferResized {
                    width: lhs_width,
                    height: lhs_height,
                },
                SessionEvent::FramebufferResized {
                    width: rhs_width,
                    height: rhs_height,
                },
            ) => (lhs_width == rhs_width) && (lhs_height == rhs_height),
            (SessionEvent::FramebufferResized { .. }, _) => false,
            (
                SessionEvent::FramebufferUpdated {
                    top: lhs_top,
                    left: lhs_left,
                    width: lhs_width,
                    height: lhs_height,
                },
                SessionEvent::FramebufferUpdated {
                    top: rhs_top,
                    left: rhs_left,
                    width: rhs_width,
                    height: rhs_height,
                },
            ) => {
                (lhs_top == rhs_top) && (lhs_left == rhs_left) && (lhs_width == rhs_width) && (lhs_height == rhs_height)
            }
            (SessionEvent::FramebufferUpdated { .. }, _) => false,
            (SessionEvent::PointerIconRestored, SessionEvent::PointerIconRestored) => true,
            (SessionEvent::PointerIconRestored, _) => false,
            (SessionEvent::PointerHidden, SessionEvent::PointerHidden) => true,
            (SessionEvent::PointerHidden, _) => false,
            (SessionEvent::PointerIconChanged, SessionEvent::PointerIconChanged) => true,
            (SessionEvent::PointerIconChanged, _) => false,
            (SessionEvent::PointerMoved { x: lhs_x, y: lhs_y }, SessionEvent::PointerMoved { x: rhs_x, y: rhs_y }) => {
                lhs_x == rhs_x && lhs_y == rhs_y
            }
            (SessionEvent::PointerMoved { .. }, _) => false,
            (SessionEvent::Clipboard(lhs), SessionEvent::Clipboard(rhs)) => lhs == rhs,
            (SessionEvent::Clipboard(_), _) => false,
            (SessionEvent::Callback(_), _) => false,
            (SessionEvent::Custom(_), _) => false,
            (SessionEvent::FileTransfer(lhs), SessionEvent::FileTransfer(rhs)) => lhs == rhs,
            (SessionEvent::FileTransfer(_), _) => false,
            (SessionEvent::Chat(lhs), SessionEvent::Chat(rhs)) => lhs == rhs,
            (SessionEvent::Chat(_), _) => false,
            (SessionEvent::AvailableDisplays(lhs), SessionEvent::AvailableDisplays(rhs)) => lhs == rhs,
            (SessionEvent::AvailableDisplays(_), _) => false,
            (SessionEvent::Terminate, SessionEvent::Terminate) => true,
            (SessionEvent::Terminate, _) => false,
        }
    }
}

/// File transfer specific events.
pub enum FileTransferEvent {
    /// File transfer session opened.
    SessionOpened,
    /// File transfer is not available.
    NotAvailable,
    /// File transfer session closed.
    SessionEnded,
    /// File transfer started.
    FileTransferStarted {
        file_name: alloc::string::String,
        size: usize,
        kind: FileTransferKind,
    },
    /// Received or sent a file chunk.
    TransferredChunk { size: usize },
    /// File transfer finished.
    FileTransferFinished,
    /// File transferred finished with an error.
    FileTransferFailed { error: anyhow::Error },
}

impl Debug for FileTransferEvent {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        match &self {
            FileTransferEvent::SessionOpened => {
                write!(f, "SessionOpened")
            }
            FileTransferEvent::NotAvailable => {
                write!(f, "NotAvailable")
            }
            FileTransferEvent::SessionEnded => {
                write!(f, "SessionClosed")
            }
            FileTransferEvent::FileTransferStarted { file_name, size, kind } => {
                write!(
                    f,
                    "FileTransferStarted {{ file_name: {file_name}, size: {size}, kind: {kind:?} }}",
                )
            }
            FileTransferEvent::TransferredChunk { size } => {
                write!(f, "TransferredChunk {{ size: {size} }} ")
            }
            FileTransferEvent::FileTransferFinished => {
                write!(f, "FileTransferFinished")
            }
            FileTransferEvent::FileTransferFailed { error } => {
                write!(f, "FileTransferFailed {{ error: {error:?} }}")
            }
        }
    }
}

impl PartialEq for FileTransferEvent {
    fn eq(&self, other: &Self) -> bool {
        // Rust yells a warning that it's unused import, but if remove it, the code won't compile.
        #[allow(unused_imports)]
        use alloc::string::ToString;

        match (&self, other) {
            (FileTransferEvent::SessionOpened, FileTransferEvent::SessionOpened) => true,
            (FileTransferEvent::SessionOpened, _) => false,
            (FileTransferEvent::NotAvailable, FileTransferEvent::NotAvailable) => true,
            (FileTransferEvent::NotAvailable, _) => true,
            (FileTransferEvent::SessionEnded, FileTransferEvent::SessionEnded) => true,
            (FileTransferEvent::SessionEnded, _) => true,
            (
                FileTransferEvent::FileTransferStarted {
                    file_name: lhs_filename,
                    size: lhs_size,
                    kind: lhs_kind,
                },
                FileTransferEvent::FileTransferStarted {
                    file_name: rhs_filename,
                    size: rhs_size,
                    kind: rhs_kind,
                },
            ) => lhs_filename == rhs_filename && lhs_size == rhs_size && lhs_kind == rhs_kind,
            (FileTransferEvent::FileTransferStarted { .. }, _) => false,
            (
                FileTransferEvent::TransferredChunk { size: lhs_size },
                FileTransferEvent::TransferredChunk { size: rhs_size },
            ) => lhs_size == rhs_size,
            (FileTransferEvent::TransferredChunk { .. }, _) => false,
            (FileTransferEvent::FileTransferFinished, FileTransferEvent::FileTransferFinished) => true,
            (FileTransferEvent::FileTransferFinished, _) => false,
            (
                FileTransferEvent::FileTransferFailed { error: lhs_error },
                FileTransferEvent::FileTransferFailed { error: rhs_error },
            ) => lhs_error.to_string() == rhs_error.to_string(),
            (FileTransferEvent::FileTransferFailed { .. }, _) => false,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum ChatEvent {
    /// Server requested a chat open.
    Open,
    /// Server sent a chat message.
    Message(alloc::string::String),
    /// Server finished chat.
    Finish,
}

#[derive(Default)]
pub struct FramebufferOpQueue {
    pub(crate) inner: VecDeque<FramebufferOp>,
}

impl FramebufferOpQueue {
    /// Returns the number of enqueued events
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns `true` if the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Enqueues a new framebuffer operation
    pub fn enqueue(&mut self, op: FramebufferOp) {
        self.inner.push_back(op);
    }
}

/// Framebuffer operation to execute when receiving a framebuffer update
pub enum FramebufferOp {
    /// Do nothing
    Nop,
    /// Clears the buffer, resizes it to new size with a new background color
    ResizeFramebuffer {
        width: usize,
        height: usize,
        background_color: ironvnc_graphics::RGB8,
    },
    /// Arbitrary operation to execute
    Callback(SessionCallback),
}
