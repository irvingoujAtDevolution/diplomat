use anyhow::{Context, anyhow, bail};
use irontightvnc_pdu::{
    FileCreateDirRequest, FileDownloadData, FileDownloadFailed, FileDownloadRequest, FileListData, FileListRequest,
    FileUploadCancel, FileUploadRequest, TightClientMessage, TightFileListFlags, TightServerInit, TightServerMessage,
};
use ironvnc_core::{Decode, Encode, Error, FindLength, StaticName, TypeTag, VncStr, WriteBuf, cast_int, cast_length};
use ironvnc_file_transfer::action::{
    CreateRemoteDirectoryAction, FileDownloadAction, FileTransferAbortAction, FileTransferSendNextChunkAction,
    FileTransferSessionEndAction, FileTransferSessionOpenAction, FileTransferUploadAction,
    RequestDirectoryContentAction, RequestDrivesAction,
};
use ironvnc_file_transfer::{OffsetDateTime, WinPath};
use ironvnc_session::{
    ContentType, Drive, DriveType, FileTransferEvent, FileTransferKind, MessageHandler, RemoteObject, RemoteObjectType,
    Session, SessionCtx, SessionEvent, SessionPreset, SessionResult, make_action_handler,
};

use crate::{FileDownloadCtx, FileTransferStatus, FileUploadCtx, TightFileTransferCtx};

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
        if self.supported_messages.file_download_data {
            session.register_message_handler(FileDownloadDataHandler);
        }
        if self.supported_messages.file_download_failed {
            session.register_message_handler(FileDownloadFailedHandler);
        }
        if self.supported_messages.file_upload_cancel {
            session.register_message_handler(FileUploadCancelHandler);
        }

        session.register_action_handler(make_action_handler(on_session_open));
        session.register_action_handler(make_action_handler(on_session_end));

        if self.supported_messages.file_list_request {
            session.register_action_handler(make_action_handler(on_request_directory_content_action));
            session.register_action_handler(make_action_handler(on_request_drives_action));
        }
        if self.supported_messages.file_download_request {
            session.register_action_handler(make_action_handler(on_file_download_action));
        }
        if self.supported_messages.file_download_cancel || self.supported_messages.file_upload_failed {
            session.register_action_handler(make_action_handler(on_file_transfer_abort_action));
        }
        if self.supported_messages.file_upload_request {
            session.register_action_handler(make_action_handler(on_file_transfer_upload_action));
        }
        if self.supported_messages.file_upload_data {
            session.register_action_handler(make_action_handler(on_file_transfer_send_next_chunk_action));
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
        FileListData::find_frame_length(bytes)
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
                // Format of the drive: "C:<NULL>".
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

struct FileDownloadDataHandler;

impl MessageHandler for FileDownloadDataHandler {
    fn interest(&self) -> u8 {
        FileDownloadData::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        FileDownloadRequest::find_frame_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()> {
        let file_transfer_ctx = ctx
            .extensions
            .get_mut::<TightFileTransferCtx>()
            .context("received FileDownloadData message without presented FileTransferCtx")?;

        match &file_transfer_ctx.status {
            // If it's the first file data message, we need to create a download context.
            FileTransferStatus::DownloadPending { path, size } => {
                let size: usize = cast_length!(*size, "file size")?;

                let file_name = WinPath::new(path)
                    .file_name()
                    .with_context(|| anyhow!("`{path}` is not valid path"))?;

                let file_download_ctx =
                    match FileDownloadCtx::new(file_name, size, file_transfer_ctx.fs_provider.boxed_clone()) {
                        Ok(ctx) => ctx,
                        Err(err) => {
                            file_transfer_ctx.file_transfer_cancel(&err.to_string(), out)?;

                            ctx.event_queue.enqueue(SessionEvent::FileTransfer(
                                FileTransferEvent::FileTransferFailed { error: err },
                            ));

                            return Ok(());
                        }
                    };

                ctx.event_queue
                    .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
                        file_name: file_name.to_string(),
                        size,
                        kind: FileTransferKind::Download,
                    }));

                file_transfer_ctx.status = FileTransferStatus::ActiveDownload(file_download_ctx);
            }
            FileTransferStatus::ActiveDownload(_) => (),
            // There could be a situation where a FileDownloadCancel message is sent, but the client still
            // receives FileData packets that were previously sent by the server.
            FileTransferStatus::Idle => return Ok(()),
            FileTransferStatus::ActiveUpload(_) => {
                bail!("server sent FileDownloadData message, but there is active file upload")
            }
        };

        let FileTransferStatus::ActiveDownload(file_download_ctx) = &mut file_transfer_ctx.status else {
            bail!("server sent FileDownloadData message, but there isn't an active download");
        };

        let file_download_data = FileDownloadData::decode(frame)?;
        debug!(?file_download_data, "Received");

        let event = match file_download_ctx.handle_file_data(file_download_data) {
            Ok(written) => {
                if written == 0 {
                    file_transfer_ctx.status = FileTransferStatus::Idle;
                    SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished)
                } else {
                    SessionEvent::FileTransfer(FileTransferEvent::TransferredChunk { size: written })
                }
            }
            Err(err) => {
                file_transfer_ctx.file_transfer_cancel(&err.to_string(), out)?;

                SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { error: err })
            }
        };

        ctx.event_queue.enqueue(event);

        Ok(())
    }
}

impl StaticName for FileDownloadDataHandler {
    const NAME: &'static str = "FileDownloadDataHandler";
}

