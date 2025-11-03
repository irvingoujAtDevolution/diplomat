use core::sync::atomic::{AtomicBool, Ordering};
use std::path::PathBuf;

use ironvnc_clipboard::CliprdrProxyTx;
use ironvnc_clipboard_types::Clipboard;
use ironvnc_graphics::ImgRegion;
use smallvec::SmallVec;
use winit::event_loop::EventLoopProxy;

use crate::{FileTransferContent, FileTransferRemoteEvent, FileTransferStatus, FileTransferUiSettings};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrontendStatus {
    Running,
    Closed,
}

impl FrontendStatus {
    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running)
    }

    pub fn is_closed(&self) -> bool {
        matches!(self, Self::Closed)
    }
}

impl core::fmt::Display for FrontendStatus {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Running => write!(f, "the frontend is running"),
            Self::Closed => write!(f, "the frontend event loop is closed"),
        }
    }
}

impl<T> From<winit::event_loop::EventLoopClosed<T>> for FrontendStatus {
    fn from(_: winit::event_loop::EventLoopClosed<T>) -> Self {
        Self::Closed
    }
}

pub(crate) enum RemoteEvent {
    Connected {
        framebuffer_width: u16,
        framebuffer_height: u16,
    },
    FramebufferUpdate(SmallVec<[ImgRegion; 3]>),
    ConnectionFailure(anyhow::Error),
    PointerDefault,
    PointerHidden,
    PointerPosition {
        x: f64,
        y: f64,
    },
    ResolutionChange {
        width: usize,
        height: usize,
    },
    WindowResizable(bool),
    Chat(ChatRemoteEvent),
    SelectDisplay(SelectRemoteDisplayEvent),
    FileTransfer(FileTransferRemoteEvent),
    UpdateSettings(UpdateSettingsEvent),
    Terminated(anyhow::Result<()>),
}

pub struct FrontendHandle {
    proxy: EventLoopProxy<RemoteEvent>,
    cliprdr_proxy_tx: Option<CliprdrProxyTx>,
    // Memory ordering doesn’t matter much for this value se we’ll use `Ordering::Relaxed`.
    // Rationale is that we just want to _eventually_ know that the event loop is closed.
    is_closed: AtomicBool,
}

impl FrontendHandle {
    pub(crate) fn new(proxy: EventLoopProxy<RemoteEvent>, cliprdr_proxy_tx: Option<CliprdrProxyTx>) -> Self {
        Self {
            proxy,
            is_closed: AtomicBool::new(false),
            cliprdr_proxy_tx,
        }
    }

    #[inline]
    pub fn is_closed(&self) -> bool {
        self.is_closed.load(Ordering::Relaxed)
    }

    pub fn emit_connected(&self, framebuffer_width: u16, framebuffer_height: u16) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::Connected {
            framebuffer_width,
            framebuffer_height,
        })
    }

    pub fn emit_single_image_region_update(&self, image_region: ImgRegion) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::FramebufferUpdate(smallvec::smallvec![image_region]))
    }

    pub fn emit_framebuffer_update(&self, image_regions: SmallVec<[ImgRegion; 3]>) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::FramebufferUpdate(image_regions))
    }

    pub fn emit_connection_failure(&self, error: anyhow::Error) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::ConnectionFailure(error))
    }

    pub fn emit_pointer_default(&self) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::PointerDefault)
    }

    pub fn emit_pointer_hidden(&self) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::PointerHidden)
    }

    pub fn emit_pointer_position(&self, x: f64, y: f64) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::PointerPosition { x, y })
    }

    pub fn emit_clipboard_update(&self, clipboard: Clipboard) -> FrontendStatus {
        // IMPORTANT: We don’t want to block the event loop here, because cliprdr by itself
        // may block the main thread (e.g. on Windows platform) while waiting for clipboard data.
        // Therefore we send the message here directly to the cliprdr proxy which is potentially
        // running in the separate thread/async task on a separate thread.
        if let Some(proxy) = &self.cliprdr_proxy_tx {
            proxy.send_vnc_message(clipboard);
        }

        FrontendStatus::Running
    }

    pub fn emit_window_resizable(&self, resizable: bool) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::WindowResizable(resizable))
    }

    pub fn emit_resolution_change(&self, width: usize, height: usize) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::ResolutionChange { width, height })
    }

    pub fn emit_terminated(&self, result: anyhow::Result<()>) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::Terminated(result))
    }

    pub fn emit_chat_open(&self) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::Chat(ChatRemoteEvent::Open))
    }

    pub fn emit_chat_finish(&self) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::Chat(ChatRemoteEvent::Finish))
    }

    pub fn emit_chat_message(&self, message: String) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::Chat(ChatRemoteEvent::Message(message)))
    }

    pub fn emit_select_display(&self, available_displays: Vec<(u32, RemoteDisplay)>) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::SelectDisplay(SelectRemoteDisplayEvent::Open(
            available_displays,
        )))
    }

    pub fn emit_display_select_finish(&self) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::SelectDisplay(SelectRemoteDisplayEvent::Close))
    }

    pub fn emit_file_transfer_ui_content_update(&self, content: FileTransferContent) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::FileTransfer(FileTransferRemoteEvent::ContentUpdate(
            content,
        )))
    }

    pub fn emit_file_transfer_status(&self, status: FileTransferStatus) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::FileTransfer(FileTransferRemoteEvent::ContentUpdate(
            FileTransferContent::FileTransferStatus(status),
        )))
    }

    pub fn emit_file_transfer_upload_file(&self, path: PathBuf) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::FileTransfer(FileTransferRemoteEvent::UploadFile(path)))
    }

    pub fn emit_file_transfer_update_ui_settings(&self, settings: FileTransferUiSettings) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::UpdateSettings(UpdateSettingsEvent::FileTransferUi(
            settings,
        )))
    }

    fn send_event_impl(&self, event: RemoteEvent) -> FrontendStatus {
        match self.proxy.send_event(event) {
            Ok(()) => FrontendStatus::Running,
            Err(_) => {
                self.is_closed.store(true, Ordering::Relaxed);
                FrontendStatus::Closed
            }
        }
    }
}

#[derive(PartialEq)]
pub enum ChatRemoteEvent {
    Open,
    Finish,
    Message(String),
}

#[derive(PartialEq)]
pub enum SelectRemoteDisplayEvent {
    Open(Vec<(u32, RemoteDisplay)>),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemoteDisplay {
    pub width: usize,
    pub height: usize,
    pub scale_factor: f64,
}

pub enum UpdateSettingsEvent {
    FileTransferUi(FileTransferUiSettings),
}
