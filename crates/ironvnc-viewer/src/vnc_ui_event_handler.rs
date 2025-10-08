use ironvnc_clipboard::ClientClipboardMessageSender;
use ironvnc_clipboard_types::Clipboard;
use ironvnc_softbuffer::{ChatUiEvent, FileTransferUiEvent, UiEvent};
use ironvnc_ui::{ClientChatMessageSender, DisplaySelector, FileTransferUiMessageSender};
use tokio::sync::mpsc;
use tracing::error;

#[derive(Clone)]
pub struct VncUiEventHandler {
    pub tx: mpsc::UnboundedSender<UiEvent>,
}

impl ironvnc_softbuffer::UiEventHandler for VncUiEventHandler {
    fn on_event(&mut self, event: UiEvent) {
        let _ = self.tx.send(event);
    }

    fn is_closed(&self) -> bool {
        self.tx.is_closed()
    }
}

impl ClientClipboardMessageSender for VncUiEventHandler {
    fn send_clipboard_message(&self, message: Clipboard) {
        match self.tx.send(UiEvent::Clipboard(message)) {
            Ok(()) => {}
            Err(error) => error!(error = %error, "Error while sending VNC clipboard message to the session"),
        }
    }
}

impl ClientChatMessageSender for VncUiEventHandler {
    fn send_client_message(&mut self, message: String) {
        let _ = self
            .tx
            .send(UiEvent::Chat(ChatUiEvent::Message(message)))
            .inspect_err(|error| error!(error = %error, "Error while sending chat message to the session"));
    }
}

impl DisplaySelector for VncUiEventHandler {
    fn select_display(&mut self, display_id: u32) {
        let _ = self
            .tx
            .send(UiEvent::SetDisplay(display_id))
            .inspect_err(|error| error!(error = %error, "Error while setting the display"));
    }
}

impl FileTransferUiMessageSender for VncUiEventHandler {
    fn open_drive(&self, drive: char) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUi(FileTransferUiEvent::OpenDrive(drive)))
            .inspect_err(|error| error!(error = %error, "Error while sending open drive message to the session"));
    }

    fn change_directory(&self, parent: String, directory_name: String) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUi(FileTransferUiEvent::ChangeDirectory {
                parent,
                directory_name,
            }))
            .inspect_err(|error| error!(error = %error, "Error while sending change directory message to the session"));
    }

    fn reload_current_directory(&self, directory_path: String) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUi(FileTransferUiEvent::ReloadCurrentDirectory(
                directory_path,
            )))
            .inspect_err(
                |error| error!(error = %error, "Error while sending reload current directory message to the session"),
            );
    }

    fn upload_item(&self, file_path: String, dst_path: String, compression: bool) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUi(FileTransferUiEvent::UploadItem {
                file_path,
                dst_path,
                compression,
            }))
            .inspect_err(|error| error!(error = %error, "Error while sending file send message to the session"));
    }

    fn download_file(&self, parent: String, file_name: String, file_size: u64, compression: bool) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUi(FileTransferUiEvent::DownloadFile {
                parent,
                file_name,
                file_size,
                compression,
            }))
            .inspect_err(|error| error!(error = %error, "Error while sending file download message to the session"));
    }

    fn download_directory(&self, parent: String, directory_name: String, compression: bool) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUi(FileTransferUiEvent::DownloadDirectory {
                parent,
                directory_name,
                compression,
            }))
            .inspect_err(
                |error| error!(error = %error, "Error while sending directory download message to the session"),
            );
    }

    fn delete_item(&self, path: String, name: String) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUi(FileTransferUiEvent::DeleteItem { path, name }))
            .inspect_err(|error| error!(error = %error, "Error while sending delete message to the session"));
    }

    fn create_directory(&self, parent: String, directory_name: String) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUi(FileTransferUiEvent::CreateDirectory {
                parent,
                directory_name,
            }))
            .inspect_err(|error| error!(error = %error, "Error while sending directory create message to the session"));
    }

    fn rename_item(&self, path: String, name: String, new_name: String) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUi(FileTransferUiEvent::RenameItem {
                path,
                name,
                new_name,
            }))
            .inspect_err(|error| error!(error = %error, "Error while sending rename message to the session"));
    }

    fn cancel_file_transfer(&self) {
        let _ = self
            .tx
            .send(UiEvent::FileTransferUi(FileTransferUiEvent::CancelFileTransfer))
            .inspect_err(|error| error!(error = %error, "Error while sending cancel message to the session"));
    }
}

impl From<VncUiEventHandler> for ironvnc_softbuffer::UiEventCallback {
    fn from(value: VncUiEventHandler) -> Self {
        Self::new(value)
    }
}
