use std::path::PathBuf;
use std::time::SystemTime;

use anyhow::Context;
use winit::event_loop::ActiveEventLoop;

use crate::window::{spawn_child_window, ChildWindow, Window};

const FILE_TRANSFER_UI_WINDOW_WIDTH: u16 = 800;
const FILE_TRANSFER_UI_WINDOW_HEIGHT: u16 = 600;

pub trait FileTransferWindow: ChildWindow {
    fn content_update(&mut self, content: FileTransferWindowContent) -> anyhow::Result<()>;
    fn upload_file(&mut self, path: PathBuf) -> anyhow::Result<()>;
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
    pub creation_time: SystemTime,
    pub access_time: SystemTime,
    pub write_time: SystemTime,
    pub size: u64,
    pub name: String,
}

impl RemoteItem {
    const SIZE_UNITS: [&'static str; 3] = ["KB", "MB", "GB"];

    pub fn format_file_size(&self) -> String {
        if self.ty != RemoteItemType::File {
            return String::default();
        }

        let mut size = (self.size + 1023) / 1024;
        let mut unit = Self::SIZE_UNITS[0];

        for i in 1..Self::SIZE_UNITS.len() {
            if size < 1024 {
                break;
            }
            size = (size + 1023) / 1024;
            unit = Self::SIZE_UNITS[i];
        }

        format!("{} {}", size, unit)
    }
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
    Started,
    InProgress(f32),
    Finished,
}

pub(crate) fn spawn_file_transfer_ui_window(
    parent: &Window,
    event_loop: &ActiveEventLoop,
    file_transfer_ui_factory: &dyn FileTransferUiFactory,
) -> anyhow::Result<Box<dyn FileTransferWindow>> {
    let file_transfer_ui_window = spawn_child_window(
        parent,
        FILE_TRANSFER_UI_WINDOW_WIDTH,
        FILE_TRANSFER_UI_WINDOW_HEIGHT,
        event_loop,
        "IronVNC File Transfer UI",
    )
    .context("failed to spawn a file transfer UI window")?;

    file_transfer_ui_factory
        .create(file_transfer_ui_window)
        .context("failed to create a file transfer UI window")
}

pub(crate) fn handle_file_transfer_ui_event(
    mut file_transfer_ui: &mut Option<Box<dyn FileTransferWindow>>,
    event: FileTransferRemoteEvent,
) -> anyhow::Result<()> {
    if let Some(file_transfer_ui) = &mut file_transfer_ui {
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
