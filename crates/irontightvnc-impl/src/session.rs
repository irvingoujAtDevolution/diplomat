use irontightvnc_pdu::{
    FileCreateDirRequest, FileListData, FileListRequest, TightClientMessage, TightFileListFlags, TightServerInit,
    TightServerMessage,
};
use ironvnc_core::{BodyFindLength, Decode, Encode, Error, StaticName, TypeTag, VncStr, WriteBuf, cast_int};
use ironvnc_file_transfer::OffsetDateTime;
use ironvnc_file_transfer::actions::{CreateRemoteDirectoryAction, RequestDirectoryContentAction, RequestDrivesAction};
use ironvnc_session::{
    ContentType, Drive, DriveType, FileTransferEvent, MessageHandler, RemoteObject, RemoteObjectType, Session,
    SessionCtx, SessionEvent, SessionPreset, SessionResult, make_action_handler,
};

#[derive(Debug, Default)]
pub struct TightServerSupportedMessages {
    pub file_list_request: bool,
    pub file_download_request: bool,
    pub file_upload_request: bool,
    pub file_upload_data: bool,
    pub file_download_cancel: bool,
    pub file_upload_failed: bool,
    pub file_create_dir_request: bool,
    pub file_list_data: bool,
    pub file_download_data: bool,
    pub file_upload_cancel: bool,
    pub file_download_failed: bool,
}

impl TightServerSupportedMessages {
    pub fn new() -> Self {
        Self::default()
    }
}

struct RequestDirectoryContent {
    path: String,
}

#[derive(Debug)]
pub struct TightPreset {
    pub supported_messages: TightServerSupportedMessages,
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
        if self.supported_messages.file_list_data {
            session.register_message_handler(FileListDataHandler);
        }

        if self.supported_messages.file_list_request {
            session.register_action_handler(make_action_handler(on_request_directory_content_action));
            session.register_action_handler(make_action_handler(on_request_drives_action));
        }

        // Although TightVNC Server doesn't advertise this message as supported, it has an implementation.
        // Therefore, we decided to register it to utilize this functionality.
        //
        // NOTE: The implementation lacks error handling, so if an error occurred, the server won't notify us.
        session.register_action_handler(make_action_handler(on_create_remote_directory_action));

        Ok(())
    }
}

struct FileListDataHandler;

impl StaticName for FileListDataHandler {
    const NAME: &'static str = "FileListDataHandler";
}

impl MessageHandler for FileListDataHandler {
    fn interest(&self) -> u8 {
        FileListData::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        FileListData::find_body_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], _: &mut WriteBuf) -> SessionResult<()> {
        let message = FileListData::decode(frame)?;
        debug!(?message, "Received");

        if message.flags().contains(TightFileListFlags::ERROR) {
            ctx.event_queue
                .enqueue(SessionEvent::FileTransfer(FileTransferEvent::ReceivedContent(
                    ContentType::ContentRequestError {
                        error: anyhow::Error::msg("an error occurred while examining the requested directory"),
                    },
                )));

            return Ok(());
        }

        match ctx.extensions.remove::<RequestDirectoryContent>() {
            Some(directory_content) => {
                let mut entries = Vec::with_capacity(message.size_data().len());
                for (size_data, filename) in message.size_data().iter().zip(message.filenames()) {
                    let entry_mod_time =
                        OffsetDateTime::from_unix_timestamp(cast_int!(size_data.data, "timestamp")?).ok();

                    let entry = RemoteObject {
                        ty: if size_data.size == u32::MAX {
                            RemoteObjectType::Directory
                        } else {
                            RemoteObjectType::File
                        },
                        creation_time: entry_mod_time,
                        access_time: entry_mod_time,
                        write_time: entry_mod_time,
                        size: cast_int!(size_data.size, "file size")?,
                        name: filename.to_string(),
                    };

                    entries.push(entry);
                }

                ctx.event_queue
                    .enqueue(SessionEvent::FileTransfer(FileTransferEvent::ReceivedContent(
                        ContentType::DirectoryContent {
                            path: directory_content.path,
                            entries,
                        },
                    )));
            }
            None => {
                // Format of drive: "C:<NULL>".
                let mut drives = Vec::with_capacity(message.filenames().len());
                for filename in message.filenames() {
                    drives.push(Drive {
                        letter: char::from(filename[0]),
                        drive_type: DriveType::Fixed,
                    });
                }

                ctx.event_queue
                    .enqueue(SessionEvent::FileTransfer(FileTransferEvent::ReceivedContent(
                        ContentType::DrivesContent(drives),
                    )));
            }
        }

        Ok(())
    }
}

fn on_request_directory_content_action(
    RequestDirectoryContentAction { path }: RequestDirectoryContentAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    ctx.extensions
        .insert(RequestDirectoryContent { path: path.to_string() });

    let flags = TightFileListFlags::empty();

    // TightVNC Server requires a leading slash in the path.
    let mut normalized_path = "/".to_owned();
    normalized_path.push_str(&path.normalize().to_string());

    FileListRequest::new(flags, VncStr::from(normalized_path))?.encode_buf(out)?;

    debug!(?path, "Requested the directory content");

    Ok(())
}

fn on_request_drives_action(_: RequestDrivesAction, out: &mut WriteBuf) -> SessionResult<()> {
    FileListRequest::new(TightFileListFlags::empty(), VncStr::from("/"))?.encode_buf(out)?;

    debug!("Requested drives");

    Ok(())
}

fn on_create_remote_directory_action(
    CreateRemoteDirectoryAction { path }: CreateRemoteDirectoryAction,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    // TightVNC Server requires a leading slash in the path.
    let mut normalized_path = "/".to_owned();
    normalized_path.push_str(&path.normalize().to_string());

    FileCreateDirRequest::new(VncStr::from(normalized_path.to_string()))?.encode_buf(out)?;

    debug!(?path, "Requested to create a directory");

    Ok(())
}
