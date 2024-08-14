use std::path::PathBuf;

use anyhow::Context;
use ironvnc_iced::{
    Color, FileTransferState, FileTransferUI, FileTransferUIContent, FileTransferUIMessage, IcedWindow, Theme,
};
use ironvnc_softbuffer::{
    ChildWindow, FileTransferStatus, FileTransferUIFactory, FileTransferWindow, FileTransferWindowContent, Window,
    WindowEvent, WindowId,
};

use crate::vnc_ui_event_handler::VncUiEventHandler;

pub struct NativeFileTransferWindow {
    file_transfer_ui: IcedWindow<FileTransferUI<VncUiEventHandler>>,
}

impl FileTransferWindow for NativeFileTransferWindow {
    fn content_update(&mut self, content: FileTransferWindowContent) -> anyhow::Result<()> {
        match content {
            FileTransferWindowContent::Files {
                directory_path,
                entries,
            } => self
                .file_transfer_ui
                .queue_message(FileTransferUIMessage::UpdateContent(FileTransferUIContent::Files {
                    directory_path,
                    entries,
                })),
            FileTransferWindowContent::Drives { entries } => {
                self.file_transfer_ui
                    .queue_message(FileTransferUIMessage::UpdateContent(FileTransferUIContent::Drives {
                        entries,
                    }))
            }
            FileTransferWindowContent::FileTransferStatus(status) => match status {
                FileTransferStatus::Started => self
                    .file_transfer_ui
                    .queue_message(FileTransferUIMessage::FileTransferStateChanged(FileTransferState::Idle)),
                FileTransferStatus::InProgress(progress) => {
                    self.file_transfer_ui
                        .queue_message(FileTransferUIMessage::FileTransferStateChanged(
                            FileTransferState::Ongoing { progress },
                        ))
                }
                FileTransferStatus::Finished => self
                    .file_transfer_ui
                    .queue_message(FileTransferUIMessage::FileTransferStateChanged(FileTransferState::Idle)),
            },
        }

        Ok(())
    }

    fn upload_file(&mut self, path: PathBuf) -> anyhow::Result<()> {
        self.file_transfer_ui.queue_message(FileTransferUIMessage::ItemDropped(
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
                self.file_transfer_ui.queue_message(FileTransferUIMessage::ItemDropped(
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

pub struct NativeFileTransferUIFactory {
    vnc_ui_event_handler: VncUiEventHandler,
}

impl NativeFileTransferUIFactory {
    pub fn new(vnc_ui_event_handler: VncUiEventHandler) -> Self {
        Self { vnc_ui_event_handler }
    }
}

impl FileTransferUIFactory for NativeFileTransferUIFactory {
    fn create(&self, window: Window) -> anyhow::Result<Box<dyn FileTransferWindow>> {
        let iced_window = IcedWindow::new(
            FileTransferUI::new(self.vnc_ui_event_handler.clone()),
            Theme::Dracula,
            window,
            Color::from_rgb8(43, 42, 51),
        )?;
        Ok(Box::new(NativeFileTransferWindow {
            file_transfer_ui: iced_window,
        }))
    }
}
