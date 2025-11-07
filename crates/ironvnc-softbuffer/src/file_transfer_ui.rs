use std::path::PathBuf;

use anyhow::Context as _;
use time::OffsetDateTime;
use winit::event_loop::ActiveEventLoop;

use crate::window::{ChildWindow, Window, spawn_child_window};

const FILE_TRANSFER_UI_WINDOW_WIDTH: u16 = 800;
const FILE_TRANSFER_UI_WINDOW_HEIGHT: u16 = 600;

pub trait FileTransferWindow: ChildWindow {
    fn content_update(&mut self, content: FileTransferWindowContent) -> anyhow::Result<()>;
    fn upload_file(&mut self, path: PathBuf) -> anyhow::Result<()>;
    fn is_file_transfer_ongoing(&self) -> bool;
    fn update_ui_settings(&mut self, settings: FileTransferUiSettings) -> anyhow::Result<()>;
}

pub trait FileTransferUiFactory {
    fn create(
        &self,
        window: Window,
        ui_settings: FileTransferUiSettings,
    ) -> anyhow::Result<Box<dyn FileTransferWindow>>;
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
    pub size: Option<u64>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RemoteItemType {
    Directory,
    File,
}

#[derive(Debug, PartialEq)]
pub enum FileTransferRemoteEvent {
    ContentUpdate(FileTransferContent),
    UploadFile(PathBuf),
}

#[derive(Debug, PartialEq)]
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

#[derive(Debug, PartialEq)]
pub enum FileTransferStatus {
    InProgress(f32),
    Idle,
}

#[derive(Debug, Default, Copy, Clone, PartialEq)]
pub struct FileTransferUiSettings {
    pub download_file: bool,
    pub upload_file: bool,
    pub download_directory: bool,
    pub cancel_transfer: bool,
    pub create_remote_directory: bool,
    pub delete_remote_directory: bool,
    pub rename_remote_directory: bool,
    pub compression: bool,
    pub last_modified_time: bool,
}

impl FileTransferUiSettings {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn all() -> Self {
        Self {
            download_file: true,
            upload_file: true,
            download_directory: true,
            cancel_transfer: true,
            create_remote_directory: true,
            delete_remote_directory: true,
            rename_remote_directory: true,
            compression: true,
            last_modified_time: true,
        }
    }

    #[must_use]
    pub fn with_download_file(mut self, download_file: bool) -> Self {
        self.download_file = download_file;
        self
    }

    #[must_use]
    pub fn with_upload_file(mut self, upload_file: bool) -> Self {
        self.upload_file = upload_file;
        self
    }

    #[must_use]
    pub fn with_download_directory(mut self, download_directory: bool) -> Self {
        self.download_directory = download_directory;
        self
    }

    #[must_use]
    pub fn with_cancel_transfer(mut self, cancel_transfer: bool) -> Self {
        self.cancel_transfer = cancel_transfer;
        self
    }

    #[must_use]
    pub fn with_create_remote_directory(mut self, create_remote_directory: bool) -> Self {
        self.create_remote_directory = create_remote_directory;
        self
    }

    #[must_use]
    pub fn with_delete_remote_directory(mut self, delete_remote_directory: bool) -> Self {
        self.delete_remote_directory = delete_remote_directory;
        self
    }

    #[must_use]
    pub fn with_rename_remote_directory(mut self, rename_remote_directory: bool) -> Self {
        self.rename_remote_directory = rename_remote_directory;
        self
    }

    #[must_use]
    pub fn with_compression(mut self, compression: bool) -> Self {
        self.compression = compression;
        self
    }

    #[must_use]
    pub fn with_last_modified_time(mut self, last_modified_time: bool) -> Self {
        self.last_modified_time = last_modified_time;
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
                .create(file_transfer_ui_window, self.settings)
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
