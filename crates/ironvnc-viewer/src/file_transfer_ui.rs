use std::path::PathBuf;

use anyhow::Context;
use ironvnc_iced::{
    Color, FileTransferState, FileTransferUi, FileTransferUiContent, FileTransferUiMessage, IcedWindow, Theme,
};
use ironvnc_softbuffer::{
    ChildWindow, FileTransferStatus, FileTransferUiFactory, FileTransferWindow, FileTransferWindowContent, Window,
    WindowEvent, WindowId,
};

use crate::vnc_ui_event_handler::VncUiEventHandler;

pub struct NativeFileTransferWindow {
    file_transfer_ui: IcedWindow<FileTransferUi<VncUiEventHandler>>,
}

impl FileTransferWindow for NativeFileTransferWindow {
    fn content_update(&mut self, content: FileTransferWindowContent) -> anyhow::Result<()> {
        match content {
            FileTransferWindowContent::Files {
                directory_path,
                entries,
            } => self
                .file_transfer_ui
                .queue_message(FileTransferUiMessage::UpdateContent(FileTransferUiContent::Files {
                    directory_path,
                    entries,
                })),
            FileTransferWindowContent::Drives { entries } => {
                self.file_transfer_ui
                    .queue_message(FileTransferUiMessage::UpdateContent(FileTransferUiContent::Drives {
                        entries,
                    }))
            }
            FileTransferWindowContent::FileTransferStatus(status) => match status {
                FileTransferStatus::Started => self
                    .file_transfer_ui
                    .queue_message(FileTransferUiMessage::FileTransferStateChanged(FileTransferState::Idle)),
                FileTransferStatus::InProgress(progress) => {
                    self.file_transfer_ui
                        .queue_message(FileTransferUiMessage::FileTransferStateChanged(
                            FileTransferState::Ongoing { progress },
                        ))
                }
                FileTransferStatus::Finished => self
                    .file_transfer_ui
                    .queue_message(FileTransferUiMessage::FileTransferStateChanged(FileTransferState::Idle)),
            },
        }

        Ok(())
    }

    fn upload_file(&mut self, path: PathBuf) -> anyhow::Result<()> {
        self.file_transfer_ui.queue_message(FileTransferUiMessage::ItemDropped(
            path.to_str()
                .with_context(|| format!("{} is not valid UTF-8 string", path.display()))?
                .to_owned(),
        ));

        Ok(())
    }
}

impl ChildWindow for NativeFileTransferWindow {
    fn process_window_event(&mut self, event: WindowEvent) -> anyhow::Result<()> {
        match event {
            WindowEvent::DroppedFile(path) => {
                self.file_transfer_ui.queue_message(FileTransferUiMessage::ItemDropped(
                    path.to_str()
                        .with_context(|| format!("{} is not valid UTF-8 string", path.display()))?
                        .to_owned(),
                ));

                Ok(())
            }
            event => self.file_transfer_ui.process_winit_event(event),
        }
    }

    fn poll_events(&mut self) -> anyhow::Result<()> {
        self.file_transfer_ui.update()
    }

    fn window_id(&self) -> WindowId {
        self.file_transfer_ui.window_id()
    }
}

pub struct NativeFileTransferUiFactory {
    vnc_ui_event_handler: VncUiEventHandler,
}

impl NativeFileTransferUiFactory {
    pub fn new(vnc_ui_event_handler: VncUiEventHandler) -> Self {
        Self { vnc_ui_event_handler }
    }
}

impl FileTransferUiFactory for NativeFileTransferUiFactory {
    fn create(&self, window: Window) -> anyhow::Result<Box<dyn FileTransferWindow>> {
        let iced_window = IcedWindow::new(
            FileTransferUi::new(self.vnc_ui_event_handler.clone()),
            Theme::Dracula,
            window,
            Color::from_rgb8(43, 42, 51),
        )?;
        Ok(Box::new(NativeFileTransferWindow {
            file_transfer_ui: iced_window,
        }))
    }
}