struct FileDownloadFailedHandler;

impl MessageHandler for FileDownloadFailedHandler {
    fn interest(&self) -> u8 {
        FileDownloadFailed::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        FileDownloadFailed::find_frame_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], _: &mut WriteBuf) -> SessionResult<()> {
        let file_transfer_ctx = ctx
            .extensions
            .get_mut::<TightFileTransferCtx>()
            .context("FileTransferCtx must be present")?;

        let message = FileDownloadFailed::decode(frame)?;
        debug!(?message, "Received");

        file_transfer_ctx.remove_downloaded_file()?;

        file_transfer_ctx.status = FileTransferStatus::Idle;

        ctx.event_queue
            .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed {
                error: anyhow!(message.reason.to_string()),
            }));

        Ok(())
    }
}

struct FileUploadCancelHandler;

impl MessageHandler for FileUploadCancelHandler {
    fn interest(&self) -> u8 {
        FileUploadCancel::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        FileUploadCancel::find_frame_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], _: &mut WriteBuf) -> SessionResult<()> {
        let file_transfer_ctx = ctx
            .extensions
            .get_mut::<TightFileTransferCtx>()
            .context("FileTransferCtx must be present")?;

        let message = FileUploadCancel::decode(frame)?;
        debug!(?message, "Received");

        file_transfer_ctx.status = FileTransferStatus::Idle;

        ctx.event_queue
            .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed {
                error: anyhow!("server requested file upload cancel: {}", message.reason),
            }));

        Ok(())
    }
}

fn on_session_open(
    FileTransferSessionOpenAction { fs_provider, .. }: FileTransferSessionOpenAction,
    ctx: &mut SessionCtx,
) -> SessionResult<()> {
    ctx.extensions.insert(TightFileTransferCtx {
        status: FileTransferStatus::Idle,
        fs_provider,
    });

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::SessionOpened));

    Ok(())
}

fn on_session_end(_: FileTransferSessionEndAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    let mut file_transfer_ctx = ctx
        .extensions
        .remove::<TightFileTransferCtx>()
        .context("FileTransferCtx must be present")?;

    if file_transfer_ctx.is_active_file_transfer() {
        file_transfer_ctx.file_transfer_cancel("User canceled file transfer", out)?;
    }

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished));
    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::SessionEnded));

    Ok(())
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

fn on_file_download_action(
    FileDownloadAction { path, file_size, .. }: FileDownloadAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let file_transfer_context = ctx
        .extensions
        .get_mut::<TightFileTransferCtx>()
        .context("FileTransferCtx must be present")?;

    file_transfer_context.status = FileTransferStatus::DownloadPending {
        path: path.to_string(),
        size: file_size,
    };

    // TightVNC Server requires a leading slash in the path.
    let mut normalized_path = "/".to_owned();
    normalized_path.push_str(&path.normalize().to_string());

    FileDownloadRequest::new(0, 0, VncStr::from(normalized_path))?.encode_buf(out)?;

    debug!(?path, "Requested to download a file");

    Ok(())
}

fn on_file_transfer_abort_action(
    _: FileTransferAbortAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let file_transfer_context = ctx
        .extensions
        .get_mut::<TightFileTransferCtx>()
        .context("FileTransferCtx must be present")?;

    file_transfer_context.file_transfer_cancel("User canceled file transfer", out)?;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished));

    debug!("File transfer canceled");

    Ok(())
}

fn on_file_transfer_upload_action(
    FileTransferUploadAction { path, dst_path, .. }: FileTransferUploadAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<TightFileTransferCtx>()
        .context("FileTransferCtx must be present")?;

    let file_upload_ctx = match FileUploadCtx::new(file_transfer_ctx.fs_provider.boxed_clone(), path.as_str()) {
        Ok(ctx) => ctx,
        Err(err) => {
            ctx.event_queue
                .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed {
                    error: err,
                }));

            return Ok(());
        }
    };

    let file_name = file_upload_ctx.file_name();

    // TightVNC Server requires a leading slash in the path.
    let dst_full_path = format!(r"/{}\{}", dst_path, file_name);

    FileUploadRequest::new(0, 0, VncStr::from(dst_full_path))?.encode_buf(out)?;

    ctx.event_queue
        .enqueue(SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            file_name: file_name.to_owned(),
            size: file_upload_ctx.size(),
            kind: FileTransferKind::Upload,
        }));

    file_transfer_ctx.status = FileTransferStatus::ActiveUpload(file_upload_ctx);

    Ok(())
}

fn on_file_transfer_send_next_chunk_action(
    _: FileTransferSendNextChunkAction,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<TightFileTransferCtx>()
        .context("FileTransferCtx must be present")?;

    let FileTransferStatus::ActiveUpload(file_upload_ctx) = &mut file_transfer_ctx.status else {
        bail!("file transfer status must be `Active Upload`");
    };

    let event = match file_upload_ctx.send_next_file_chunk(out) {
        Ok(chunk_size) => {
            if chunk_size == 0 {
                file_transfer_ctx.status = FileTransferStatus::Idle;

                SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished)
            } else {
                SessionEvent::FileTransfer(FileTransferEvent::TransferredChunk { size: chunk_size })
            }
        }
        Err(err) => {
            file_transfer_ctx.file_transfer_cancel(&err.to_string(), out)?;

            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { error: err })
        }
    };

    ctx.event_queue.enqueue(event);

    Ok(())
}
