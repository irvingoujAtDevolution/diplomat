use ironultravnc_pdu::file_transfer::{
    DirectoryContentRequest, DirectoryPacket, DirectoryParam, DriveType, Drives, FileData, LocationRequest,
    UltraFileTransfer,
};
use ironvnc_core::{Encode, IntoOwned, VncStr, WriteBuf};
use ironvnc_session::{ContentType, FileTransferEvent, SessionAction, SessionCtx, SessionEvent, SessionResult};

pub(crate) fn handle_directory_packet(packet: DirectoryPacket, ctx: &mut SessionCtx) -> SessionResult<()> {
    struct EnteredFolder {
        path: String,
        entries: Vec<FileData<'static>>,
    }

    match packet.directory_param {
        DirectoryParam::FileAttributes | DirectoryParam::DirectoryName => {
            match ctx.extensions.get_mut::<EnteredFolder>() {
                Some(entered_folder) => {
                    let file_data = FileData::decode(packet.data.as_bytes())?;
                    debug!(?file_data, "Received");
                    entered_folder.entries.push(file_data.into_owned());
                }
                None => {
                    let directory_name = VncStr::from_slice(packet.data.as_bytes());
                    debug!(?directory_name, "Received");
                    if directory_name.is_empty() {
                        ctx.event_queue
                            .enqueue(SessionEvent::FileTransfer(FileTransferEvent::ReceivedContent(
                                ContentType::ContentRequestError {
                                    error: anyhow::Error::msg("server couldn't examine the requested directory"),
                                },
                            )))
                    } else {
                        ctx.extensions.insert(EnteredFolder {
                            path: directory_name.to_string(),
                            entries: Vec::new(),
                        });
                    }
                }
            }
        }
        DirectoryParam::DrivesResponse => {
            let drives = Drives::decode(packet.data.as_bytes())?;
            debug!(?drives, "Received");

            let drives = drives
                .0
                .iter()
                .map(|drive| ironvnc_session::Drive {
                    letter: drive.letter,
                    drive_type: match drive.drive_type {
                        DriveType::Fixed => ironvnc_session::DriveType::Fixed,
                        DriveType::Removable => ironvnc_session::DriveType::Removable,
                        DriveType::CdRom => ironvnc_session::DriveType::CdRom,
                        DriveType::Remote => ironvnc_session::DriveType::Remote,
                    },
                })
                .collect();

            ctx.event_queue
                .enqueue(SessionEvent::FileTransfer(FileTransferEvent::ReceivedContent(
                    ContentType::DrivesContent(drives),
                )))
        }
        DirectoryParam::DirectoryEnd => {
            debug!("Received directory end");
            if let Some(entered_folder) = ctx.extensions.remove::<EnteredFolder>() {
                let entries = entered_folder
                    .entries
                    .iter()
                    .map(|entry| ironvnc_session::File {
                        attributes: entry.attributes,
                        creation_time: entry.creation_time,
                        access_time: entry.access_time,
                        write_time: entry.write_time,
                        size: entry.size,
                        name: entry.name.to_string(),
                    })
                    .collect();

                ctx.event_queue
                    .enqueue(SessionEvent::FileTransfer(FileTransferEvent::ReceivedContent(
                        ContentType::DirectoryContent {
                            path: entered_folder.path,
                            entries,
                        },
                    )))
            }
        }
    }

    Ok(())
}

/// An action to request list of drives of the server.
#[derive(Debug, Clone)]
pub struct RequestDrivesAction;

impl SessionAction for RequestDrivesAction {}

pub(crate) fn on_request_drives_action(_: RequestDrivesAction, out: &mut WriteBuf) -> SessionResult<()> {
    UltraFileTransfer::DirectoryContentRequest(DirectoryContentRequest(LocationRequest::DrivesList)).encode_buf(out)?;

    Ok(())
}

/// An action to request list of files of the directory on the server.
#[derive(Debug, Clone)]
pub struct RequestDirectoryContentAction {
    /// Path to the directory.
    pub path: String,
}

impl SessionAction for RequestDirectoryContentAction {}

pub(crate) fn on_request_directory_content_action(
    action: RequestDirectoryContentAction,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    UltraFileTransfer::DirectoryContentRequest(DirectoryContentRequest(LocationRequest::DirectoryContent(
        VncStr::from(action.path),
    )))
    .encode_buf(out)?;

    Ok(())
}
