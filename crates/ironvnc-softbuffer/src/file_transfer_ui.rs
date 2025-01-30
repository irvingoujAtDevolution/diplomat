use std::path::PathBuf;

use anyhow::Context;
use time::OffsetDateTime;
use winit::event_loop::ActiveEventLoop;

use crate::window::{spawn_child_window, ChildWindow, Window};

const FILE_TRANSFER_UI_WINDOW_WIDTH: u16 = 800;
const FILE_TRANSFER_UI_WINDOW_HEIGHT: u16 = 600;

pub trait FileTransferWindow: ChildWindow {
    fn content_update(&mut self, content: FileTransferWindowContent) -> anyhow::Result<()>;
    fn upload_file(&mut self, path: PathBuf) -> anyhow::Result<()>;
    fn is_file_transfer_ongoing(&self) -> bool;
}

pub trait FileTransferUiFactory {
    fn create(&self, window: Window) -> anyhow::Result<Box<dyn FileTransferWindow>>;
}

pub enum FileTransferWindowContent {
    Files {
        directory_path: String,
        entries: Vec<RemoteItem>,
    },
    Drives {
        entries: Vec<RemoteDrive>,
    },
    FileTransferStatus(FileTransferStatus),
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum RemoteDriveType {
    Fixed,
    Removable,
    CdRom,
    Remote,
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RemoteDrive {
    pub letter: char,
    pub drive_type: RemoteDriveType,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemoteItem {
    pub ty: RemoteItemType,
    pub creation_time: Option<OffsetDateTime>,
    pub access_time: Option<OffsetDateTime>,
    pub write_time: Option<OffsetDateTime>,
    pub size: u64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RemoteItemType {
    Directory,
    File,
}

#[derive(PartialEq)]
pub enum FileTransferRemoteEvent {
    ContentUpdate(FileTransferContent),
    UploadFile(PathBuf),
}

#[derive(PartialEq)]
pub enum FileTransferContent {
    CurrentDirectory {
        directory_path: String,
        entries: Vec<RemoteItem>,
    },
    Drives {
        entries: Vec<RemoteDrive>,
    },
    FileTransferStatus(FileTransferStatus),
}

#[derive(PartialEq)]
pub enum FileTransferStatus {
    InProgress(f32),
    Idle,
}

#[derive(Debug, Default, Copy, Clone, PartialEq)]
pub struct FileTransferUiSettings {
    pub cancel_transfer: bool,
}

impl FileTransferUiSettings {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_cancel_transfer(mut self) -> Self {
        self.cancel_transfer = true;
        self
    }
}

#[derive(Default)]
pub struct FileTransferUi {
    pub window: Option<Box<dyn FileTransferWindow>>,
    pub settings: FileTransferUiSettings,
}

impl FileTransferUi {
    pub(crate) fn spawn_file_transfer_ui_window(
        &mut self,
        parent: &Window,
        event_loop: &ActiveEventLoop,
        file_transfer_ui_factory: &dyn FileTransferUiFactory,
    ) -> anyhow::Result<()> {
        let file_transfer_ui_window = spawn_child_window(
            parent,
            FILE_TRANSFER_UI_WINDOW_WIDTH,
            FILE_TRANSFER_UI_WINDOW_HEIGHT,
            event_loop,
            "IronVNC File Transfer UI",
        )
        .context("failed to spawn a file transfer UI window")?;

        self.window = Some(
            file_transfer_ui_factory
                .create(file_transfer_ui_window)
                .context("failed to create a file transfer UI window")?,
        );

        Ok(())
    }

    pub(crate) fn handle_file_transfer_ui_event(&mut self, event: FileTransferRemoteEvent) -> anyhow::Result<()> {
        if let Some(file_transfer_ui) = &mut self.window {
            match event {
                FileTransferRemoteEvent::ContentUpdate(content) => match content {
                    FileTransferContent::CurrentDirectory {
                        directory_path,
                        entries,
                    } => file_transfer_ui.content_update(FileTransferWindowContent::Files {
                        directory_path,
                        entries,
                    })?,
                    FileTransferContent::Drives { entries } => {
                        file_transfer_ui.content_update(FileTransferWindowContent::Drives { entries })?
                    }
                    FileTransferContent::FileTransferStatus(status) => {
                        file_transfer_ui.content_update(FileTransferWindowContent::FileTransferStatus(status))?
                    }
                },
                FileTransferRemoteEvent::UploadFile(path) => file_transfer_ui.upload_file(path)?,
            }

            file_transfer_ui.poll_events()?
        }
        Ok(())
    }
}
