use irontightvnc_pdu::{FileListRequest, TightClientMessage, TightFileListFlags, TightServerInit, TightServerMessage};
use ironvnc_core::{Encode, VncStr, WriteBuf};
use ironvnc_file_transfer::WinPathBuf;
use ironvnc_file_transfer::actions::RequestDirectoryContentAction;
use ironvnc_session::{Session, SessionPreset, SessionResult, make_action_handler};

#[derive(Debug, Default)]
pub struct TightServerSupportedMessages {
    file_list_request: bool,
    file_download_request: bool,
    file_upload_request: bool,
    file_upload_data: bool,
    file_download_cancel: bool,
    file_upload_failed: bool,
    file_create_dir_request: bool,
    file_list_data: bool,
    file_download_data: bool,
    file_upload_cancel: bool,
    file_download_failed: bool,
}

impl TightServerSupportedMessages {
    pub fn new() -> Self {
        Self::default()
    }
}

#[derive(Debug)]
pub struct TightPreset {
    supported_messages: TightServerSupportedMessages,
}

impl TightPreset {
    pub fn new(server_init: TightServerInit) -> Self {
        let mut supported_messages = TightServerSupportedMessages::new();

        for message in server_init.client_messages {
            match message {
                TightClientMessage::FILE_LIST_REQUEST => supported_messages.file_list_request = true,
                TightClientMessage::FILE_DOWNLOAD_REQUEST => supported_messages.file_download_request = true,
                TightClientMessage::FILE_UPLOAD_REQUEST => supported_messages.file_upload_request = true,
                TightClientMessage::FILE_UPLOAD_DATA => supported_messages.file_upload_data = true,
                TightClientMessage::FILE_DOWNLOAD_CANCEL => supported_messages.file_download_cancel = true,
                TightClientMessage::FILE_UPLOAD_FAILED => supported_messages.file_upload_failed = true,
                TightClientMessage::FILE_CREATE_DIRECTORY_REQUEST => supported_messages.file_create_dir_request = true,
                _ => (),
            }
        }

        for message in server_init.server_messages {
            match message {
                TightServerMessage::FILE_LIST_DATA => supported_messages.file_list_data = true,
                TightServerMessage::FILE_DOWNLOAD_DATA => supported_messages.file_download_data = true,
                TightServerMessage::FILE_UPLOAD_CANCEL => supported_messages.file_upload_cancel = true,
                TightServerMessage::FILE_DOWNLOAD_FAILED => supported_messages.file_download_failed = true,
                _ => (),
            }
        }

        Self { supported_messages }
    }
}

impl SessionPreset for TightPreset {
    fn apply(&mut self, session: &mut Session) -> SessionResult<()> {
        if self.supported_messages.file_list_request {
            session.register_action_handler(make_action_handler(on_request_directory_content_action));
        }

        Ok(())
    }
}

fn on_request_directory_content_action(
    RequestDirectoryContentAction { path }: RequestDirectoryContentAction,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let flags = TightFileListFlags::empty();

    // TightVNC Server requires a slash at the start of path.
    let mut normalized_path = WinPathBuf::from("\\");
    normalized_path.push(path.normalize());

    FileListRequest::new(flags, VncStr::from(normalized_path.to_string()))?.encode_buf(out)?;

    Ok(())
}
