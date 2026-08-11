use std::path::PathBuf;

use ironvnc_clipboard_types::Clipboard;
use ironvnc_input::TouchPhase;
pub use ironvnc_input::{Keysym, MouseButton};

#[derive(Debug)]
pub enum InputEvent {
    Key {
        is_down: bool,
        key: Keysym,
    },
    PointerMoved {
        x: u16,
        y: u16,
    },
    MouseWheelLine {
        delta_line_x: f32,
        delta_line_y: f32,
    },
    MouseWheelPixel {
        delta_pixel_x: f32,
        delta_pixel_y: f32,
        state: TouchPhase,
    },
    MouseButton {
        is_down: bool,
        button: MouseButton,
    },
}

#[derive(Debug)]
pub enum UiEvent {
    WindowResize { width: u16, height: u16 },
    WindowClosed,
    RedrawRequested,
    FileDropped(PathBuf),
    Input(InputEvent),
    Clipboard(Clipboard),
    Chat(ChatUiEvent),
    ArdSessionVisibility { show: bool, text: String },
    SetDisplay(u32),
    SelectDisplaysRequested,
    FileTransferUi(FileTransferUiEvent),
}

impl From<InputEvent> for UiEvent {
    fn from(value: InputEvent) -> Self {
        Self::Input(value)
    }
}

impl From<ChatUiEvent> for UiEvent {
    fn from(value: ChatUiEvent) -> Self {
        Self::Chat(value)
    }
}

pub trait UiEventHandler {
    fn on_event(&mut self, event: UiEvent);

    fn is_closed(&self) -> bool;
}

pub struct UiEventCallback {
    inner: Box<dyn UiEventHandler>,
}

impl UiEventCallback {
    pub fn new<T: UiEventHandler + 'static>(handler: T) -> Self {
        let handler: Box<dyn UiEventHandler> = Box::new(handler);
        Self::from(handler)
    }

    pub fn on_event<E: Into<UiEvent>>(&mut self, event: E) {
        self.inner.on_event(event.into());
    }

    pub fn is_closed(&self) -> bool {
        self.inner.is_closed()
    }
}

impl From<Box<dyn UiEventHandler>> for UiEventCallback {
    fn from(value: Box<dyn UiEventHandler>) -> Self {
        Self { inner: value }
    }
}

#[derive(Debug)]
pub enum ChatUiEvent {
    Open,
    Close,
    Message(String),
}

#[derive(Debug)]
pub enum FileTransferUiEvent {
    Open,
    Close,
    ListDrives,
    OpenDrive(char),
    ChangeDirectory {
        parent: String,
        directory_name: String,
    },
    ReloadCurrentDirectory(String),
    UploadItem {
        file_path: String,
        dst_path: String,
        compression: bool,
    },
    DownloadFile {
        parent: String,
        file_name: String,
        file_size: u64,
        compression: bool,
    },
    DownloadDirectory {
        parent: String,
        directory_name: String,
        compression: bool,
    },
    CancelFileTransfer,
    DeleteItem {
        path: String,
        name: String,
    },
    RenameItem {
        path: String,
        name: String,
        new_name: String,
    },
    CreateDirectory {
        parent: String,
        directory_name: String,
    },
}
