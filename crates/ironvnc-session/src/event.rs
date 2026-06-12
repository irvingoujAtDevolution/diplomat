use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::collections::vec_deque::IntoIter;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::{Debug, Formatter};

use ironvnc_clipboard_types::Clipboard;
use ironvnc_core::WriteBuf;
use time::OffsetDateTime;

use crate::{Extension, FileTransferKind, Session, SessionResult};

type SessionCallbackType = Box<dyn FnOnce(&mut Session, &mut WriteBuf) -> SessionResult<()>>;
pub struct SessionCallback(SessionCallbackType);

impl SessionCallback {
    pub fn new<F>(callback: F) -> Self
    where
        F: FnOnce(&mut Session, &mut WriteBuf) -> SessionResult<()> + 'static,
    {
        Self(Box::new(callback))
    }
    pub fn call(self, session: &mut Session, out: &mut WriteBuf) -> SessionResult<()> {
        self.0(session, out)
    }
}

impl Debug for SessionCallback {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "SessionCallback")
    }
}

#[cfg(any(test, feature = "test-utils"))]
impl PartialEq for SessionCallback {
    #[expect(
        clippy::panic,
        reason = "intentional: this impl exists only to satisfy trait bounds in tests"
    )]
    fn eq(&self, _: &Self) -> bool {
        panic!(
            "We can't compare two SessionCallback.\
            PartialEq is only implemented this way to be able compare two SessionEvent \
             which are known to not contain SessionCallback (e.g in unit tests). \
             This is not supposed to be used in production"
        )
    }
}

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

impl Extend<SessionEvent> for EventQueue {
    fn extend<T: IntoIterator<Item = SessionEvent>>(&mut self, iter: T) {
        self.inner.extend(iter);
    }
}

impl IntoIterator for EventQueue {
    type Item = SessionEvent;
    type IntoIter = IntoIter<Self::Item>;

    fn into_iter(self) -> Self::IntoIter {
        self.inner.into_iter()
    }
}

/// Event fired by driving a [`Session`]
///
/// This typically indicates that something received from the server should be handled by a higher layer of the
/// application (e.g.: drawing the framebuffer, hiding the cursor, etc).
#[derive(Debug)]
#[cfg_attr(any(test, feature = "test-utils"), derive(PartialEq))]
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
    Clipboard(Clipboard),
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
    NewDisplaysAvailable,
    /// Chat event happened.
    Chat(ChatEvent),
    /// The session is terminated
    Terminate,
}

#[derive(Debug, PartialEq)]
pub enum FileTransferCommand {
    CreateDirectory,
    DeleteFile,
    RenameFile { new_path: String },
}

#[derive(Debug, PartialEq)]
pub enum FileTransferCommandStatus {
    Failed,
    Succeed,
}

/// File transfer specific events.
#[derive(Debug)]
pub enum FileTransferEvent {
    /// File transfer session opened.
    SessionOpened,
    /// File transfer is not available.
    NotAvailable,
    /// File transfer session closed.
    SessionEnded,
    /// File transfer started.
    FileTransferStarted {
        file_name: String,
        size: usize,
        kind: FileTransferKind,
    },
    /// Received or sent a file chunk.
    TransferredChunk { size: usize },
    /// Received or sent a delta file transfer size.
    /// Peer acknowledged that the `size` of bytes are already downloaded, thus the sender should skip them.
    DeltaTransfer { size: usize },
    /// File transfer finished.
    FileTransferFinished,
    /// File transferred finished with an error.
    FileTransferFailed { error: anyhow::Error },
    /// Response of a content request to a server.
    ReceivedContent(ContentType),
    /// Response to a file transfer command.
    CommandResponse {
        command: FileTransferCommand,
        item: String,
        status: FileTransferCommandStatus,
    },
}

impl PartialEq for FileTransferEvent {
    fn eq(&self, other: &Self) -> bool {
        use alloc::string::ToString as _;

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
            (
                FileTransferEvent::DeltaTransfer { size: lhs_size },
                FileTransferEvent::DeltaTransfer { size: rhs_size },
            ) => lhs_size == rhs_size,
            (FileTransferEvent::DeltaTransfer { .. }, _) => false,
            (FileTransferEvent::FileTransferFinished, FileTransferEvent::FileTransferFinished) => true,
            (FileTransferEvent::FileTransferFinished, _) => false,
            (
                FileTransferEvent::FileTransferFailed { error: lhs_error },
                FileTransferEvent::FileTransferFailed { error: rhs_error },
            ) => lhs_error.to_string() == rhs_error.to_string(),
            (FileTransferEvent::FileTransferFailed { .. }, _) => false,
            (FileTransferEvent::ReceivedContent(lhs), FileTransferEvent::ReceivedContent(rhs)) => lhs == rhs,
            (FileTransferEvent::ReceivedContent(_), _) => false,
            (
                FileTransferEvent::CommandResponse {
                    command: lhs_command,
                    item: lhs_item,
                    status: lhs_status,
                },
                FileTransferEvent::CommandResponse {
                    command: rhs_command,
                    item: rhs_item,
                    status: rhs_status,
                },
            ) => lhs_status == rhs_status && lhs_command == rhs_command && lhs_item == rhs_item,
            (FileTransferEvent::CommandResponse { .. }, _) => false,
        }
    }
}

/// Content of a server response.
#[derive(Debug)]
pub enum ContentType {
    /// Content of a requested directory.
    DirectoryContent {
        /// Path to the directory
        path: String,
        /// Entries of the directory
        entries: Vec<RemoteObject>,
    },
    /// List of drives.
    DrivesContent(Vec<Drive>),
    /// Server responded with an error.
    ContentRequestError {
        /// Context of an error.
        error: anyhow::Error,
    },
}

impl PartialEq for ContentType {
    fn eq(&self, other: &Self) -> bool {
        use alloc::string::ToString as _;

        match (&self, other) {
            (ContentType::DrivesContent(lhs), ContentType::DrivesContent(rhs)) => lhs == rhs,
            (ContentType::DrivesContent(_), _) => false,
            (
                ContentType::DirectoryContent {
                    path: path_lhs,
                    entries: entries_lhs,
                },
                ContentType::DirectoryContent {
                    path: path_rhs,
                    entries: entries_rhs,
                },
            ) => path_lhs == path_rhs && entries_lhs == entries_rhs,
            (ContentType::DirectoryContent { .. }, _) => false,
            (
                ContentType::ContentRequestError { error: context_lhs },
                ContentType::ContentRequestError { error: context_rhs },
            ) => context_lhs.to_string() == context_rhs.to_string(),
            (ContentType::ContentRequestError { .. }, _) => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemoteObject {
    pub ty: RemoteObjectType,
    pub creation_time: Option<OffsetDateTime>,
    pub access_time: Option<OffsetDateTime>,
    pub write_time: Option<OffsetDateTime>,
    pub size: Option<u64>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RemoteObjectType {
    Directory,
    File,
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DriveType {
    Fixed,
    Removable,
    CdRom,
    Remote,
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Drive {
    pub letter: char,
    pub drive_type: DriveType,
}

#[derive(Debug, PartialEq)]
pub enum ChatEvent {
    /// Server requested a chat open.
    Open,
    /// Server sent a chat message.
    Message(String),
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
